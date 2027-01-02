//! A branch whose records are on its remote, kept by one instance at a
//! time and taken by another after the lease
//! (`a-lead-keeps-a-branch-only-by-writing-its-records`,
//! `a-taker-measures-the-lease-by-its-own-observation`).

use std::time::Duration;

use sluice_conformance::{policy, Crash, Harness, Rig, BRANCH};
use sluice_core::records::{Event, State};
use sluice_core::workflows::BARRED;
use sluice_core::{Peer, Requester, Sluice, Step, SubmitHead, SubmitRequest, Withdrew};
use sluice_seams::RunKind;

/// A workflow of the forge.
const CI: &str = ".github/workflows/ci.yml";

/// The bolt policy with its records on `origin`, trusting the signer
/// `box` this host signs as.
fn peers() -> Harness {
    peers_with("")
}

/// [`peers`], its policy ending in `more`.
fn peers_with(more: &str) -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n"
        + more;
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h
}

/// Instance `name` of the rig, on its own host, with a lease of five
/// minutes.
fn on<'a>(h: &'a Harness, name: &str) -> Sluice<'a> {
    h.w().be_host(name);
    h.sluice().as_peer(Peer {
        name: name.into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("box".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    })
}

fn took(h: &Harness) -> Vec<(String, Option<String>)> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Took { by, from } => Some((by, from)),
            _ => None,
        })
        .collect()
}

/// A withdrawal that another computer answers is told as asked for, with who
/// answers it and the state that the submission has, and once alone.
#[test]
fn a_withdrawal_that_another_lead_answers_is_told_as_asked_for() {
    let h = peers();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    assert_eq!(on(&h, "a").step(BRANCH).unwrap(), Step::Stepped);
    let asked = Withdrew::Asked {
        branch: BRANCH.into(),
        state: h.sub(one).state,
        lead: Some("a".into()),
    };
    let before = h.w().events().len();
    for _ in 0..2 {
        let answer = on(&h, "b").withdraw(one, &Requester::Operator).unwrap();
        assert_eq!(answer, Ok(asked.clone()));
        assert_eq!(h.w().events().len(), before + 1, "asked for once");
    }
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.sub(one).state, State::Withdrawn);
    let answer = on(&h, "b").withdraw(one, &Requester::Operator).unwrap();
    assert_eq!(answer, Ok(Withdrew::Already));
}

/// satisfies: `a-lead-keeps-a-branch-only-by-writing-its-records`: the first
/// instance takes the branch by writing its records, and another is led.
#[test]
fn the_first_instance_takes_the_branch_and_another_is_led() {
    let h = peers();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    assert_eq!(on(&h, "a").step(BRANCH).unwrap(), Step::Stepped);
    assert_eq!(took(&h), [("a".to_string(), None)]);
    assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
    for _ in 0..4 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
}

/// Intake asks whether this instance keeps the branch before any round
/// takes the branch's lock. On a branch with no lead, the answer takes the
/// lead, which is a write. That write holds the branch's lock, so the
/// fakes accept it, and a round of the instance then finds it the lead.
#[test]
fn an_instance_asked_outside_a_round_takes_the_lead_under_the_branchs_lock() {
    let h = peers();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    assert_eq!(h.doc().lead, None);
    assert!(on(&h, "a").keeps(BRANCH).unwrap());
    assert_eq!(h.doc().lead.as_deref(), Some("a"));
    assert_eq!(took(&h), [("a".to_string(), None)]);
    assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
    assert_eq!(on(&h, "a").step(BRANCH).unwrap(), Step::Stepped);
    assert_eq!(took(&h), [("a".to_string(), None)]);
}

/// satisfies: `a-taker-measures-the-lease-by-its-own-observation`,
/// `a-lead-keeps-a-branch-only-by-writing-its-records`,
/// `one-lead-advances-a-branch-at-a-time`: a lead that went quiet is taken
/// after the lease, by the taker's own observation, and the former lead
/// writes nothing more for the branch.
#[test]
fn a_quiet_lead_is_taken_after_the_lease_by_the_takers_own_observation() {
    let h = peers();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    on(&h, "a").step(BRANCH).unwrap();
    // a goes quiet with work to do; b sees the same version stand.
    assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
    h.w().advance(chrono::Duration::minutes(4));
    assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
    h.w().advance(chrono::Duration::minutes(2));
    assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Stepped);
    assert_eq!(
        took(&h).last().cloned(),
        Some(("b".to_string(), Some("a".to_string())))
    );
    // The former lead writes nothing more for the branch.
    assert_eq!(on(&h, "a").step(BRANCH).unwrap(), Step::Led);
    for _ in 0..4 {
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.w().moves().len(), 1);
}

/// satisfies: `a-taker-measures-the-lease-by-its-own-observation`,
/// `a-lead-keeps-a-branch-only-by-writing-its-records`: a version written
/// meanwhile starts the lease again.
#[test]
fn a_lead_that_writes_keeps_the_branch() {
    let h = peers();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
    h.w().advance(chrono::Duration::minutes(4));
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.submit("unit/b");
    on(&h, "a").step(BRANCH).unwrap();
    h.w().advance(chrono::Duration::minutes(2));
    assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
}

/// A branch with nothing to do is not taken, however long its lead is
/// quiet.
#[test]
fn a_quiet_branch_with_nothing_to_do_is_not_taken() {
    let h = peers();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    for _ in 0..4 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    on(&h, "b").step(BRANCH).unwrap();
    h.w().advance(chrono::Duration::minutes(30));
    assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
    assert_eq!(took(&h).len(), 1);
}

/// satisfies: `a-lead-keeps-a-branch-only-by-writing-its-records`,
/// `a-taker-measures-the-lease-by-its-own-observation`,
/// `a-landing-moves-the-branch-only-from-the-revision-it-expects`,
/// `a-stopped-lead-loses-no-entry`
#[test]
fn s17_a_landing_left_by_a_quiet_lead_lands_once_by_the_next() {
    let h = peers();
    h.w().hosts_apart(true);
    assert!(on(&h, "a").keeps(BRANCH).unwrap());
    let one = from_b(&h);
    on(&h, "a").step(BRANCH).unwrap();
    h.w().crash(Crash::BeforeMove);
    assert!(on(&h, "a").step(BRANCH).is_err());
    assert_eq!(h.sub(one).state, State::Landing);
    let left = h.doc().landing.expect("a landing decided").to;
    assert!(h.w().remote_combinations().is_empty(), "a alone holds it");
    assert!(!h.w().held_on("b", &left), "b lacks the landing's commit");
    take_after_the_lease(&h, "b");
    for _ in 0..5 {
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert_ne!(h.tip(), left, "b makes the landing itself");
    let refused = |e: &Event| matches!(e, Event::Refused { .. });
    assert!(!h.events().iter().any(refused), "the forge refused nothing");
    assert_eq!(on(&h, "a").step(BRANCH).unwrap(), Step::Led);
    assert_eq!(h.w().moves().len(), 1);
    assert_eq!(h.w().delivered_to("agent-a").len(), 1);
}

/// satisfies: `a-stopped-lead-loses-no-entry`,
/// `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`:
/// `a` formed `#1`'s combination, took its run and stopped, with the
/// combination in its own clone alone. `b` takes the branch, forms the same
/// combination again, and `#1` lands, as does the work that waits behind it.
#[test]
fn a_combination_only_a_lost_lead_holds_is_formed_again() {
    let h = peers();
    h.w().hosts_apart(true);
    assert!(on(&h, "a").keeps(BRANCH).unwrap());
    let one = from_b(&h);
    h.w().hold_runs(true);
    on(&h, "a").step(BRANCH).unwrap();
    let formed = h.doc().candidates[0].clone();
    assert_eq!(formed.submissions, [one]);
    assert!(h.w().remote_combinations().is_empty(), "a alone holds it");
    h.w().be_host("b");
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let two = submit_on(&h, "b", "unit/b");
    h.w().hold_runs(false);
    take_after_the_lease(&h, "b");
    let again = h
        .doc()
        .candidates
        .iter()
        .any(|c| c.submissions == [one] && c.revision == formed.revision && c.id != formed.id);
    assert!(again || h.sub(one).state == State::Landed);
    for _ in 0..6 {
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.sub(two).state, State::Landed);
}

/// `b`'s submission of its own work while `a` leads, so its head is on the
/// remote.
fn from_b(h: &Harness) -> u64 {
    h.w().be_host("b");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    submit_on(h, "b", "unit/a")
}

/// Instance `name`, signing as `signer` or as no one.
fn as_signer<'a>(h: &'a Harness, name: &str, signer: Option<&str>) -> Sluice<'a> {
    h.w().be_host(name);
    h.sluice().as_peer(signing(name, signer))
}

/// The peer `name`, signing as `signer` or as no one.
fn signing(name: &str, signer: Option<&str>) -> Peer {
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

/// The world's clock, which moves only as the world moves it: a release
/// takes the time the world gives it and no more.
struct WorldClock(sluice_fakes::World);

impl sluice_core::Clock for WorldClock {
    fn now(&self) -> chrono::DateTime<chrono::Utc> {
        self.0.now()
    }
}

/// The runs of the branch's first candidate: `(host, state)`.
fn runs(h: &Harness) -> Vec<(Option<String>, sluice_core::records::RunState)> {
    let s = h.sluice();
    let line =
        sluice_core::line::Line::load(BRANCH, s.seams().state.read(BRANCH).unwrap()).unwrap();
    line.doc
        .candidates
        .iter()
        .flat_map(|c| {
            c.runs
                .iter()
                .map(|r| (r.holder().map(str::to_string), r.state))
        })
        .collect()
}

fn claims(h: &Harness) -> Vec<String> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Claimed { host, .. } => Some(host),
            _ => None,
        })
        .collect()
}

/// The instance that keeps the branch, `lead`, signing as `box`, which the
/// branch accepts, with no room of its own, so other hosts take the runs.
fn keeper<'a>(h: &'a Harness) -> Sluice<'a> {
    let s = as_signer(h, "lead", Some("box"));
    h.w().no_room();
    s
}

/// A lead with no room of its own, so other hosts take the runs; a
/// submission it has opened a run for.
fn opened(h: &Harness) -> u64 {
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    keeper(h).step(BRANCH).unwrap();
    assert_eq!(runs(h), [(None, sluice_core::records::RunState::Open)]);
    one
}

/// satisfies: `a-run-is-taken-only-by-a-written-claim`: two hosts reach for
/// one run, and one claim takes it.
#[test]
fn a_run_is_taken_by_one_claim() {
    let h = peers();
    opened(&h);
    as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    as_signer(&h, "c", Some("box")).step(BRANCH).unwrap();
    assert_eq!(claims(&h), ["b"]);
    assert_eq!(h.w().requests().len(), 1);
}

/// satisfies: `a-run-is-taken-only-by-a-written-claim`: a host with no room
/// claims nothing.
#[test]
fn a_full_host_claims_nothing() {
    let h = peers();
    opened(&h);
    h.w().host_limit(0);
    as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    assert!(claims(&h).is_empty());
}

/// satisfies: `a-run-is-taken-only-by-a-written-claim`,
/// `a-check-the-run-did-not-judge-has-no-outcome`: a claim whose start the
/// host refuses at its bound runs nothing and ends with no outcome, and its
/// follow-up, which the lead opens, is open to another host.
#[test]
fn a_claim_refused_at_the_bound_is_open_to_another_host() {
    use sluice_core::records::RunState;
    let h = peers();
    opened(&h);
    h.w().refuse_next_start();
    as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    assert_eq!(claims(&h), ["b"]);
    assert!(h.w().requests().is_empty(), "nothing of it ran");
    assert_eq!(runs(&h), [(Some("b".into()), RunState::Closed)]);
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(
        runs(&h),
        [(Some("b".into()), RunState::Closed), (None, RunState::Open)]
    );
    as_signer(&h, "c", Some("box")).step(BRANCH).unwrap();
    assert_eq!(claims(&h), ["b", "c"]);
    assert_eq!(
        runs(&h),
        [
            (Some("b".into()), RunState::Closed),
            (Some("c".into()), RunState::Running)
        ]
    );
    assert_eq!(h.w().requests().len(), 1);
}

/// satisfies: `a-run-is-taken-only-by-its-system-and-a-listed-key`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts`: a host whose signer
/// the gate does not trust takes no run of it.
#[test]
fn a_host_the_gate_does_not_trust_claims_nothing() {
    let h = peers();
    opened(&h);
    as_signer(&h, "b", Some("sessions")).step(BRANCH).unwrap();
    as_signer(&h, "c", None).step(BRANCH).unwrap();
    assert!(claims(&h).is_empty());
}

/// satisfies: `runs-are-claimed-earliest-first`
#[test]
fn runs_are_claimed_earliest_first() {
    let h = peers();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.submit("unit/b");
    keeper(&h).step(BRANCH).unwrap();
    h.w().host_limit(1);
    as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    let started = h.w().requests();
    assert_eq!(started.len(), 1);
    let s = h.sluice();
    let line =
        sluice_core::line::Line::load(BRANCH, s.seams().state.read(BRANCH).unwrap()).unwrap();
    let first = line
        .doc
        .candidates
        .iter()
        .find(|c| c.submissions.len() == 1)
        .unwrap();
    assert_eq!(started[0].revision, first.revision);
}

/// satisfies: `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`,
/// `a-run-whose-executor-stopped-has-no-outcome`: a host stops mid-run: the
/// lapsed run ends with no outcome, its follow-up passes elsewhere, and the
/// host's late report writes nothing.
#[test]
fn s20_a_lapsed_claim_runs_again_elsewhere_and_its_late_report_is_not_written() {
    let h = peers();
    let one = opened(&h);
    as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    assert_eq!(runs(&h)[0].0.as_deref(), Some("b"));
    // b stops; the lead watches its sign of life stand still.
    keeper(&h).step(BRANCH).unwrap();
    h.w().advance(chrono::Duration::minutes(3));
    keeper(&h).step(BRANCH).unwrap();
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Lapsed { host, .. } if host == "b")));
    assert_eq!(
        runs(&h),
        [
            (Some("b".into()), sluice_core::records::RunState::Closed),
            (None, sluice_core::records::RunState::Open)
        ]
    );
    let lapsed = {
        let s = h.sluice();
        let line =
            sluice_core::line::Line::load(BRANCH, s.seams().state.read(BRANCH).unwrap()).unwrap();
        line.doc.candidates[0].runs[0].clone()
    };
    assert_eq!(
        lapsed.ended.as_ref().and_then(|e| e.why.as_deref()),
        Some("b's claim lapsed")
    );
    // c claims its follow-up and passes it.
    h.w().hold_runs(false);
    as_signer(&h, "c", Some("box")).step(BRANCH).unwrap();
    as_signer(&h, "c", Some("box")).step(BRANCH).unwrap();
    // b returns: its run finished meanwhile; nothing of it is written, and
    // its place goes before it claims again.
    h.w().complete_all();
    let places_before = h.w().live_places().len();
    as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    assert!(h.w().live_places().len() < places_before);
    for _ in 0..4 {
        keeper(&h).step(BRANCH).unwrap();
        as_signer(&h, "c", Some("box")).step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(claims(&h), ["b", "c"], "b's late report took nothing back");
}

/// satisfies: `a-host-claims-no-run-while-a-place-it-left-stands`,
/// `a-lead-keeps-a-branch-only-by-writing-its-records`,
/// `a-taker-measures-the-lease-by-its-own-observation`: a host back after a
/// lapse, as the lead: its claim lapsed, it asks whether it keeps the branch
/// as intake does, with no round, and takes the branch once the quiet lead's
/// lease is out; that round releases the place its lapsed claim left before
/// it claims the run again.
#[test]
fn a_place_left_by_a_lapsed_claim_is_released_by_its_host_as_the_lead() {
    use sluice_core::records::RunState;
    let h = peers();
    opened(&h);
    as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    let left = h.w().live_places();
    assert_eq!(left.len(), 1, "{left:?}");
    keeper(&h).step(BRANCH).unwrap();
    h.w().advance(chrono::Duration::minutes(3));
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(
        runs(&h),
        [(Some("b".into()), RunState::Closed), (None, RunState::Open)]
    );
    assert!(h.w().live_places().contains(&left[0]));

    assert!(!as_signer(&h, "b", Some("box")).keeps(BRANCH).unwrap());
    h.w().advance(chrono::Duration::minutes(6));
    assert_eq!(
        as_signer(&h, "b", Some("box")).step(BRANCH).unwrap(),
        Step::Stepped
    );
    assert_eq!(
        took(&h).last().cloned(),
        Some(("b".to_string(), Some("lead".to_string())))
    );
    assert!(
        !h.w().live_places().contains(&left[0]),
        "{} is left",
        left[0]
    );
    assert_eq!(h.releases_of(&left[0]), 1);
    assert_eq!(
        runs(&h),
        [
            (Some("b".into()), RunState::Closed),
            (Some("b".into()), RunState::Running)
        ]
    );
}

/// satisfies: `a-long-release-keeps-no-ask-waiting-past-one-round`,
/// `a-host-claims-no-run-while-a-place-it-left-stands`: an instance that
/// does not lead the branch has one time for its ended runs' checkouts and
/// those it left. With six of them and each release taking four seconds,
/// one round tries three and claims no run; the next
/// tries the rest, and the instance then claims.
#[test]
fn an_instance_that_does_not_lead_has_one_time_for_every_release() {
    let h = Harness::new(
        &(policy(false, "fail", 6).replace(
            "trust = [\"open\", \"sandbox\", \"container\"]\n",
            "trust = [\"box\"]\nremote = \"origin\"\n",
        ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n"),
    );
    h.w().signs_as("box");
    h.w().hold_runs(true);
    let ids: Vec<u64> = (0..6)
        .map(|n| {
            let unit = format!("unit/{n}");
            h.work(&unit, "agent", &[(&format!("a/{n}"), Some("1"))]);
            h.submit(&unit)
        })
        .collect();
    keeper(&h).step(BRANCH).unwrap();
    let clock = WorldClock(h.w().clone());
    let b = || {
        h.w().be_host("b");
        Sluice::new(h.sluice().seams(), &clock).as_peer(signing("b", Some("box")))
    };
    b().step(BRANCH).unwrap();
    let made = h.w().live_places();
    assert_eq!(made.len(), 6, "{made:?}");
    // The lead drops the last three combinations, whose checkouts b left,
    // and opens the two formed again; the runs of the first three end.
    keeper(&h)
        .withdraw(ids[3], &sluice_core::Requester::Operator)
        .unwrap()
        .unwrap();
    keeper(&h).step(BRANCH).unwrap();
    for r in &h.w().requests()[..3] {
        h.w().complete(&r.revision);
    }
    h.w().release_takes(chrono::Duration::seconds(4));

    let (before, claimed) = (h.version(), claims(&h).len());
    b().step(BRANCH).unwrap();
    assert_eq!(h.w().released_places().len(), 3);
    assert_eq!(
        h.version() - before,
        3,
        "each run's end: its own checkouts are this computer's alone"
    );
    assert_eq!(claims(&h).len(), claimed, "b claimed a run");

    b().step(BRANCH).unwrap();
    let released: std::collections::BTreeSet<_> = h.w().released_places().into_iter().collect();
    assert_eq!(released, made.into_iter().collect());
    assert_eq!(h.w().released_places().len(), 6, "each once");
    assert_eq!(claims(&h).len(), claimed + 2, "b claims once each is tried");
}

/// satisfies: `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`: a
/// long run keeps its claim while its host shows it is alive.
#[test]
fn a_long_run_keeps_its_claim_while_its_host_shows_it_is_alive() {
    let h = peers();
    opened(&h);
    as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    for _ in 0..10 {
        h.w().advance(chrono::Duration::minutes(1));
        keeper(&h).step(BRANCH).unwrap();
        as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    }
    assert!(!h.events().iter().any(|e| matches!(e, Event::Lapsed { .. })));
    assert_eq!(runs(&h)[0].0.as_deref(), Some("b"));
}

/// The peers policy with two systems, `main`'s required checks needing
/// both.
fn two_systems() -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\nsystems = [\"linux-x64\", \"macos-arm64\"]\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\n[systems]\n\
         linux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
         macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h
}

fn with_systems<'a>(h: &'a Harness, name: &str, systems: &[&str]) -> Sluice<'a> {
    h.w().be_host(name);
    h.sluice().as_peer(Peer {
        name: name.into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("box".into()),
        systems: Some(systems.iter().map(|s| s.to_string()).collect()),
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    })
}

/// satisfies: `a-run-is-taken-only-by-its-system-and-a-listed-key`: a host
/// claims only the runs of its systems.
#[test]
fn a_host_claims_only_runs_of_its_systems() {
    let h = two_systems();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    with_systems(&h, "box", &["linux-x64"])
        .step(BRANCH)
        .unwrap();
    let held: Vec<(Option<String>, Option<String>)> = {
        let s = h.sluice();
        let line =
            sluice_core::line::Line::load(BRANCH, s.seams().state.read(BRANCH).unwrap()).unwrap();
        line.doc.candidates[0]
            .runs
            .iter()
            .map(|r| (r.system.clone(), r.holder().map(str::to_string)))
            .collect()
    };
    assert_eq!(
        held,
        [
            (Some("linux-x64".into()), Some("box".into())),
            (Some("macos-arm64".into()), None)
        ]
    );
}

/// satisfies: `a-run-is-taken-only-by-its-system-and-a-listed-key`: a host
/// that names a system it is not is refused.
#[test]
fn a_host_naming_a_system_it_is_not_is_refused() {
    let h = two_systems();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    let err = with_systems(&h, "box", &["macos-arm64"])
        .check_host_systems()
        .unwrap_err();
    assert!(err.to_string().contains("macos-arm64"), "{err}");
    with_systems(&h, "box", &["linux-x64"])
        .check_host_systems()
        .unwrap();
}

/// satisfies: `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`,
/// standing-executor's "A host's cores and memory": the overview shows each
/// host, the lead among them, with the runs it holds and the cores and
/// memory they hold of its allocation, and a host gone quiet past the bound
/// as lapsed, with no room.
#[test]
fn the_overview_shows_hosts_their_room_and_a_lapse() {
    let h = peers_with("\n[costs]\n\"#gate\" = { cores = 8, memory = \"12G\" }\n");
    h.w().host_allocation(12, 48 << 30, 3);
    opened(&h);
    // b takes the run, and its next sign of life counts it.
    for _ in 0..2 {
        as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    }
    let lead = keeper(&h);
    let hosts = lead.hosts().unwrap();
    // The lead shows its sign of life too.
    let names: Vec<&str> = hosts.iter().map(|x| x.host.as_str()).collect();
    assert_eq!(names, ["b", "lead"]);
    assert_eq!(hosts[0].signer.as_deref(), Some("box"));
    assert_eq!(
        (hosts[0].held, hosts[0].room, hosts[0].lapsed),
        (1, 2, false)
    );
    assert_eq!(
        (hosts[0].allocation, hosts[0].holds),
        (
            Some(sluice_seams::Cost {
                cores: 12,
                memory: 48 << 30
            }),
            Some(sluice_seams::Cost {
                cores: 8,
                memory: 12 << 30
            })
        )
    );
    let doc = serde_json::to_value(&hosts[0]).unwrap();
    assert_eq!(
        doc["holds"],
        serde_json::json!({"cores": 8, "memory": 12_u64 << 30})
    );
    // The lead watches b's beat stand still past the bound.
    lead.step(BRANCH).unwrap();
    h.w().advance(chrono::Duration::minutes(3));
    let hosts = keeper(&h).hosts().unwrap();
    assert!(hosts[0].lapsed);
    assert_eq!(hosts[0].room, 0);
}

/// The overview of a branch kept on origin names origin.
#[test]
fn the_overview_names_the_remote_a_branch_lands_on() {
    let h = peers();
    opened(&h);
    let view = keeper(&h).branch_view_of(BRANCH).unwrap();
    assert_eq!(view.remote.as_deref(), Some("origin"));
}

/// satisfies: `a-run-is-taken-only-by-a-written-claim`: a host full with
/// another repository's runs claims nothing.
#[test]
fn a_host_full_with_another_repositorys_runs_claims_nothing() {
    let h = peers();
    opened(&h);
    h.w().host_limit(2);
    h.w().be_host("b");
    h.w().other_runs(2);
    as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    assert!(claims(&h).is_empty());
}

/// `host`'s last sign of life, as the remote holds it.
fn beat_of(h: &Harness, host: &str) -> serde_json::Value {
    let beats = h.sluice().seams().state.beats().unwrap();
    let (_, beat) = beats.get(host).expect("a sign of life");
    serde_json::to_value(beat).unwrap()
}

/// satisfies: `a-pool-gets-a-run-only-when-no-live-host-has-room`,
/// `a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`,
/// run-claims' "A host's sign of life" and "Another repository's runs leave
/// less room": a host's sign of life gives its allocation of cores and
/// memory, the cores and memory its runs hold, every repository's, and its
/// even share, beside the runs it holds.
#[test]
fn another_repositorys_runs_leave_less_room_in_a_hosts_sign_of_life() {
    // A run costing eight cores and 12 GiB, on twelve cores and 48 GiB
    // with `max = 4`.
    let h = peers_with("\n[costs]\n\"#gate\" = { cores = 8, memory = \"12G\" }\n");
    h.w().host_allocation(12, 48 << 30, 4);
    opened(&h);
    as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    assert_eq!(h.w().live_runs(), 1, "b runs main's combination");
    // Its next round's sign of life counts the run it holds.
    as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    let beat = beat_of(&h, "b");
    assert_eq!(beat["held"], 1, "{beat}");
    assert_eq!(
        (&beat["allocation"], &beat["holds"], &beat["share"]),
        (
            &serde_json::json!({"cores": 12, "memory": 48_u64 << 30}),
            &serde_json::json!({"cores": 8, "memory": 12_u64 << 30}),
            &serde_json::json!(3)
        ),
        "{beat}"
    );

    // No cost declared, and another repository's run beside main's.
    let h = peers();
    h.w().host_allocation(12, 48 << 30, 4);
    opened(&h);
    as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    assert_eq!(h.w().live_runs(), 1, "b runs main's combination");
    h.w().be_host("b");
    h.w().other_runs(1);
    as_signer(&h, "b", Some("box")).step(BRANCH).unwrap();
    let beat = beat_of(&h, "b");
    assert_eq!(beat["held"], 2, "{beat}");
    assert_eq!(beat["holds"]["cores"], 6, "{beat}");
    assert_eq!(beat["allocation"]["cores"], 12, "{beat}");
    let hosts = keeper(&h).hosts().unwrap();
    assert_eq!(hosts[0].host, "b");
    assert_eq!(hosts[0].held, 2);
}

/// satisfies: `a-landing-reads-its-verdict-again-from-the-signed-runs`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts`: a passing verdict
/// written into the state with no signed results behind it lands nothing; the
/// combination is tested again.
#[test]
fn a_verdict_the_state_alone_holds_lands_nothing() {
    let h = peers();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    let lead = on(&h, "a");
    lead.step(BRANCH).unwrap();
    // A host that can write the state forges a pass.
    sluice_conformance::forge_passed(&h);
    on(&h, "a").step(BRANCH).unwrap();
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Unsigned { .. })));
    assert_ne!(h.sub(one).state, State::Landed);
    assert!(h.w().moves().is_empty());
}

/// satisfies: `a-run-is-taken-only-by-its-system-and-a-listed-key`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts`: a host that signs as
/// a signer the gate trusts, with a key the branch's policy does not list,
/// takes no run; a host whose key it lists takes it, and the
/// submission lands.
#[test]
fn a_host_whose_key_the_branch_does_not_list_takes_no_run() {
    let h = peers();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    h.w().be_host("a");
    h.w().key_unlisted(true);
    on(&h, "a").step(BRANCH).unwrap();
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(runs(&h), [(None, sluice_core::records::RunState::Open)]);
    assert!(claims(&h).is_empty());
    assert!(h.w().requests().is_empty());
    for _ in 0..4 {
        on(&h, "b").step(BRANCH).unwrap();
        on(&h, "a").step(BRANCH).unwrap();
        keeper(&h).step(BRANCH).unwrap();
    }
    assert_eq!(claims(&h), ["b"]);
    assert_eq!(h.sub(one).state, State::Landed);
}

/// satisfies: `a-run-is-taken-only-by-its-system-and-a-listed-key`: a run
/// that no host whose key the branch lists takes, its lead turning it down
/// for what its host lacks, stays open, and the candidate's time limit reads
/// it not passed.
#[test]
fn a_run_no_listed_host_takes_is_not_passed_at_the_time_limit() {
    let h = peers_with("\n[executor]\ndocker = true\n");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.w().be_host("lead");
    h.w().engine_unmet(Some("no container engine answers"));
    keeper(&h).step(BRANCH).unwrap();
    h.w().be_host("a");
    h.w().key_unlisted(true);
    on(&h, "a").step(BRANCH).unwrap();
    h.w().advance(chrono::Duration::minutes(19));
    on(&h, "a").step(BRANCH).unwrap();
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(runs(&h), [(None, sluice_core::records::RunState::Open)]);
    h.w().advance(chrono::Duration::minutes(2));
    on(&h, "a").step(BRANCH).unwrap();
    keeper(&h).step(BRANCH).unwrap();
    // Not passed, nobody blamed and no check failed, each check naming the
    // hosts that turned the run down.
    let sub = h.sub(one);
    assert_ne!(sub.state, State::Failed);
    assert!(sub.failed.is_empty(), "{:?}", sub.failed);
    let events = h.events();
    assert!(!events.iter().any(|e| matches!(e, Event::Blamed { .. })));
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::Ended { why: Some(w), .. } if w.contains("a: the branch's policy lists no key")
                && w.contains("lead: no container engine answers")
        )),
        "{events:?}"
    );
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Result { result, .. } if result == "not passed")));
    assert!(h.w().requests().is_empty());
}

/// satisfies: `a-run-is-taken-only-by-its-system-and-a-listed-key`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts`: a run whose result
/// its host signed with a key the branch's policy no longer lists, read when
/// it reports, is missing, never failed: the run ends with no outcome for it,
/// its follow-up is open, and a host whose key the branch lists settles it.
#[test]
fn s18_a_result_signed_with_a_key_the_branch_does_not_list_is_missing() {
    let h = peers();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.w().live_runs(), 1, "a runs the combination");
    // The branch's policy moves on, and lists a's key no more.
    h.w().key_unlisted(true);
    h.w().hold_runs(false);
    h.w().complete_all();
    on(&h, "a").step(BRANCH).unwrap();
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Uncounted { host, .. } if host == "a")));
    // a, which the branch no longer accepts, leads no more: it writes its
    // own run's end, and the next lead opens the follow-up.
    assert_eq!(
        runs(&h),
        [(Some("a".into()), sluice_core::records::RunState::Closed)]
    );
    assert_ne!(h.sub(one).state, State::Failed);
    assert!(h.sub(one).failed.is_empty());
    // a, which the branch no longer accepts, leads no more; b, with no room
    // as it first sees the state, takes the branch once the state has stood
    // for the lease.
    h.w().refuse_next_hold();
    on(&h, "b").step(BRANCH).unwrap();
    h.w().advance(chrono::Duration::minutes(6));
    for _ in 0..4 {
        on(&h, "b").step(BRANCH).unwrap();
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Opened { run: 1, .. })));
}

/// satisfies: `a-replay-counts-only-through-a-trusted-pass-for-its-key`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts`: a key whose only
/// pass was signed by a signer the gate does not trust replays for nothing,
/// and the check runs.
#[test]
fn s42_a_replay_no_trusted_signer_proved_runs_again() {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[branches.\"bolt/y\"]\nrequire = [\"#gate\"]\nremote = \"origin\"\ntrust = [\"sessions\"]\n\
         \n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
         \n[signers.sessions]\nssh = \"s ssh-ed25519 BBBB\"\n";
    let h = Harness::new(&p);
    let other = "bolt/y";
    h.w().init(
        other,
        &[
            (".config/sluice.toml", &p),
            ("a/lib", "a1"),
            ("b/lib", "b1"),
            ("c/lib", "c1"),
        ],
    );
    // The work passes on bolt/y, signed by the sessions' signer.
    h.w().signs_as("sessions");
    let head = h.w().work(&h.w().tip(other), &[("a/lib", Some("a2"))]);
    h.w().session("unit/y", "agent-y", &head);
    let sessions = Sluice::new(h.sluice().seams(), &h.f.clock).as_peer(Peer {
        name: "s".into(),
        repository: "this-repository".into(),
        lease: Duration::from_secs(300),
        alive: Duration::from_secs(120),
        signer: Some("sessions".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    });
    let y = sessions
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
    for _ in 0..6 {
        sessions.step(other).unwrap();
    }
    assert_eq!(sessions.state(y).unwrap().unwrap().state, State::Landed);
    let ran = h.w().observed().len();

    // The same work on bolt/x, whose gate trusts only box: the runner
    // replays every key, no box pass proves them, and they run again.
    h.w().signs_as("box");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    for _ in 0..8 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Unproven { .. })));
    // A follow-up ran the unproven checks.
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Opened { run: 1, .. })));
    assert!(h.w().requests().iter().any(|r| !r.replay));
    assert!(h.w().observed().len() > ran);
}

/// `bolt/x` on its remote, trusting the signer `sessions`, which may claim
/// `macos-arm64` alone, the one system the policy names; this host, `s`,
/// signs as `sessions`.
fn sessions_on_macos() -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"sessions\"]\nremote = \"origin\"\n",
    ) + "\n[signers.sessions]\nssh = \"s ssh-ed25519 BBBB\"\nsystems = [\"macos-arm64\"]\n\
         \n[systems]\nmacos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";
    let h = Harness::new(&p);
    h.w().be_host("s");
    h.w().signs_as("sessions");
    h
}

/// satisfies: `a-replay-counts-only-through-a-trusted-pass-for-its-key`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts`: under a policy
/// whose signer may claim `macos-arm64` alone, a pass that a worktree's
/// run on a macOS host records proves the gate's replay of the same key on
/// that host. Each result the host signs names `macos-arm64`, whether the
/// worktree's run or the gate's run recorded it, and the combination lands
/// with no follow-up run.
#[test]
fn a_pass_a_worktrees_run_signs_proves_the_gates_replay_on_its_system() {
    let h = sessions_on_macos();
    h.w().platform("macos", "aarch64");
    let sessions = || as_signer(&h, "s", Some("sessions"));

    // The agent's `sluice exec`: every check runs and passes, signed on
    // the host's system.
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.session_run("unit/a");
    let ran = h.results();
    assert!(!ran.is_empty(), "the worktree's run recorded its passes");
    assert!(
        ran.iter()
            .all(|r| r.system.as_deref() == Some("macos-arm64")),
        "{ran:?}"
    );

    // The gate's run of the combination replays every key, and the
    // landing reads each replay proven by the worktree's pass.
    let one = h.submit("unit/a");
    for _ in 0..8 {
        sessions().step(BRANCH).unwrap();
    }
    let replays: Vec<_> = h
        .results()
        .into_iter()
        .filter(|r| r.kind == sluice_core::records::ResultKind::Replayed)
        .collect();
    assert!(!replays.is_empty(), "the gate's run replayed");
    assert!(
        replays
            .iter()
            .all(|r| r.system.as_deref() == Some("macos-arm64")),
        "{replays:?}"
    );
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.events());
    assert!(!h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Unproven { .. } | Event::Unsigned { .. })));
    assert!(!h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Opened { run: 1, .. })));
}

/// satisfies: `a-pass-on-one-system-never-stands-for-another`,
/// `a-replay-counts-only-through-a-trusted-pass-for-its-key`: a signed
/// pass that names no system, as a host the policy names no system for
/// signs, never proves a replay on `macos-arm64`, whichever host reads it.
/// The gate's run reads the replay as the landing does, unproven, and its
/// follow-up runs the key with no replay on `macos-arm64`, which lands.
#[test]
fn a_signed_pass_on_no_system_proves_no_replay_on_a_named_one() {
    let h = sessions_on_macos();
    let sessions = || as_signer(&h, "s", Some("sessions"));

    // A host the policy names no system for: its worktree's passes are
    // signed on none.
    h.w().platform("linux", "x86_64");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.session_run("unit/a");
    let ran = h.results();
    assert!(!ran.is_empty(), "the worktree's run recorded its passes");
    assert!(ran.iter().all(|r| r.system.is_none()), "{ran:?}");

    // On a macOS host the gate's run replays each key, reads the replay
    // unproven, and runs it again on its own system.
    h.w().platform("macos", "aarch64");
    let one = h.submit("unit/a");
    for _ in 0..8 {
        sessions().step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.events());
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Unproven { .. })));
    assert!(!h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Unsigned { .. })));
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Opened { run: 1, .. })));
    let again: Vec<_> = h
        .results()
        .into_iter()
        .filter(|r| r.kind == sluice_core::records::ResultKind::Ran && r.worktree.is_none())
        .collect();
    assert!(!again.is_empty(), "the follow-up ran the keys");
    assert!(
        again
            .iter()
            .all(|r| r.system.as_deref() == Some("macos-arm64")),
        "{again:?}"
    );
}

/// Two systems, a box that signs for `linux-x64` and a forge pool with a
/// runner for each, both trusted.
fn with_pool() -> Harness {
    with_pool_and("")
}

/// [`with_pool`], its policy ending in `more`.
fn with_pool_and(more: &str) -> Harness {
    let h = Harness::new(&pool_policy(more));
    h.w().signs_as("box");
    h
}

/// [`with_pool`]'s policy, ending in `more`.
fn pool_policy(more: &str) -> String {
    policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\", \"forge\"]\nremote = \"origin\"\nsystems = [\"linux-x64\", \"macos-arm64\"]\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\nsystems = [\"linux-x64\"]\n\
         \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
         \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
         runners = { linux-x64 = \"ubuntu-24.04\", macos-arm64 = \"macos-15\" }\n\
         \n[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
         macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n"
        + more
}

/// [`with_pool`], `bolt/*` requiring `a:test` beside `#gate`, on
/// `linux-x64` alone, and `place` as its `[runs_on]` table.
fn with_pool_placing(place: &str) -> Harness {
    let p = pool_policy(&format!("\n[runs_on]\n{place}\n"))
        .replace("require = [\"#gate\"]", "require = [\"#gate\", \"a:test\"]")
        .replace(
            "systems = [\"linux-x64\", \"macos-arm64\"]\n",
            "systems = [\"linux-x64\"]\n",
        );
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h
}

/// The runs of the branch's first candidate: `(checks, holder)`.
fn held_runs(h: &Harness) -> Vec<(Vec<String>, Option<String>)> {
    let s = h.sluice();
    let line =
        sluice_core::line::Line::load(BRANCH, s.seams().state.read(BRANCH).unwrap()).unwrap();
    line.doc.candidates[0]
        .runs
        .iter()
        .map(|r| (r.checks.clone(), r.holder().map(str::to_string)))
        .collect()
}

/// The box's sign of life, as it last wrote it, rewritten by `change`.
fn box_shows(h: &Harness, change: impl FnOnce(&mut serde_json::Value)) {
    shows(h, "box", change);
}

/// `host`'s sign of life, as it last wrote it, rewritten by `change`.
fn shows(h: &Harness, host: &str, change: impl FnOnce(&mut serde_json::Value)) {
    let state = h.sluice().seams().state;
    let mut beat: serde_json::Value = {
        let beats = state.beats().unwrap();
        serde_json::to_value(&beats.get(host).expect("the host's sign of life").1).unwrap()
    };
    change(&mut beat);
    h.w().shows(serde_json::from_value(beat).unwrap());
}

/// The systems of the runs started on the pool.
fn pooled(h: &Harness) -> Vec<Option<String>> {
    h.w().launches().iter().map(|l| l.system.clone()).collect()
}

/// satisfies: `a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`,
/// run-claims' "Room for the cores but not the build" and "Room for the
/// build": the lead reads the box's room from its last sign of life
/// against the run's cost of eight cores: holding six of its twelve cores,
/// it has no room and the run goes to the pool; holding four, and none of
/// its memory, the box claims the run and no job of it starts on a pool.
#[test]
fn a_host_with_room_for_cores_but_not_the_build_has_no_room() {
    for (held, to_pool) in [(6, true), (4, false)] {
        let h = with_pool_and("\n[costs]\n\"#gate\" = { cores = 8 }\n");
        h.w().hold_runs(true);
        keeper(&h).step(BRANCH).unwrap();
        signer(&h, "box", "box").step(BRANCH).unwrap();
        box_shows(&h, |beat| {
            beat["allocation"] = serde_json::json!({"cores": 12, "memory": 48_u64 << 30});
            beat["holds"] = serde_json::json!({"cores": held, "memory": 0});
            beat["share"] = 4.into();
        });
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        h.submit("unit/a");
        keeper(&h).step(BRANCH).unwrap();
        let linux = Some("linux-x64".to_string());
        assert_eq!(pooled(&h).contains(&linux), to_pool, "holding {held}");
        if !to_pool {
            signer(&h, "box", "box").step(BRANCH).unwrap();
            assert!(claims(&h).contains(&"box".to_string()));
        }
    }
}

/// satisfies: `a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`,
/// run-claims' "An older host's sign of life": a live box whose sign of
/// life gives no allocation, as an older sluice's gives none, has no room
/// for the lead, which gives the run to the pool.
#[test]
fn an_older_hosts_sign_of_life_has_no_room() {
    let h = with_pool();
    h.w().hold_runs(true);
    keeper(&h).step(BRANCH).unwrap();
    signer(&h, "box", "box").step(BRANCH).unwrap();
    box_shows(&h, |beat| {
        let beat = beat.as_object_mut().unwrap();
        for key in ["allocation", "holds", "share"] {
            beat.remove(key);
        }
    });
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    assert!(
        pooled(&h).contains(&Some("linux-x64".to_string())),
        "{:?}",
        pooled(&h)
    );
}

/// [`with_pool`], its pool `forge` usually starting a run 90 seconds after
/// its dispatch: with no live host beside the lead, which has no room, a
/// first submission's runs went to the pool, and each started 90 seconds
/// after its dispatch, which the lead kept as it wrote them running.
fn with_pool_starting_in_90() -> Harness {
    pool_starting_in_90(with_pool())
}

/// `h`, a [`with_pool`] harness, its pool usually starting in 90 seconds
/// as [`with_pool_starting_in_90`] has it.
fn pool_starting_in_90(h: Harness) -> Harness {
    h.w().hold_runs(true);
    h.work("unit/first", "agent-f", &[("b/lib", Some("b2"))]);
    h.submit("unit/first");
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(h.w().launches().len(), 2, "both runs to the pool at once");
    jobs_start_in_90(&h);
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(h.doc().usual_start("forge"), Some(90));
    h
}

/// Each run the pool was given, started 90 seconds after its dispatch.
fn jobs_start_in_90(h: &Harness) {
    for c in h.doc().candidates {
        for r in c.runs {
            let k = r.claim.expect("the pool's claim");
            let at = chrono::DateTime::parse_from_rfc3339(&k.dispatched.expect("dispatched"))
                .unwrap()
                + chrono::Duration::seconds(90);
            h.w().move_job(
                &k.by,
                sluice_seams::Job::Running {
                    since: at.to_rfc3339(),
                },
            );
        }
    }
}

/// The box, alive, and by its sign of life holding `cores` of its twelve.
fn box_holding(h: &Harness, cores: usize) {
    holding(h, "box", cores);
}

/// `host`, alive, and by its sign of life holding `cores` of its twelve.
fn holding(h: &Harness, host: &str, cores: usize) {
    shows(h, host, |beat| {
        beat["allocation"] = serde_json::json!({"cores": 12, "memory": 48_u64 << 30});
        beat["holds"] = serde_json::json!({"cores": cores, "memory": 0});
        beat["share"] = 4.into();
    });
}

/// How many runs of `system` went to the pool.
fn pooled_on(h: &Harness, system: &str) -> usize {
    pooled(h)
        .iter()
        .filter(|s| s.as_deref() == Some(system))
        .count()
}

/// satisfies: `a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`,
/// run-claims' "The box frees within the pool's start" and "The box stays
/// full", on the fakes' clock, which moves only as the test moves it: while
/// the box, which can take a run, is full, the run waits the pool's usual
/// start of 90 seconds from the lead's first round that saw it open. The
/// box freeing 40 seconds in takes it, and no job of it starts on the pool;
/// a box that stays full leaves it to the pool at the first round past 90
/// seconds. A run of a system no live host takes goes to the pool at once.
#[test]
fn a_run_waits_the_pools_usual_start_while_the_box_is_full() {
    // The box frees within the pool's start.
    let h = with_pool_starting_in_90();
    signer(&h, "box", "box").step(BRANCH).unwrap();
    box_holding(&h, 12);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(
        pooled_on(&h, "linux-x64"),
        1,
        "the first's alone: the run waits"
    );
    assert_eq!(
        pooled_on(&h, "macos-arm64"),
        2,
        "no box runs macOS: at once"
    );
    h.w().advance(chrono::Duration::seconds(40));
    box_holding(&h, 0);
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(pooled_on(&h, "linux-x64"), 1, "the box has room");
    signer(&h, "box", "box").step(BRANCH).unwrap();
    assert!(claims(&h).contains(&"box".to_string()));

    // The box stays full.
    let h = with_pool_starting_in_90();
    signer(&h, "box", "box").step(BRANCH).unwrap();
    box_holding(&h, 12);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    h.w().advance(chrono::Duration::seconds(60));
    box_holding(&h, 12);
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(pooled_on(&h, "linux-x64"), 1, "60 seconds in, it waits");
    h.w().advance(chrono::Duration::seconds(31));
    box_holding(&h, 12);
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(
        pooled_on(&h, "linux-x64"),
        2,
        "past 90 seconds, the pool takes it"
    );
}

/// [`with_pool`] with `bolt/x` made from `main`, a landing of its own on it,
/// and one on `main` that it lacks, the box alive and full, and every run
/// held: the round of `bolt/x` that takes that landing in is next. The gate
/// of `bolt/x` asks for `systems`.
fn take_with_a_full_box(systems: &str) -> Harness {
    let p = pool_policy("\n[branches.main]\nrequire = [\"#gate\"]\n").replace(
        "systems = [\"linux-x64\", \"macos-arm64\"]\n",
        &format!("systems = [{systems}]\n"),
    );
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h.w().hold_runs(true);
    h.w().set_branch("main", &h.tip());
    h.w().on_remote("main");
    h.w().delete_branch(BRANCH);
    // The host that makes a branch leads it.
    let made = keeper(&h).make_branch(BRANCH, "main").unwrap();
    assert!(made.is_ok(), "{made:?}");
    // The record that it was made from `main` is the drive's, so the lead
    // reads which base it follows.
    h.w().on_remote(BRANCH);
    keeper(&h).step(BRANCH).unwrap();
    signer(&h, "box", "box").step(BRANCH).unwrap();
    box_holding(&h, 12);
    for (branch, path) in [(BRANCH, "b/lib"), ("main", "a/lib")] {
        let to = h.w().hand_commit(branch, &[(path, Some("landed"))]);
        let state = h.sluice().seams().state;
        let mut line = sluice_core::line::Line::load(branch, state.read(branch).unwrap()).unwrap();
        line.doc.landed = Some(to);
        h.w().rewrite(branch, line.version, line.changes());
    }
    h
}

/// satisfies: `a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`,
/// pool-choice's take that nobody waits for: the box, which can run it, is
/// full for two hours, past the take's hour, and no job of its run for
/// `linux-x64` starts on the pool; the box then frees and claims it. The run
/// for `macos-arm64`, which no live host can take, goes to the pool at once.
#[test]
fn no_pools_job_starts_for_a_take_nobody_waits_for() {
    let h = take_with_a_full_box("\"linux-x64\", \"macos-arm64\"");
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(pooled(&h), [Some("macos-arm64".to_string())]);

    let h = take_with_a_full_box("\"linux-x64\"");
    for quarter in 0..=8 {
        keeper(&h).step(BRANCH).unwrap();
        assert!(!h.doc().candidates.is_empty(), "the take is under no test");
        let pooled = pooled_on(&h, "linux-x64");
        assert_eq!(pooled, 0, "after {quarter} quarters of an hour");
        h.w().advance(chrono::Duration::minutes(15));
        box_holding(&h, 12);
    }
    box_holding(&h, 0);
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(pooled_on(&h, "linux-x64"), 0, "the box has room");
    signer(&h, "box", "box").step(BRANCH).unwrap();
    assert!(claims(&h).contains(&"box".to_string()));
}

/// satisfies: `a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`:
/// the box is full and a take waits for it. Once work is submitted to its
/// branch, somebody waits for the take, and its run goes to the pool as every
/// other run does.
#[test]
fn a_take_somebody_waits_for_goes_to_the_pool() {
    let h = take_with_a_full_box("\"linux-x64\"");
    keeper(&h).step(BRANCH).unwrap();
    assert!(!h.doc().candidates.is_empty(), "the take is under no test");
    assert_eq!(pooled_on(&h, "linux-x64"), 0, "nobody waits for it");
    h.work("unit/a", "agent-a", &[("c/lib", Some("c2"))]);
    h.submit("unit/a");
    box_holding(&h, 12);
    keeper(&h).step(BRANCH).unwrap();
    assert!(pooled_on(&h, "linux-x64") > 0, "{:?}", pooled(&h));
}

/// satisfies: `a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`:
/// an asked run's wait for a pool is one wait however many rounds of the queue
/// come between, so with the box full it goes to the pool past the pool's
/// usual start of 90 seconds.
#[test]
fn an_asked_run_waits_the_pools_usual_start_once() {
    let h = with_pool_starting_in_90();
    signer(&h, "box", "box").step(BRANCH).unwrap();
    box_holding(&h, 12);
    let before = pooled_on(&h, "linux-x64");
    let asked = keeper(&h)
        .read_ask(BRANCH, h.tip().as_str(), &["a:test".into()])
        .unwrap()
        .expect("the ask is taken");
    keeper(&h).ask_checks(&asked).unwrap();
    let mut waited = Vec::new();
    for _ in 0..5 {
        keeper(&h).step(BRANCH).unwrap();
        waited.push(pooled_on(&h, "linux-x64") - before);
        h.w().advance(chrono::Duration::seconds(31));
        box_holding(&h, 12);
    }
    assert_eq!(waited, [0, 0, 0, 1, 1], "{:?}", h.doc().asked);
}

/// satisfies: `a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`,
/// run-claims' "A pool with no recorded start" and "No host of the run's
/// system": with the box full and the branch's records holding no start
/// of the pool, the run goes to the pool at once; and with a usual start of
/// 90 seconds but no live host that takes `linux-x64`, it goes at once too.
#[test]
fn a_run_goes_to_the_pool_at_once_with_no_host_or_no_start() {
    // A pool with no recorded start.
    let h = with_pool();
    h.w().hold_runs(true);
    keeper(&h).step(BRANCH).unwrap();
    signer(&h, "box", "box").step(BRANCH).unwrap();
    box_holding(&h, 12);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(h.doc().usual_start("forge"), None);
    assert_eq!(pooled_on(&h, "linux-x64"), 1, "at once");

    // No live host of the run's system: the lead is on macOS, where its
    // signer may claim nothing, and no box is alive.
    let h = with_pool();
    h.w().platform("macos", "aarch64");
    let h = pool_starting_in_90(h);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(pooled_on(&h, "linux-x64"), 2, "at once, whatever its start");
}

/// satisfies: `a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`,
/// run-claims' "A host with room that waits": the box, with room, could not
/// start a run on `linux-x64`, and waits. The lead counts none of its room
/// for the run, and starts it on `forge` at its next round, with no wait of
/// the pool's usual start of 90 seconds.
#[test]
fn a_host_that_waits_to_try_again_holds_no_run_from_the_pool() {
    let h = with_pool();
    // The lead is on macOS, where its signer may claim nothing.
    let lead = || {
        h.w().platform("macos", "aarch64");
        keeper(&h).step(BRANCH).unwrap();
        h.w().platform("linux", "x86_64");
    };
    h.w().hold_runs(true);
    h.work("unit/first", "agent-f", &[("b/lib", Some("b2"))]);
    h.submit("unit/first");
    lead();
    jobs_start_in_90(&h);
    lead();
    assert_eq!(h.doc().usual_start("forge"), Some(90));

    signer(&h, "box", "box").step(BRANCH).unwrap();
    box_holding(&h, 0);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    lead();
    assert_eq!(pooled_on(&h, "linux-x64"), 1, "the box has room");
    h.w().start_fails(Some("moon setup exited 1"));
    signer(&h, "box", "box").step(BRANCH).unwrap();
    let faults = h.doc().start_failures;
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert_eq!(faults[0].host, "box");
    box_holding(&h, 0);
    lead();
    assert_eq!(pooled_on(&h, "linux-x64"), 2, "at the next round");
}

/// satisfies: `a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`,
/// `a-taker-measures-the-lease-by-its-own-observation@3553d3e332cd`,
/// run-claims' "A new lead": host `b` takes the branch from the lead while
/// a run waits for the pool's usual start of 90 seconds, its box full, and
/// measures the wait from its own first round that saw the run open: it
/// gives the run to the pool no sooner than 90 seconds after it, though
/// the run has been open for longer.
#[test]
fn a_new_lead_measures_the_pools_wait_afresh() {
    let h = with_pool_starting_in_90();
    signer(&h, "box", "box").step(BRANCH).unwrap();
    box_holding(&h, 12);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(pooled_on(&h, "linux-x64"), 1, "the lead waits");
    // The lead stops; b, with no room of its own, waits out its lease by
    // its own observation and takes the branch.
    let b = || {
        let b = as_signer(&h, "b", Some("box"));
        h.w().no_room();
        b
    };
    b().step(BRANCH).unwrap();
    for _ in 0..2 {
        h.w().advance(chrono::Duration::seconds(160));
        box_holding(&h, 12);
        b().step(BRANCH).unwrap();
    }
    assert_eq!(h.doc().lead.as_deref(), Some("b"), "b took the branch");
    assert_eq!(pooled_on(&h, "linux-x64"), 1, "b's first sight of the run");
    h.w().advance(chrono::Duration::seconds(60));
    box_holding(&h, 12);
    b().step(BRANCH).unwrap();
    assert_eq!(
        pooled_on(&h, "linux-x64"),
        1,
        "60 seconds after b's first sight"
    );
    h.w().advance(chrono::Duration::seconds(31));
    box_holding(&h, 12);
    b().step(BRANCH).unwrap();
    assert_eq!(pooled_on(&h, "linux-x64"), 2, "past 90 seconds of b's own");
}

/// satisfies: `a-policy-lists-where-a-check-may-run@840893b4924b`,
/// check-places' "A build kept off an idle box" and "A check with no
/// entry": `[runs_on]` keeps `a:test` to the pool `forge`, and no key names
/// `#gate`. The box, of `linux-x64`, trusted and idle, claims the run of
/// `#gate` and no run of `a:test`, which the lead gives to `forge`, whether
/// the box leads the branch or another host does.
#[test]
fn a_host_claims_no_run_its_checks_keep_off_hosts() {
    let gate = || vec!["#gate".to_string()];
    let a_test = || vec!["a:test".to_string()];
    let pool = |held: &Option<String>| {
        held.as_deref()
            .is_some_and(|h| h.starts_with("pool/forge/"))
    };

    // The box leads, with room.
    let h = with_pool_placing("\"a:test\" = [\"forge\"]");
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    signer(&h, "box", "box").step(BRANCH).unwrap();
    signer(&h, "box", "box").step(BRANCH).unwrap();
    let held = held_runs(&h);
    assert_eq!(held.len(), 2, "{held:?}");
    assert_eq!(held[0], (gate(), Some("box".to_string())));
    assert_eq!(held[1].0, a_test());
    assert!(pool(&held[1].1), "{held:?}");
    assert_eq!(pooled(&h), [Some("linux-x64".to_string())]);

    // Another host leads, and the box, alive with room, steps.
    let h = with_pool_placing("\"a:test\" = [\"forge\"]");
    h.w().hold_runs(true);
    keeper(&h).step(BRANCH).unwrap();
    signer(&h, "box", "box").step(BRANCH).unwrap();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    signer(&h, "box", "box").step(BRANCH).unwrap();
    let held = held_runs(&h);
    assert_eq!(held[0], (gate(), Some("box".to_string())));
    assert_eq!(held[1].0, a_test());
    assert!(pool(&held[1].1), "{held:?}");
    assert_eq!(pooled(&h), [Some("linux-x64".to_string())]);
}

/// satisfies: `a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`,
/// run-claims' "Checks that may run only in pools": `[runs_on]` keeps
/// `#gate` to `forge`, whose usual start is 90 seconds, and the box, of
/// `linux-x64`, trusted, alive and holding nothing, has room. The lead
/// counts no host's room for the run, and starts it on `forge` at its first
/// round, with no wait; the box claims nothing.
#[test]
fn a_run_kept_to_pools_goes_to_its_pool_at_once() {
    let h = pool_starting_in_90(with_pool_and("\n[runs_on]\n\"#gate\" = [\"forge\"]\n"));
    signer(&h, "box", "box").step(BRANCH).unwrap();
    box_holding(&h, 0);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(pooled_on(&h, "linux-x64"), 2, "at its first round");
    assert_eq!(pooled_on(&h, "macos-arm64"), 2);
    signer(&h, "box", "box").step(BRANCH).unwrap();
    assert!(!claims(&h).contains(&"box".to_string()), "{:?}", claims(&h));
}

/// satisfies: `a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`,
/// run-claims' "A pool the run's checks may not use": the policy lists
/// `[pools.forge]` before `[pools.github]`, each with a runner for each
/// system, and `[runs_on]` keeps `#gate` to `github`. The lead starts each
/// run on `github`, and no job on `forge`.
#[test]
fn a_run_goes_only_to_a_pool_its_checks_may_use() {
    let h = with_pool_and(
        "\n[pools.github]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\n\
         signer = \"forge\"\nrunners = { linux-x64 = \"ubuntu-24.04\", macos-arm64 = \"macos-15\" }\n\
         \n[runs_on]\n\"#gate\" = [\"github\"]\n",
    );
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    let launched: Vec<(String, Option<String>)> = h
        .w()
        .launches()
        .iter()
        .map(|l| (l.pool.clone(), l.system.clone()))
        .collect();
    assert_eq!(
        launched,
        [
            ("github".to_string(), Some("linux-x64".to_string())),
            ("github".to_string(), Some("macos-arm64".to_string())),
        ]
    );

    // With no [runs_on], the first pool the policy lists takes them.
    let h = with_pool_and(
        "\n[pools.github]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\n\
         signer = \"forge\"\nrunners = { linux-x64 = \"ubuntu-24.04\", macos-arm64 = \"macos-15\" }\n",
    );
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    assert!(
        h.w().launches().iter().all(|l| l.pool == "forge"),
        "{:?}",
        h.w().launches()
    );
}

fn signer<'a>(h: &'a Harness, name: &str, signer: &str) -> Sluice<'a> {
    h.w().be_host(name);
    h.w().signs_as(signer);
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

/// satisfies: `a-pool-gets-a-run-only-when-no-live-host-has-room`,
/// `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`: a box with room
/// comes before the pool, and a full box leaves the run to the pool.
#[test]
fn s41_a_box_with_room_comes_before_the_pool() {
    let h = with_pool();
    h.w().hold_runs(true);
    keeper(&h).step(BRANCH).unwrap();
    signer(&h, "box", "box").step(BRANCH).unwrap();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    assert_eq!(h.w().wakes(), [BRANCH]);
    keeper(&h).step(BRANCH).unwrap();
    let launched: Vec<(Option<String>, String)> = h
        .w()
        .launches()
        .iter()
        .map(|l| (l.system.clone(), l.runner.clone()))
        .collect();
    // The box takes linux-x64; only macos-arm64, which no box runs, goes
    // to the pool.
    assert_eq!(launched, [(Some("macos-arm64".into()), "macos-15".into())]);
    signer(&h, "box", "box").step(BRANCH).unwrap();
    assert!(claims(&h).contains(&"box".to_string()));

    // A full box: the pool takes linux-x64 too.
    let h = with_pool();
    h.w().hold_runs(true);
    keeper(&h).step(BRANCH).unwrap();
    h.w().host_limit(0);
    signer(&h, "box", "box").step(BRANCH).unwrap();
    h.w().host_limit(4);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(h.w().launches().len(), 2);
}

/// satisfies: `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`,
/// `a-submission-reaches-its-outcome-with-its-submitters-host-off`,
/// `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`: every host of
/// the submitter is off; the pool's jobs run each system and the work lands;
/// a job its pool lost lapses and the run is started again.
#[test]
fn s19_a_pools_jobs_land_the_work_with_no_box() {
    let h = with_pool();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    let lead = || keeper(&h);
    lead().step(BRANCH).unwrap();
    let first: Vec<String> = h.w().launches().iter().map(|l| l.claim.clone()).collect();
    assert_eq!(first.len(), 2);
    // The macOS job is lost before it reports.
    h.w().end_job(&first[1]);
    lead().step(BRANCH).unwrap();
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Lapsed { host, .. } if *host == first[1])));
    assert_eq!(h.w().launches().len(), 3);
    // Each job the pool is given runs under its claim and reports; a
    // macOS job that replays keys only Linux proved runs them again.
    h.w().hold_runs(false);
    for _ in 0..6 {
        let jobs: Vec<String> = h
            .w()
            .launches()
            .iter()
            .map(|l| l.claim.clone())
            .filter(|c| *c != first[1])
            .collect();
        for c in &jobs {
            let job = signer(&h, c, "forge");
            for _ in 0..2 {
                job.step(BRANCH).unwrap();
            }
        }
        lead().step(BRANCH).unwrap();
        if h.sub(one).state == State::Landed {
            break;
        }
    }
    assert_eq!(h.sub(one).state, State::Landed);
}

/// satisfies: `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`: with
/// the host's one run another repository's, this repository's combination is
/// launched on its pool with no part of the host's bound held, and counts in
/// no repository's runs: the other repository's next run waits only for its
/// own to end.
#[test]
fn a_pools_launch_holds_no_part() {
    let h = with_pool();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    let lead = as_signer(&h, "lead", Some("box"));
    h.w().host_limit(1);
    h.w().other_runs(1);
    lead.step(BRANCH).unwrap();
    assert_eq!(
        h.w().launches().len(),
        2,
        "each system launched on the pool"
    );
    assert!(h.w().holds().is_empty(), "no part was held for a launch");
    assert_eq!(h.w().parts_held(), 0);
    let tests = &h.sluice().seams().tests;
    assert_eq!(
        tests.running().unwrap().queue,
        1,
        "only the other repository's run counts"
    );
    assert!(tests
        .hold(
            RunKind::Queue,
            BRANCH,
            &sluice_seams::DeclaredCost::EVEN_SHARE
        )
        .unwrap()
        .is_none());
    // The other repository's run ends: its next takes the host's run.
    h.w().other_runs(0);
    assert!(tests
        .hold(
            RunKind::Queue,
            BRANCH,
            &sluice_seams::DeclaredCost::EVEN_SHARE
        )
        .unwrap()
        .is_some());
}

/// Each claim in the branch's log, with the forge's words when its
/// dispatch went unanswered.
fn claimed(h: &Harness) -> Vec<(String, Option<String>)> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Claimed {
                host, unanswered, ..
            } => Some((host, unanswered)),
            _ => None,
        })
        .collect()
}

/// satisfies: `every-call-to-a-remote-runs-under-one-retry-policy`,
/// `a-claim-lapses-only-when-its-holder-shows-no-sign-of-life`,
/// `a-pools-job-start-is-its-claim-and-a-lost-job-lapses`: a run whose
/// dispatch went unanswered, as one the forge answered 502, is claimed after
/// one launch, never launched again under that claim, its claim's event
/// holding the forge's words; when no job of the claim runs, the next round
/// lapses it and launches the run once more, under a new claim.
#[test]
fn a_run_whose_dispatch_went_unanswered_is_claimed_once() {
    let h = with_pool();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    let lead = || keeper(&h);
    h.w().fail_next_launch(true);
    lead().step(BRANCH).unwrap();
    let first: Vec<String> = h.w().launches().iter().map(|l| l.claim.clone()).collect();
    assert_eq!(first.len(), 2, "each run launched once");
    let claims = claimed(&h);
    assert_eq!(claims.len(), 2, "{claims:?}");
    let (host, words) = &claims[0];
    assert_eq!(host, &first[0]);
    let words = words.as_deref().expect("the unanswered words");
    assert!(words.contains("its answer was not read: 502"), "{words}");
    assert_eq!(claims[1], (first[1].clone(), None));
    assert!(runs(&h)
        .iter()
        .any(|(host, state)| host.as_deref() == Some(first[0].as_str())
            && *state == sluice_core::records::RunState::Claimed));
    // Each claim was written before its dispatch, which is marked on it.
    let written = {
        let s = h.sluice();
        let line =
            sluice_core::line::Line::load(BRANCH, s.seams().state.read(BRANCH).unwrap()).unwrap();
        line.doc.candidates[0].runs.clone()
    };
    for r in &written {
        let k = r.claim.as_ref().expect("a claim");
        assert!(
            k.dispatched.as_deref().is_some_and(|d| d >= k.at.as_str()),
            "{k:?}"
        );
    }

    // A round while the job may run launches nothing more.
    lead().step(BRANCH).unwrap();
    assert_eq!(h.w().launches().len(), 2);

    // GitHub never took it: no job of the claim runs.
    h.w().end_job(&first[0]);
    lead().step(BRANCH).unwrap();
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Lapsed { host, .. } if *host == first[0])));
    let launches = h.w().launches();
    assert_eq!(launches.len(), 3);
    let again = &launches[2].claim;
    assert!(!first.contains(again), "{again} is a new claim");
    assert_eq!(launches[2].system, launches[0].system);
    assert_eq!(claimed(&h).last(), Some(&(again.clone(), None)));
}

/// satisfies: `every-call-to-a-remote-runs-under-one-retry-policy`,
/// `a-run-is-taken-only-by-a-written-claim`: a launch the forge refused fails
/// the round, and nothing is claimed by a dispatch: the claim written before
/// it ends with no outcome, naming the refusal.
#[test]
fn a_refused_launch_fails_the_round_with_nothing_claimed() {
    let h = with_pool();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.w().fail_next_launch(false);
    let e = keeper(&h).step(BRANCH).unwrap_err();
    assert!(format!("{e:#}").contains("404 Not Found"), "{e:#}");
    assert!(claimed(&h).is_empty(), "{:?}", claimed(&h));
    assert!(h.w().launches().is_empty());
    let written = {
        let s = h.sluice();
        let line =
            sluice_core::line::Line::load(BRANCH, s.seams().state.read(BRANCH).unwrap()).unwrap();
        line.doc.candidates[0].runs.clone()
    };
    let refused = written
        .iter()
        .find(|r| r.holder().is_some_and(|h| h.starts_with("pool/")))
        .expect("the claim written before its dispatch");
    assert_eq!(refused.state, sluice_core::records::RunState::Closed);
    let why = refused.ended.as_ref().and_then(|e| e.why.clone()).unwrap();
    assert!(why.contains("could not start: "), "{why}");
    assert!(why.contains("404 Not Found"), "{why}");

    // It is the pool's fault, on that run's system alone.
    let faults = h.doc().start_failures;
    assert_eq!(faults.len(), 1, "{faults:?}");
    let f = &faults[0];
    assert_eq!(
        (f.host.as_str(), f.step.as_str()),
        ("pool/forge", "dispatch")
    );
    assert_eq!((&f.system, f.runs), (&refused.system, 1));
    assert!(f.words.contains("404 Not Found"), "{}", f.words);

    // A dispatch whose answer was not read may have a job, and is none.
    h.w().fail_next_launch(true);
    keeper(&h).step(BRANCH).unwrap();
    assert_eq!(h.doc().start_failures, faults);
}

/// satisfies: `a-run-counts-only-through-a-signer-the-gate-trusts`,
/// `a-claim-counts-only-when-its-signer-may-make-it`: results signed by a
/// signer the shared branch does not name settle nothing there; a confinement
/// claim counts only from a signer that may make it.
#[test]
fn s18_a_signer_the_gate_does_not_trust_settles_nothing() {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\nconfined = true\n",
    ) + "\n[branches.\"bolt/y\"]\nrequire = [\"#gate\"]\nremote = \"origin\"\ntrust = [\"sessions\"]\n\
         \n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\nconfined = true\n\
         \n[signers.sessions]\nssh = \"s ssh-ed25519 BBBB\"\nconfined = false\n";
    let h = Harness::new(&p);
    h.w().init(
        "bolt/y",
        &[
            (".config/sluice.toml", &p),
            ("a/lib", "a1"),
            ("b/lib", "b1"),
            ("c/lib", "c1"),
        ],
    );
    // On bolt/x, whose gate trusts only box and only confined results, a
    // host signing as sessions settles nothing: the combination never
    // passes, and the branch is left as it was.
    h.w().signs_as("sessions");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    let sessions = || {
        h.w().be_host("s");
        h.sluice().as_peer(Peer {
            name: "s".into(),
            repository: "this-repository".into(),
            lease: Duration::from_secs(300),
            alive: Duration::from_secs(120),
            signer: Some("sessions".into()),
            systems: None,
            expire_after: sluice_core::EXPIRE_AFTER,
            version: None,
        })
    };
    for _ in 0..4 {
        sessions().step(BRANCH).unwrap();
    }
    assert_ne!(h.sub(one).state, State::Landed);
    assert!(h.w().moves().is_empty());
    assert!(claims(&h).is_empty());

    // On bolt/y, which trusts sessions and asks for no confinement, the
    // same host's results land the work, read as they are: unconfined.
    let head = h.w().work(&h.w().tip("bolt/y"), &[("a/lib", Some("a2"))]);
    h.w().session("unit/y", "agent-y", &head);
    let s = sessions();
    let y = s
        .submit(&sluice_core::SubmitRequest {
            head: sluice_core::SubmitHead::Worktree("unit/y".into()),
            branch: "bolt/y".into(),
            after: vec![],
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .unwrap()
        .unwrap()
        .id;
    for _ in 0..6 {
        sessions().step("bolt/y").unwrap();
    }
    assert_eq!(sessions().state(y).unwrap().unwrap().state, State::Landed);
}

/// satisfies: `one-lead-advances-a-branch-at-a-time`,
/// `a-lead-keeps-a-branch-only-by-writing-its-records`: `bolt/x` is on
/// origin, its policy trusts only `box`, host s signs as no one and submits
/// while no host leads it; s writes its submission and no lead, its rounds
/// are led, and a host signing as `box` with its key listed takes the lead at
/// its next round and tests the submission.
#[test]
fn a_host_whose_signature_the_branch_does_not_accept_never_leads() {
    let h = peers();
    h.w().be_host("s");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    for _ in 0..2 {
        assert_eq!(as_signer(&h, "s", None).step(BRANCH).unwrap(), Step::Led);
    }
    assert_eq!(h.doc().lead, None);
    assert!(took(&h).is_empty());
    assert!(h.w().requests().is_empty());
    assert!(!as_signer(&h, "s", None).keeps(BRANCH).unwrap());
    assert_eq!(on(&h, "a").step(BRANCH).unwrap(), Step::Stepped);
    assert_eq!(took(&h), [("a".to_string(), None)]);
    assert_eq!(h.w().requests().len(), 1, "a tests the submission");
}

/// satisfies: `a-run-is-taken-only-by-its-system-and-a-listed-key`: host k
/// signs as `box` with a key `bolt/x`'s policy does not list, and `bolt/x`'s
/// lead has been quiet past the lease; k does not take it, and keeps nothing,
/// so takes none of its pull requests in.
#[test]
fn a_host_with_an_unlisted_key_never_leads() {
    let h = peers();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    h.w().be_host("k");
    h.w().key_unlisted(true);
    assert_eq!(on(&h, "k").step(BRANCH).unwrap(), Step::Led);
    h.w().advance(chrono::Duration::minutes(10));
    assert_eq!(on(&h, "k").step(BRANCH).unwrap(), Step::Led);
    assert!(!on(&h, "k").keeps(BRANCH).unwrap());
    assert_eq!(took(&h), [("lead".to_string(), None)]);
    assert_eq!(h.doc().lead.as_deref(), Some("lead"));
}

/// satisfies: `a-taker-measures-the-lease-by-its-own-observation`,
/// `one-lead-advances-a-branch-at-a-time`: `bolt/x`'s lead is host a; a's key
/// is no longer listed, and host b, which `bolt/x` accepts, has a submission
/// waiting; a writes nothing more as lead, and b takes the branch once it has
/// seen its state stand for the lease.
#[test]
fn a_lead_the_branch_no_longer_accepts_is_taken_after_the_lease() {
    let h = peers();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.doc().lead.as_deref(), Some("a"));
    h.w().be_host("a");
    h.w().key_unlisted(true);
    let version = h.version();
    assert_eq!(on(&h, "a").step(BRANCH).unwrap(), Step::Led);
    assert_eq!(h.version(), version, "a writes nothing as lead");
    assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
    h.w().advance(chrono::Duration::minutes(6));
    assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Stepped);
    assert_eq!(
        took(&h).last().cloned(),
        Some(("b".to_string(), Some("a".to_string())))
    );
    assert_eq!(on(&h, "a").step(BRANCH).unwrap(), Step::Led);
}

/// The policy of [`peers`] that trusts the signer `other` in place of `box`.
fn trusts_other(h: &Harness) -> String {
    let p = h.file(&h.tip(), ".config/sluice.toml").unwrap();
    p.replace("trust = [\"box\"]", "trust = [\"other\"]")
        + "\n[signers.other]\nssh = \"other ssh-ed25519 BBBB\"\n"
}

/// How often a landing completed.
fn completed(h: &Harness) -> usize {
    let landed = |e: &sluice_events::Event| matches!(e, sluice_events::Event::LandingCompleted(_));
    h.w().events().iter().filter(|e| landed(e)).count()
}

/// A landing takes the lead's own signer out of the policy: that lead still
/// writes the landing's end, also where it stopped between the push and the
/// end, and begins nothing more. A host that signs as the signer that the
/// policy names now takes the branch once it has seen that for the lease,
/// though the lead stays connected.
#[test]
fn a_lead_that_landed_its_own_signer_away_ends_the_landing_and_nothing_more() {
    for crash in [false, true] {
        let h = peers();
        let policy = trusts_other(&h);
        h.work(
            "unit/p",
            "agent-p",
            &[(".config/sluice.toml", Some(&policy))],
        );
        let one = h.submit("unit/p");
        // It is tested behind the policy, and lands only after it.
        h.w().hold_runs(true);
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        let two = submit_on(&h, "a", "unit/a");
        let before = h.tip();
        on(&h, "a").step(BRANCH).unwrap();
        h.w().complete(&h.sub(one).tested.unwrap().combination);
        if crash {
            h.w().crash(sluice_fakes::Crash::AfterMove);
        }
        for _ in 0..8 {
            let _ = on(&h, "a").step(BRANCH);
        }
        assert_ne!(h.tip(), before, "it landed");
        assert_eq!(completed(&h), 1, "crash: {crash}");
        assert_eq!(h.sub(one).state, State::Landed);

        let said = h.w().events();
        let ended =
            |e: &sluice_events::Event| matches!(e, sluice_events::Event::LandingCompleted(_));
        let after = said.iter().skip_while(|e| !ended(e)).skip(1);
        let after: Vec<&str> = after.map(sluice_events::Event::name).collect();
        assert!(after.is_empty(), "{after:?}");
        h.w().says_signer("b", "other");
        let version = h.version();
        for minute in 0..3 {
            assert_eq!(on(&h, "a").step(BRANCH).unwrap(), Step::Led, "{minute}");
            let b = as_signer(&h, "b", Some("other"));
            assert_eq!(b.step(BRANCH).unwrap(), Step::Led, "{minute}");
            // Both stay connected.
            for _ in 0..2 {
                h.w().advance(chrono::Duration::seconds(29));
                let _ = on(&h, "a").step(BRANCH);
                let _ = as_signer(&h, "b", Some("other")).step(BRANCH);
            }
        }
        assert_eq!(h.version(), version, "nobody decides");
        assert_eq!(h.doc().lead.as_deref(), Some("a"));
        for _ in 0..6 {
            h.w().advance(chrono::Duration::seconds(20));
            let _ = on(&h, "a").step(BRANCH);
            let _ = as_signer(&h, "b", Some("other")).step(BRANCH);
        }
        assert_eq!(h.doc().lead.as_deref(), Some("b"));
        assert_eq!(h.sub(two).state, State::Testing);
    }
}

/// Right before a host takes a branch, it reads it at the remote and judges
/// itself again by what it finds there: a policy that does not name its
/// signer any more, pushed since this host's last read, keeps it out.
#[test]
fn a_host_is_judged_again_at_the_remote_before_it_takes_a_branch() {
    for changed in [false, true] {
        let h = peers();
        h.w().hold_runs(true);
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        h.submit("unit/a");
        // b has read the branch, whose lead is away then.
        on(&h, "a").step(BRANCH).unwrap();
        on(&h, "b").step(BRANCH).unwrap();
        h.w().advance(chrono::Duration::minutes(10));
        let policy = trusts_other(&h);
        if changed {
            h.w()
                .hand_commit(BRANCH, &[(".config/sluice.toml", Some(&policy))]);
        }
        assert_eq!(on(&h, "b").keeps(BRANCH).unwrap(), !changed);
        let lead = if changed { "a" } else { "b" };
        assert_eq!(h.doc().lead.as_deref(), Some(lead));
    }
}

/// The list of who is connected is asked for anew right before a host takes a
/// branch: a lead that is back by then keeps it.
#[test]
fn a_lead_that_is_back_keeps_its_branch() {
    for back in [false, true] {
        let h = peers();
        h.w().hold_runs(true);
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        h.submit("unit/a");
        on(&h, "a").step(BRANCH).unwrap();
        on(&h, "b").step(BRANCH).unwrap();
        h.w().advance(chrono::Duration::minutes(10));
        if back {
            h.w().is_back("a");
        }
        assert_eq!(on(&h, "b").keeps(BRANCH).unwrap(), !back);
        let lead = if back { "a" } else { "b" };
        assert_eq!(h.doc().lead.as_deref(), Some(lead));
    }
}

/// The store is told what the remote said to each push: of the lead ref, of
/// a head, of a landing, of a removal, and of one with no answer.
#[test]
fn the_store_is_told_what_the_remote_said_to_each_push() {
    use sluice_seams::RemoteSaid::{Answered, LeadMoved, LeadRefused, Unreached};
    let h = peers();
    h.w().on_remote(BRANCH);
    h.w().refuses_lead_ref("a", true);
    assert!(on(&h, "a").step(BRANCH).is_err());
    assert_eq!(h.w().remote_said("a"), [LeadRefused]);
    // The remote is asked again only after a while, which grows.
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.w().remote_said("a").len(), 1);
    h.w().advance(chrono::Duration::seconds(5));
    assert!(on(&h, "a").step(BRANCH).is_err());
    h.w().refuses_lead_ref("a", false);
    h.w().advance(chrono::Duration::seconds(9));
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.w().remote_said("a").len(), 2);
    h.w().advance(chrono::Duration::seconds(1));
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.w().remote_said("a")[2..], [LeadMoved]);

    h.w().another_clone(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = submit_on(&h, "a", "unit/a");
    assert_eq!(h.w().remote_said("a")[3..], [Answered]);
    h.w().next_push_unread(sluice_fakes::Unread::Lost);
    while on(&h, "a").step(BRANCH).is_ok() {}
    assert_eq!(h.w().remote_said("a")[4..], [Unreached]);
    h.w().advance(chrono::Duration::seconds(5));
    for _ in 0..4 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    // The lead ref in a new term, and the landing.
    assert_eq!(h.w().remote_said("a")[5..], [LeadMoved, LeadMoved]);
}

/// Two hosts that the remote refuses the lead ref do not take the branch from
/// each other again and again: each waits its own time first.
#[test]
fn a_host_whose_own_move_was_refused_waits_before_it_takes_the_branch() {
    use sluice_seams::State as _;
    let refused = |h: &Harness, host: &str| {
        h.w().be_host(host);
        let said = sluice_seams::RemoteSaid::LeadRefused;
        h.f.state.remote_said(BRANCH, said).unwrap();
    };
    let h = peers();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    on(&h, "a").step(BRANCH).unwrap();
    // The first move by a process of a that began since is refused.
    h.w().restarts("a");
    refused(&h, "a");
    let alive = |seconds: i64| {
        for _ in 0..seconds / 10 {
            h.w().advance(chrono::Duration::seconds(10));
            for host in ["a", "b"] {
                h.w().shows(sluice_seams::Alive {
                    host: host.into(),
                    ..sluice_seams::Alive::default()
                });
            }
        }
    };
    alive(290);
    // Its sixth refusal in a row: b waits 160 seconds.
    for _ in 0..6 {
        refused(&h, "b");
    }
    alive(20);
    assert!(!on(&h, "b").keeps(BRANCH).unwrap(), "it waits its own time");
    assert_eq!(h.doc().lead.as_deref(), Some("a"), "and takes no term");
    alive(140);
    assert!(on(&h, "b").keeps(BRANCH).unwrap());
    assert_eq!(h.doc().lead.as_deref(), Some("b"));
}

/// The policy takes the lead's key out while a run of it goes on: another
/// host takes the branch, and the run is not lost for it.
#[test]
fn a_host_that_may_not_lead_keeps_its_claims() {
    let h = peers();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(claims(&h), ["a"]);
    h.w().be_host("a");
    h.w().key_unlisted(true);
    for _ in 0..24 {
        let _ = on(&h, "a").step(BRANCH);
        let _ = on(&h, "b").step(BRANCH);
        h.w().advance(chrono::Duration::seconds(20));
    }
    assert_eq!(h.doc().lead.as_deref(), Some("b"));
    assert_eq!(lapses(&h), 0, "a is there, and its run goes on");
}

/// A submit pushes its head also where this computer leads the branch and
/// holds another clone of the repository, in which the next step can run.
#[test]
fn a_submit_pushes_its_head_where_another_clone_is_here() {
    let h = peers();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    submit_on(&h, "a", "unit/a");
    on(&h, "a").step(BRANCH).unwrap();
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    submit_on(&h, "a", "unit/b");
    assert!(h.w().published().is_empty(), "one clone pushes no head");
    h.w().another_clone(true);
    let head = h.work("unit/c", "agent-c", &[("c/lib", Some("c2"))]);
    submit_on(&h, "a", "unit/c");
    assert_eq!(h.w().published(), [head]);
}

/// satisfies: `a-lead-keeps-a-branch-only-by-writing-its-records`,
/// `a-taker-measures-the-lease-by-its-own-observation`: `bolt/x` is on
/// origin and a landing brings a policy naming no signers; host s, which
/// signs as no one, steps it while no host leads it, and takes the lead.
#[test]
fn any_host_leads_a_branch_on_a_remote_whose_policy_names_no_signer() {
    let h = peers();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    let unsigned = sluice_conformance::policy(false, "fail", 4);
    h.w()
        .hand_commit(BRANCH, &[(".config/sluice.toml", Some(&unsigned))]);
    as_signer(&h, "s", None).step(BRANCH).unwrap();
    assert_eq!(took(&h), [("s".to_string(), None)]);
    assert_eq!(h.doc().lead.as_deref(), Some("s"));
}

fn lapses(h: &Harness) -> usize {
    h.events()
        .into_iter()
        .filter(|e| matches!(e, Event::Lapsed { .. }))
        .count()
}

/// satisfies: `a-lead-keeps-a-branch-only-by-writing-its-records`,
/// `one-lead-advances-a-branch-at-a-time`: host a leads `bolt/x` and runs a
/// combination that takes 25 minutes against a five-minute lease, while host
/// b, which `bolt/x` accepts, steps every minute; a stays connected, so b
/// never takes `bolt/x`, the run's claim stands, and a lands the
/// combination once its run passes.
#[test]
fn a_lead_keeps_its_branch_through_a_run_longer_than_the_lease() {
    let h = peers();
    let p = h.file(&h.tip(), ".config/sluice.toml").unwrap();
    h.w().hand_commit(
        BRANCH,
        &[(
            ".config/sluice.toml",
            Some(&p.replace("timeout = \"20m\"", "timeout = \"40m\"")),
        )],
    );
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.w().live_runs(), 1, "a runs the combination");
    for _ in 0..25 {
        h.w().advance(chrono::Duration::minutes(1));
        on(&h, "a").step(BRANCH).unwrap();
        assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
    }
    assert_eq!(took(&h), [("a".to_string(), None)]);
    assert_eq!(lapses(&h), 0);
    h.w().complete_all();
    for _ in 0..4 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(took(&h), [("a".to_string(), None)]);
}

/// satisfies: `a-lead-keeps-a-branch-only-by-writing-its-records`: host a
/// leads `bolt/x` and no run of it is claimed, under test or open; a's rounds
/// write nothing that changes nothing, however long.
#[test]
fn a_lead_with_no_live_run_writes_nothing_to_keep_it() {
    let h = peers();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    for _ in 0..4 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    on(&h, "a").step(BRANCH).unwrap();
    let version = h.version();
    for _ in 0..12 {
        h.w().advance(chrono::Duration::minutes(5));
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.version(), version, "nothing written to keep it");
}

/// A branch whose gate trusts `trust`, its signers `box`, this rig's hosts,
/// and `forge`, a pool's on GitHub.
fn with_forge_signer(trust: &str) -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        &format!("trust = {trust}\nremote = \"origin\"\n"),
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
         \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n";
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h
}

/// `head`, a pull request's head onto the branch, run as `sluice-pr`'s run
/// job runs it, on host `job`, under no claim, and its results recorded
/// signed by `signer`, as the records read back the bundle `sluice job
/// record --head` adds.
fn head_run(h: &Harness, head: &sluice_seams::Rev, signer: &str) {
    use sluice_core::records::{to_line, ResultLine};
    h.w().be_host("job");
    let s = h.sluice();
    let sluice_core::Started::Running(run) = s.start_head(BRANCH, head, None, "forge").unwrap()
    else {
        panic!("the head's run started");
    };
    let sluice_seams::Progress::Finished(report) = s.seams().tests.progress(&run).unwrap() else {
        panic!("the head's run finished");
    };
    let at = "2026-11-16T03:00:00Z";
    let lines: Vec<u8> = report
        .tasks
        .iter()
        .flat_map(|t| {
            to_line(&ResultLine::of(
                at,
                t,
                &report.executor,
                BRANCH,
                head,
                None,
                None,
            ))
        })
        .collect();
    h.w().signs_as(signer);
    h.w().record_results(&lines);
    h.w().signs_as("box");
}

/// satisfies: `a-policy-lists-where-a-check-may-run@840893b4924b`,
/// check-places' "A host's check on a pull request": the policy names
/// `[pools.forge]`, the branch requires `#gate` and `a:test`, and `[runs_on]`
/// keeps `#gate` to the hosts. A pull request's head run on `forge` holds
/// `a:test` and not `#gate`, and costs `a:test`'s cost, not `#gate`'s; a
/// head run in a pool none of the gate's checks may run in starts nothing.
#[test]
fn a_heads_run_holds_only_the_checks_its_pool_may_run() {
    let p = pool_policy(
        "\n[costs]\n\"#gate\" = { cores = 8 }\n\"a:test\" = { cores = 2 }\n\
         \n[runs_on]\n\"#gate\" = [\"hosts\"]\n",
    )
    .replace("require = [\"#gate\"]", "require = [\"#gate\", \"a:test\"]");
    let h = Harness::new(&p);
    h.w().signs_as("box");
    let head = h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.w().be_host("job");
    h.w().host_allocation(12, 48 << 30, 3);
    let s = h.sluice();
    let started = s
        .start_head(BRANCH, &head, Some("linux-x64"), "forge")
        .unwrap();
    assert!(
        matches!(started, sluice_core::Started::Running(_)),
        "{started:?}"
    );
    let request = h.w().requests().pop().expect("the head's run");
    assert_eq!(request.required, ["a:test"]);
    assert_eq!(
        h.w().held_costs().last().map(|c| c.cores),
        Some(2),
        "a:test's cost, not #gate's"
    );

    // Every check kept to the hosts: the run starts nothing.
    let p = pool_policy("\n[runs_on]\n\"#gate\" = [\"hosts\"]\n");
    let h = Harness::new(&p);
    h.w().signs_as("box");
    let head = h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.w().be_host("job");
    let started = h
        .sluice()
        .start_head(BRANCH, &head, Some("linux-x64"), "forge")
        .unwrap();
    assert!(
        matches!(&started, sluice_core::Started::NothingAsked(why) if why.contains("forge")),
        "{started:?}"
    );
    assert!(h.w().requests().is_empty());
}

/// satisfies: `a-pass-on-one-system-never-stands-for-another@d3e870c68add`,
/// check-places' "Each system's archive on a pull request": the branch
/// requires one archive on each Linux system by `systems_for`, `#gate` on
/// both, and `a:test` on no system. A pull request's head run on a system
/// holds that system's archive and not the other's, one on no named system
/// only `a:test`, and one on a system the gate asks nothing of starts
/// nothing.
#[test]
fn a_heads_run_holds_only_the_checks_the_gate_asks_of_its_system() {
    let gate = |require: &str| {
        pool_policy(
            "linux-arm64 = { os = \"linux\", arch = \"aarch64\" }\n\
             \n[branches.\"bolt/*\".systems_for]\n\"a:dist-x64\" = [\"linux-x64\"]\n\
             \"a:dist-arm64\" = [\"linux-arm64\"]\n\"a:test\" = []\n",
        )
        .replace(
            "systems = [\"linux-x64\", \"macos-arm64\"]\n",
            "systems = [\"linux-x64\", \"linux-arm64\"]\n",
        )
        .replace("require = [\"#gate\"]", &format!("require = {require}"))
    };
    let all = "[\"#gate\", \"a:dist-x64\", \"a:dist-arm64\", \"a:test\"]";
    let archives = "[\"a:dist-x64\", \"a:dist-arm64\"]";
    let held = |require: &str, system: Option<&str>| {
        let h = Harness::new(&gate(require));
        h.w().signs_as("box");
        let head = h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        h.w().be_host("job");
        let started = h.sluice().start_head(BRANCH, &head, system, "forge");
        (
            started.unwrap(),
            h.w().requests().pop().map(|r| (r.required, r.system)),
        )
    };
    for (system, checks) in [
        (Some("linux-x64"), &["#gate", "a:dist-x64", "a:test"][..]),
        (Some("linux-arm64"), &["#gate", "a:dist-arm64", "a:test"]),
        (None, &["a:test"]),
    ] {
        let (_, request) = held(all, system);
        let (required, on) = request.expect("the head's run");
        assert_eq!(required, checks, "{system:?}");
        assert_eq!(on.as_deref(), system);
    }
    let (started, request) = held(archives, Some("macos-arm64"));
    assert!(
        matches!(&started, sluice_core::Started::NothingAsked(why) if why.contains("macos-arm64")),
        "{started:?}"
    );
    assert!(request.is_none());
}

/// satisfies: `a-pull-requests-head-run-counts-by-its-key`,
/// `a-replay-counts-only-through-a-trusted-pass-for-its-key`: a pull
/// request's head run, signed by a signer the gate trusts, counts for a
/// combination by key: its replay is proven, and nothing runs again.
#[test]
fn s40_a_pull_requests_head_runs_count_by_key() {
    let h = with_forge_signer("[\"box\", \"forge\"]");
    let head = h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    head_run(&h, &head, "forge");
    let ran = h.w().observed().len();
    let one = h.submit("unit/a");
    for _ in 0..6 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.w().observed().len(), ran, "nothing ran again");
    assert!(!h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Unproven { .. })));
    assert!(!h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Opened { run: 1, .. })));
}

/// satisfies: `a-pull-requests-head-run-counts-by-its-key`,
/// `a-replay-counts-only-through-a-trusted-pass-for-its-key`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts`: a head run signed by
/// a signer the gate does not trust proves no replay, and its checks
/// run again.
#[test]
fn a_head_run_by_an_untrusted_signer_counts_for_nothing() {
    let h = with_forge_signer("[\"box\"]");
    let head = h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    head_run(&h, &head, "forge");
    let ran = h.w().observed().len();
    let one = h.submit("unit/a");
    for _ in 0..8 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert!(h
        .events()
        .iter()
        .any(|e| matches!(e, Event::Unproven { .. })));
    assert!(h.w().observed().len() > ran, "its checks ran again");
}

/// [`peers`], each sluice it makes the instance `name` signing as `box`,
/// with the branch itself kept on origin, as a host binds a branch whose
/// policy names `remote` and signers.
fn peer_host(name: &str) -> Harness {
    let h = peers().as_peer(Peer {
        name: name.into(),
        signer: Some("box".into()),
        ..Peer::default()
    });
    h.w().be_host(name);
    h.w().on_remote(BRANCH);
    h
}

/// satisfies: `a-run-counts-only-through-a-signer-the-gate-trusts`,
/// `a-signers-run-records-are-only-added-to`: the walkthrough's two heads
/// pass and land in order with the branch and its records on its remote,
/// every result signed by this host.
#[test]
fn s1_two_heads_pass_and_land_in_order_with_the_records_on_the_remote() {
    sluice_conformance::shared::s1_two_heads_pass_and_land_in_order(&peer_host("box-host"));
}

/// `worktree`'s head submitted to the branch through `s`, a session's
/// sluice on its host.
fn submit_through(h: &Harness, s: Sluice<'_>, worktree: &str) -> u64 {
    submit_for(h, s, worktree, None)
}

/// [`submit_through`], for the drive `drive`.
fn submit_for(h: &Harness, s: Sluice<'_>, worktree: &str, drive: Option<&str>) -> u64 {
    s.submit(&SubmitRequest {
        head: SubmitHead::Worktree(h.place(worktree)),
        branch: BRANCH.into(),
        after: Vec::new(),
        priority: 0,
        subject: None,
        trace: None,
        drive: drive.map(str::to_string),
    })
    .expect("submit runs")
    .expect("accepted")
    .id
}

/// `worktree`'s head submitted by a session on host `host`, which signs as
/// `box`, its driver naming that host.
fn submit_on(h: &Harness, host: &str, worktree: &str) -> u64 {
    h.w().from_host(worktree, host);
    submit_through(h, on(h, host), worktree)
}

/// Whether any combination of the branch holds the submission `id`.
fn formed(h: &Harness, id: u64) -> bool {
    h.doc()
        .candidates
        .iter()
        .any(|c| c.submissions.contains(&id))
}

/// Whether the branch's log blames any submission.
fn blamed_any(h: &Harness) -> bool {
    h.events().iter().any(|e| matches!(e, Event::Blamed { .. }))
}

/// Host `host` takes the branch from the lead that wrote last, once the
/// lease has passed by its own observation.
fn take_after_the_lease(h: &Harness, host: &str) {
    assert_eq!(on(h, host).step(BRANCH).unwrap(), Step::Led);
    h.w().advance(chrono::Duration::minutes(6));
    on(h, host).step(BRANCH).unwrap();
    assert_eq!(h.doc().lead.as_deref(), Some(host));
}

/// satisfies: `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`:
/// host `a` submitted `#1` while it led the branch, so its head stayed in
/// `a`'s clone; `a` went quiet and `b` took the branch. Back, `a`'s first
/// round pushes the head, `b`'s next round forms it, and none of `a`'s
/// later rounds pushes it again.
#[test]
fn a_host_back_after_another_took_its_branch_pushes_its_head_once() {
    let h = peers();
    h.w().hosts_apart(true);
    assert!(on(&h, "a").keeps(BRANCH).unwrap());
    let head = h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = submit_on(&h, "a", "unit/a");
    assert_eq!(h.w().head_pushes(), 0, "a leads: its head stays");
    take_after_the_lease(&h, "b");
    assert!(!formed(&h, one), "b lacks the head");
    assert_eq!(h.sub(one).state, State::Queued);
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.w().remote_heads(), std::slice::from_ref(&head));
    assert_eq!(h.w().head_pushes(), 1);
    on(&h, "b").step(BRANCH).unwrap();
    assert!(formed(&h, one), "b formed it once the head arrived");
    for _ in 0..3 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.w().head_pushes(), 1, "pushed once");
}

/// The branch led by `b`, with `#3` and `#5` submitted on `b` and `#4`
/// between them on `a`, whose head stayed in `a`'s clone: `a`, `b` and
/// `b`'s submissions, by number.
fn a_head_only_a_quiet_host_holds(h: &Harness) -> (u64, u64, u64) {
    h.w().hosts_apart(true);
    h.w().be_host("b");
    h.work("unit/c", "agent-c", &[("c/lib", Some("c2"))]);
    let three = submit_on(h, "b", "unit/c");
    h.w().be_host("a");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let four = submit_on(h, "a", "unit/a");
    h.w().be_host("b");
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let five = submit_on(h, "b", "unit/b");
    assert_eq!(h.w().head_pushes(), 0, "no host led: each head stayed");
    (three, four, five)
}

/// satisfies: `a-submission-reaches-its-outcome-with-its-submitters-host-off`,
/// `every-entry-is-in-the-branchs-one-chain-and-lands-in-its-order`: the
/// lead lacks `#4`'s head after its ask, since only quiet `a` holds it. It
/// tests and lands `#3`, ahead of it, forms nothing holding `#4` or `#5`
/// behind it, and blames, withdraws and removes no one.
#[test]
fn a_lead_lacking_a_head_lands_what_is_ahead_and_blames_no_one() {
    let h = peers();
    let (three, four, five) = a_head_only_a_quiet_host_holds(&h);
    for _ in 0..8 {
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.doc().lead.as_deref(), Some("b"));
    assert_eq!(h.sub(three).state, State::Landed);
    for id in [four, five] {
        assert_eq!(h.sub(id).state, State::Queued, "#{id} waits");
        assert!(!formed(&h, id), "nothing holds #{id}");
    }
    assert!(!blamed_any(&h));
    assert!(h.w().delivered_to("agent-a").is_empty());
    assert_eq!(h.w().moves().len(), 1);
}

/// satisfies: `a-submission-reaches-its-outcome-with-its-submitters-host-off`:
/// once `a` starts and pushes `#4`'s head, the lead's next round that asks
/// the remote forms `#4` and `#5` behind it, and both land in order.
#[test]
fn a_lead_forms_a_head_once_it_arrives() {
    let h = peers();
    let (three, four, five) = a_head_only_a_quiet_host_holds(&h);
    for _ in 0..8 {
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(three).state, State::Landed);
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.w().head_pushes(), 1);
    on(&h, "b").step(BRANCH).unwrap();
    assert!(formed(&h, four));
    for _ in 0..8 {
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(four).state, State::Landed);
    assert_eq!(h.sub(five).state, State::Landed);
    assert!(!blamed_any(&h));
    let landed: Vec<u64> = h
        .events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Landed { ids, .. } => Some(ids),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(landed, [three, four, five], "in the chain's order");
}

/// satisfies: `a-submission-reaches-its-outcome-with-its-submitters-host-off`:
/// host `a` leads the branch and a session on it submits `#1`; `a` is
/// switched off before a run of it opens anywhere else. `b` takes the
/// branch after the lease, and `#1` waits for its head from `a`, blamed by
/// no one; once `a` starts again and pushes it, `b` tests `#1` and lands
/// it.
#[test]
fn the_leads_own_submission_waits_for_its_host() {
    let h = peers();
    h.w().hosts_apart(true);
    assert!(on(&h, "a").keeps(BRANCH).unwrap());
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = submit_on(&h, "a", "unit/a");
    take_after_the_lease(&h, "b");
    for _ in 0..4 {
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Queued, "it waits for a");
    assert!(!formed(&h, one));
    assert!(!blamed_any(&h));
    on(&h, "a").step(BRANCH).unwrap();
    for _ in 0..8 {
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.w().moves().len(), 1);
    assert!(h.message(&h.tip()).contains(&format!("#{one}")));
}

/// satisfies: `a-submission-reaches-its-outcome-with-its-submitters-host-off`,
/// `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`,
/// `a-run-counts-only-through-a-signer-the-gate-trusts`: a session on a host
/// the branch does not accept as its lead submits, pushing its head, and its
/// host goes away; another host, with no session of its own, fetches the
/// head, keeps the branch, tests the submission and lands it, naming it; the
/// first host reads it landed from the records. The head leaves the remote
/// with the write of its finished record
/// (`remote_refs::tests::a_finished_submissions_head_leaves_the_remote_with_its_write`).
#[test]
fn a_submission_one_host_made_lands_by_another() {
    let h = peers();
    h.w().hosts_apart(true);
    h.w().be_host("a");
    let head = h.work("unit/x", "agent-x", &[("a/lib", Some("a2"))]);
    let id = submit_through(&h, as_signer(&h, "a", None), "unit/x");
    assert_eq!(h.w().published(), std::slice::from_ref(&head));
    for _ in 0..8 {
        if h.sub(id).state == State::Landed {
            break;
        }
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(id).state, State::Landed);
    assert_eq!(took(&h), [("b".to_string(), None)]);
    assert_eq!(h.w().moves().len(), 1);
    assert!(h.message(&h.tip()).contains(&format!("#{id}")));
    h.w().be_host("a");
    assert_eq!(h.sub(id).state, State::Landed, "read landed on a");
}

/// satisfies: `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`:
/// with the branch's records on its remote, a session on the host that leads
/// the branch submits, and its head stays in that host's clone: the remote
/// holds no head of it.
#[test]
fn the_lead_submits_and_pushes_no_head() {
    let h = peers();
    h.w().hosts_apart(true);
    h.w().be_host("a");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    submit_on(&h, "a", "unit/a");
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.doc().lead.as_deref(), Some("a"));
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let two = submit_on(&h, "a", "unit/b");
    assert_eq!(h.sub(two).state, State::Queued, "the submission is written");
    assert!(h.w().remote_heads().is_empty());
    assert_eq!(h.w().head_pushes(), 0);
}

/// satisfies: `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`:
/// a session on a host submits to a branch whose records name another host
/// as its lead, and its head is on the remote before the submission is
/// written.
#[test]
fn a_submit_to_a_branch_another_host_leads_pushes_its_head() {
    let h = peers();
    h.w().hosts_apart(true);
    assert!(on(&h, "b").keeps(BRANCH).unwrap());
    assert_eq!(h.doc().lead.as_deref(), Some("b"));
    h.w().be_host("a");
    let head = h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = submit_on(&h, "a", "unit/a");
    assert_eq!(h.sub(one).head, head);
    assert_eq!(h.w().remote_heads(), std::slice::from_ref(&head));
    assert_eq!(h.w().head_pushes(), 1);
}

/// satisfies: `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`:
/// a session on a host that signs as no one the branch's policy trusts
/// submits while no host leads the branch, and its head is on the remote
/// before the submission is written.
#[test]
fn a_host_the_branch_does_not_accept_as_its_lead_pushes_its_head() {
    let h = peers();
    h.w().hosts_apart(true);
    h.w().be_host("s");
    let head = h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = submit_through(&h, as_signer(&h, "s", None), "unit/a");
    assert_eq!(h.doc().lead, None, "no host leads it");
    assert_eq!(h.sub(one).head, head);
    assert_eq!(h.w().remote_heads(), std::slice::from_ref(&head));
    assert_eq!(h.w().head_pushes(), 1);
}

/// satisfies: `a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never`,
/// `a-release-ends-everything-started-in-its-place`: with the branch's
/// records on its remote, the round after one of the host's runs ended, while
/// another of its runs still tests and says what its tasks are, keeps those
/// tasks under the lock it took, lands what passed and releases the ended
/// run's try in that round. On 2026-11-12 every round of such a branch was
/// refused at its tasks, so a host's tries stayed with their places.
#[test]
fn a_finished_try_is_released_while_another_run_tests() {
    use sluice_core::records::RunState;
    use sluice_seams::{State as Records, TaskProgress, TaskState};
    let h = peer_host("box-host");
    h.w().hold_runs(true);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let b = h.submit("unit/b");
    let a = h.submit("unit/a");
    assert_eq!(h.step(), Step::Stepped);
    assert_eq!(h.tested(), [vec![b], vec![b, a]]);
    let of = |ids: &[u64]| {
        let doc = h.doc();
        let c = doc
            .candidates
            .iter()
            .find(|c| c.submissions == ids)
            .expect("the combination is formed")
            .clone();
        let place = c.runs[0].place.clone().expect("a place");
        (c, place)
    };
    let (first, first_place) = of(&[b]);
    let (both, second_place) = of(&[b, a]);
    h.w().complete(&first.revision);
    let running = TaskProgress {
        target: "a:test".into(),
        state: TaskState::Running,
        started: None,
        ended: None,
        exit: None,
    };
    h.w()
        .says_tasks(&both.revision, std::slice::from_ref(&running));

    assert_eq!(h.step(), Step::Stepped);
    assert_eq!(h.sub(b).state, State::Landed);
    assert!(
        !h.live_places().contains(&first_place),
        "{first_place} is left"
    );
    assert_eq!(h.releases_of(&first_place), 1);
    assert!(h.live_places().contains(&second_place));
    let doc = h.doc();
    let still = doc.candidates.iter().find(|c| c.id == both.id).unwrap();
    assert_eq!(still.runs[0].state, RunState::Running);
    let kept = Records::progress(&h.f.state, BRANCH).unwrap();
    assert_eq!(kept.get(&both.id), Some(&vec![running]));

    h.withdraw(a, sluice_core::Requester::Session("agent-a".into()));
    h.step();
    assert!(h.live_places().is_empty(), "{:?}", h.live_places());
}

/// satisfies: `each-host-reads-a-shared-branchs-records-while-another-is-unreachable`,
/// `a-refused-remote-read-is-logged-once-per-cause-and-host`: with the
/// branch's records on its remote, a read the remote refuses leaves the
/// branch's view as last fetched, saying it is stale in the remote's words
/// and naming no revision of it; once the remote answers, it names one again.
#[test]
fn a_branch_read_stale_is_shown_as_last_fetched_naming_no_revision() {
    let h = peer_host("box-host");
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.step();
    let said = "fatal: 'origin' does not appear to be a git repository";
    h.w().refuse_state_reads(BRANCH, Some(said));
    let view = h.sluice().branch_view_of(BRANCH).unwrap();
    let stale = view.stale.clone().expect("stale");
    assert!(stale.contains("origin") && stale.contains(said), "{stale}");
    assert_eq!(view.revision, None);
    assert_eq!(view.submissions.len(), 1, "the records last fetched");
    h.w().refuse_state_reads(BRANCH, None);
    let view = h.sluice().branch_view_of(BRANCH).unwrap();
    assert_eq!(view.stale, None);
    assert!(view.revision.is_some());
}

/// A branch on its remote that requires `require` on `macos-arm64`, trusts
/// the signers `sessions`, `studio` and `forge`, and names `[pools.studio]`,
/// the hosts that sign as `studio`, before `[pools.forge]`, on GitHub, which
/// has a runner for `macos-arm64`; with `runs_on` as its `[runs_on]` table.
/// `deneb` signs as `sessions` and `studio` as `studio`, both on macOS.
fn studio_policy(require: &str, runs_on: &str) -> String {
    let require = format!("require = [\"{require}\"]");
    policy(false, "fail", 4)
        .replace("require = [\"#gate\"]", &require)
        .replace(
            "trust = [\"open\", \"sandbox\", \"container\"]\n",
            "trust = [\"sessions\", \"studio\", \"forge\"]\nremote = \"origin\"\n\
             systems = [\"macos-arm64\"]\n",
        )
        + "\n[signers.sessions]\nssh = \"deneb ssh-ed25519 AAAA\"\nsystems = [\"macos-arm64\"]\n\
           \n[signers.studio]\nssh = \"studio ssh-ed25519 BBBB\"\nsystems = [\"macos-arm64\"]\n\
           \n[signers.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\
           \n[pools.studio]\nhosts = {}\nsigner = \"studio\"\n\
           \n[pools.forge]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\nsigner = \"forge\"\n\
           runners = { macos-arm64 = \"macos-15\" }\n\
           \n[systems]\nmacos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n\
           \n[runs_on]\n"
        + runs_on
}

/// A branch under [`studio_policy`].
fn with_studio(require: &str, runs_on: &str) -> Harness {
    let h = Harness::new(&studio_policy(require, runs_on));
    h.w().platform("macos", "aarch64");
    h
}

/// `deneb`, outside the pool `studio`, which leads the branch by stepping
/// it first.
fn deneb(h: &Harness) -> Sluice<'_> {
    signer(h, "deneb", "sessions")
}

/// The one machine of the pool `studio`.
fn studio(h: &Harness) -> Sluice<'_> {
    signer(h, "studio", "studio")
}

/// Both hosts alive, `deneb` leading, and one submission, of `a/`.
fn led_by_deneb(h: &Harness) -> u64 {
    deneb(h).step(BRANCH).unwrap();
    studio(h).step(BRANCH).unwrap();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a")
}

const KEPT: &str = "\"a:test\" = [\"studio\"]\n";

/// check-places' "Two hosts of one system, one in the pool" and "A check
/// with no entry" (`a-policy-lists-where-a-check-may-run@840893b4924b`):
/// `deneb`, idle and leading, claims no run of a check kept to `studio`,
/// `studio` claims it, and the submission lands on its pass; either host
/// claims a check with no entry.
#[test]
fn a_check_kept_to_a_pool_of_hosts_runs_on_its_machine_alone() {
    let h = with_studio("a:test", KEPT);
    let one = led_by_deneb(&h);
    for _ in 0..3 {
        deneb(&h).step(BRANCH).unwrap();
    }
    assert_eq!(h.doc().lead.as_deref(), Some("deneb"));
    assert_eq!(runs(&h), [(None, sluice_core::records::RunState::Open)]);
    assert!(claims(&h).is_empty(), "{:?}", claims(&h));
    for _ in 0..4 {
        studio(&h).step(BRANCH).unwrap();
        deneb(&h).step(BRANCH).unwrap();
    }
    assert_eq!(claims(&h), ["studio"]);
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.events());
    assert!(h.w().launches().is_empty(), "{:?}", h.w().launches());

    // A check with no entry: the lead claims it, and where the lead has no
    // room, studio does.
    for (full, by) in [(false, "deneb"), (true, "studio")] {
        let h = with_studio("a:test", "");
        if full {
            h.w().be_host("deneb");
            h.w().no_room();
        }
        let one = led_by_deneb(&h);
        for _ in 0..4 {
            deneb(&h).step(BRANCH).unwrap();
            studio(&h).step(BRANCH).unwrap();
        }
        assert_eq!(claims(&h), [by]);
        assert_eq!(h.sub(one).state, State::Landed, "{by}: {:?}", h.events());
    }
}

/// run-claims' "A pool of hosts, then a pool that starts a job"
/// (`a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`): a run
/// that may go to `studio` and to `forge`, whose usual start is 90 seconds.
/// With `studio`'s machine full, the lead counts neither its own room nor
/// that of another idle host outside the pool, and starts the run on `forge`
/// once 90 seconds have passed; with room on `studio`, it starts none.
#[test]
fn a_run_waits_for_a_pool_of_hosts_then_goes_to_the_pool_that_starts_jobs() {
    for room in [false, true] {
        let h = with_studio("#gate", "\"#gate\" = [\"studio\", \"forge\"]\n");
        h.w().hold_runs(true);
        // With no machine of studio live, the first goes to forge at once,
        // whatever room deneb has, and starts in 90 seconds.
        h.work("unit/first", "agent-f", &[("b/lib", Some("b2"))]);
        h.submit("unit/first");
        deneb(&h).step(BRANCH).unwrap();
        assert_eq!(h.w().launches().len(), 1, "at once, past deneb's room");
        jobs_start_in_90(&h);
        deneb(&h).step(BRANCH).unwrap();
        assert_eq!(h.doc().usual_start("forge"), Some(90));

        let alive = || {
            holding(&h, "studio", if room { 0 } else { 12 });
            holding(&h, "other", 0);
        };
        signer(&h, "other", "sessions").step(BRANCH).unwrap();
        studio(&h).step(BRANCH).unwrap();
        alive();
        h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
        h.submit("unit/a");
        deneb(&h).step(BRANCH).unwrap();
        assert_eq!(h.w().launches().len(), 1, "the run waits for studio");
        h.w().advance(chrono::Duration::seconds(60));
        alive();
        deneb(&h).step(BRANCH).unwrap();
        assert_eq!(h.w().launches().len(), 1, "60 seconds in, it waits");
        h.w().advance(chrono::Duration::seconds(31));
        alive();
        deneb(&h).step(BRANCH).unwrap();
        let pools: Vec<String> = h.w().launches().iter().map(|l| l.pool.clone()).collect();
        let to_forge = if room { 1 } else { 2 };
        assert_eq!(pools, vec!["forge"; to_forge], "studio has room: {room}");
        let on_hosts: Vec<String> = claims(&h)
            .into_iter()
            .filter(|by| !by.starts_with("pool/"))
            .collect();
        assert!(on_hosts.is_empty(), "{on_hosts:?}");
    }
}

/// run-claims' "The pool's machine is full": a run kept to `studio`, whose
/// one machine is full, stays open while `deneb`, which leads, is idle, past
/// the branch's `timeout` too, and `studio` claims it once it has room.
#[test]
fn a_run_kept_to_a_full_pool_of_hosts_waits_for_its_machine() {
    let h = with_studio("a:test", KEPT);
    h.w().be_host("studio");
    h.w().no_room();
    let one = led_by_deneb(&h);
    for _ in 0..25 {
        deneb(&h).step(BRANCH).unwrap();
        studio(&h).step(BRANCH).unwrap();
        // Alive, with a sign of life that moves.
        let at = h.w().version(BRANCH);
        shows(&h, "studio", |beat| beat["seen"] = format!("{at:?}").into());
        h.w().advance(chrono::Duration::minutes(1));
    }
    assert_eq!(runs(&h), [(None, sluice_core::records::RunState::Open)]);
    assert!(claims(&h).is_empty(), "{:?}", claims(&h));
    assert!(h.w().launches().is_empty(), "{:?}", h.w().launches());
    h.w().be_host("studio");
    h.w().has_room();
    for _ in 0..4 {
        studio(&h).step(BRANCH).unwrap();
        deneb(&h).step(BRANCH).unwrap();
    }
    assert_eq!(claims(&h), ["studio"]);
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.events());
}

/// run-claims' "The pool's machine is off": with no machine of `studio` live
/// and `deneb` live, a run kept to `studio` ends at the branch's `timeout`
/// with no outcome, the combination not passed and nobody blamed.
#[test]
fn a_run_kept_to_a_pool_with_no_live_machine_is_not_passed_at_the_time_limit() {
    let h = with_studio("a:test", KEPT);
    let one = led_by_deneb(&h);
    deneb(&h).step(BRANCH).unwrap();
    h.w().advance(chrono::Duration::minutes(19));
    deneb(&h).step(BRANCH).unwrap();
    assert_eq!(runs(&h), [(None, sluice_core::records::RunState::Open)]);
    h.w().advance(chrono::Duration::minutes(2));
    deneb(&h).step(BRANCH).unwrap();
    let sub = h.sub(one);
    assert_ne!(sub.state, State::Failed);
    assert!(sub.failed.is_empty(), "{:?}", sub.failed);
    let events = h.events();
    assert!(!events.iter().any(|e| matches!(e, Event::Blamed { .. })));
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::Ended { why: Some(w), .. } if w == "no host that may take it was live"
        )),
        "{events:?}"
    );
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Result { result, .. } if result == "not passed")));
    assert!(claims(&h).is_empty(), "{:?}", claims(&h));
    assert!(h.w().requests().is_empty());
    assert!(h.w().launches().is_empty(), "{:?}", h.w().launches());
}

/// run-claims' "A pool of hosts listed first": the policy lists `studio`
/// before `forge`. A submission wakes `forge`, no job is started for
/// `studio`, whose machine claims the run, and with no host of the branch
/// free the run's job is `forge`'s.
#[test]
fn a_pool_of_hosts_listed_first_is_sent_no_job() {
    let h = with_studio("a:test", "");
    h.w().be_host("deneb");
    h.w().no_room();
    let one = led_by_deneb(&h);
    assert_eq!(h.w().wakes(), [BRANCH]);
    assert_eq!(h.w().woken_kinds(), ["github"], "forge's, never studio's");
    for _ in 0..4 {
        deneb(&h).step(BRANCH).unwrap();
        studio(&h).step(BRANCH).unwrap();
    }
    assert_eq!(claims(&h), ["studio"]);
    assert!(h.w().launches().is_empty(), "{:?}", h.w().launches());
    assert_eq!(h.sub(one).state, State::Landed, "{:?}", h.events());

    let h = with_studio("a:test", "");
    h.w().hold_runs(true);
    h.w().be_host("deneb");
    h.w().no_room();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    deneb(&h).step(BRANCH).unwrap();
    let pools: Vec<String> = h.w().launches().iter().map(|l| l.pool.clone()).collect();
    assert_eq!(pools, ["forge"]);
}

/// A key of `a:test` that `sessions` passed on `bolt/y`, whose policy keeps
/// nothing, then replayed on `studio` for `bolt/x`, whose policy requires
/// `check` and keeps it to `studio`: each replay of `tasks`, those of the
/// check, is unproven, saying why, and runs again on `studio` with no replay, `deneb` claims nothing of
/// it, idle and leading, and the submission lands.
fn runs_again_in_the_pool(check: &str, tasks: &[&str]) {
    let h = with_studio(check, &format!("\"{check}\" = [\"studio\"]\n"));
    let other = "bolt/y";
    h.w().init(
        other,
        &[
            (".config/sluice.toml", &studio_policy(check, "")),
            ("a/lib", "a1"),
            ("b/lib", "b1"),
            ("c/lib", "c1"),
        ],
    );
    let head = h.w().work(&h.w().tip(other), &[("a/lib", Some("a2"))]);
    h.w().session("unit/y", "agent-y", &head);
    let y = deneb(&h)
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
    for _ in 0..6 {
        deneb(&h).step(other).unwrap();
    }
    assert_eq!(deneb(&h).state(y).unwrap().unwrap().state, State::Landed);
    let ran = h.w().observed().len();

    let one = led_by_deneb(&h);
    for _ in 0..8 {
        deneb(&h).step(BRANCH).unwrap();
        studio(&h).step(BRANCH).unwrap();
    }
    let events = h.events();
    assert_eq!(h.sub(one).state, State::Landed, "{check}: {events:?}");
    let whys: Vec<(&str, &str)> = events
        .iter()
        .filter_map(|e| match e {
            Event::Unproven { keys, .. } => Some(keys),
            _ => None,
        })
        .flatten()
        .map(|u| (u.task.as_str(), u.why.as_str()))
        .collect();
    let outside = "no result of its key is signed by a signer its [runs_on] admits";
    let each: Vec<(&str, &str)> = tasks.iter().map(|t| (*t, outside)).collect();
    assert_eq!(whys, each, "{check}");
    assert_eq!(claims(&h), ["studio", "studio"], "{check}");
    assert!(h.w().requests().last().is_some_and(|r| !r.replay));
    assert_eq!(
        h.w().observed().len(),
        ran + tasks.len(),
        "{check}: each ran again"
    );
    assert!(!events.iter().any(|e| matches!(e, Event::Unsigned { .. })));
}

/// check-places' "Another host's pass of the same key"
/// (`a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`).
#[test]
fn a_pass_from_outside_the_pool_proves_no_replay() {
    runs_again_in_the_pool("a:test", &["a:test"]);
}

/// check-places' "A tag's task run again": the follow-up of a run of the tag
/// `#gate`, kept to `studio`, holds its tasks by name, which no `[runs_on]`
/// key names, and is `studio`'s to claim as the run it follows was.
#[test]
fn a_follow_up_is_held_to_the_places_of_the_run_it_follows() {
    runs_again_in_the_pool("#gate", &["a:test", "b:test", "c:test"]);
}

/// satisfies: `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`,
/// `sluice-host-alone-fetches-and-only-when-an-act-asks`: one host leads the
/// branch with room, no other host shows a sign of life and the policy names
/// no pool; it tests and lands its own submission, and pushes the branch
/// alone: no head and no combination reaches the remote, and none is
/// removed from it.
#[test]
fn one_host_alone_pushes_no_head_and_no_combination() {
    let h = peers();
    h.w().hosts_apart(true);
    h.w().be_host("a");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = submit_on(&h, "a", "unit/a");
    for _ in 0..8 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Landed);
    assert_eq!(h.w().moves().len(), 1);
    assert_eq!(
        (h.w().head_pushes(), h.w().combination_pushes()),
        (0, 0),
        "nothing but the branch pushed"
    );
    assert_eq!(
        (h.w().head_removals(), h.w().combination_removals()),
        (0, 0),
        "nothing removed"
    );
}

/// Host `a` leads the branch with no room of its own, and `#1`, submitted on
/// `a`, queued: `#1`'s number.
fn led_by_a_with_no_room(h: &Harness) -> u64 {
    h.w().hosts_apart(true);
    h.w().hold_runs(true);
    assert!(on(h, "a").keeps(BRANCH).unwrap());
    h.w().no_room();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    submit_on(h, "a", "unit/a")
}

/// The revision of the branch's first combination.
fn first_combination(h: &Harness) -> sluice_seams::Rev {
    h.doc().candidates[0].revision.clone()
}

/// satisfies: `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`:
/// the lead has no room, and host `b`, which the branch accepts, shows a
/// sign of life with room; the lead pushes the combination before its run
/// is open to claims, and `b` claims the run and makes its checkout at the
/// combination.
#[test]
fn a_combination_is_pushed_before_its_run_opens_to_another_live_host() {
    use sluice_core::records::RunState;
    let h = peers();
    led_by_a_with_no_room(&h);
    assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
    on(&h, "a").step(BRANCH).unwrap();
    let combination = first_combination(&h);
    assert_eq!(runs(&h), [(None, RunState::Open)]);
    assert_eq!(h.w().combination_pushes(), 1);
    assert_eq!(
        h.w()
            .remote_combinations()
            .into_values()
            .collect::<Vec<_>>(),
        std::slice::from_ref(&combination)
    );
    on(&h, "b").step(BRANCH).unwrap();
    assert_eq!(claims(&h), ["b"]);
    let asked = h.w().requests();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].revision, combination, "its checkout is at it");
}

/// The remote refuses the push of a combination that another host would test,
/// since a submission of it changes a workflow: that one is sent back, and the
/// lead's round goes on to the next.
#[test]
fn a_combination_refused_for_a_workflow_sends_its_work_back() {
    let h = peers();
    h.w().hosts_apart(true);
    h.w().hold_runs(true);
    assert!(on(&h, "a").keeps(BRANCH).unwrap());
    h.w().no_room();
    h.w().bars_workflows(None);
    h.work("unit/a", "agent-a", &[(CI, Some("on: push"))]);
    let one = submit_on(&h, "a", "unit/a");
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let two = submit_on(&h, "a", "unit/b");
    assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
    for _ in 0..3 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    let sub = h.sub(one);
    assert_eq!(sub.state, State::Failed, "{sub:?}");
    assert_eq!(sub.failed[0].settings[0].why, BARRED);
    assert_eq!(
        first_combination(&h),
        h.sub(two).tested.unwrap().combination
    );
    assert_eq!(h.w().combination_pushes(), 1, "the other's alone");
}

/// The remote refuses the push of a submitted head for a workflow, on a branch
/// that another host leads: the submit is refused for it, and nothing is
/// written.
#[test]
fn a_head_refused_for_a_workflow_refuses_its_submit() {
    let h = peers();
    assert!(on(&h, "a").keeps(BRANCH).unwrap());
    h.w().bars_workflows(None);
    h.work("unit/b", "agent-b", &[(CI, Some("on: push"))]);
    h.w().from_host("unit/b", "b");
    let request = SubmitRequest {
        head: SubmitHead::Worktree(h.place("unit/b")),
        branch: BRANCH.into(),
        after: Vec::new(),
        priority: 0,
        subject: None,
        trace: None,
        drive: None,
    };
    let refused = on(&h, "b").submit(&request).unwrap().unwrap_err();
    let expected = sluice_core::SubmitRefusal::Workflows(vec![CI.into()]);
    assert_eq!(refused, expected);
}

/// satisfies: `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`:
/// the lead opened a run it had no room for while no other host showed a
/// sign of life, and kept the combination; `b`, which may claim it, shows
/// one, and the lead's next round pushes the combination while the run is
/// still open, so `b` claims it.
#[test]
fn a_combination_is_pushed_once_another_host_shows_a_sign_of_life() {
    use sluice_core::records::RunState;
    let h = peers();
    led_by_a_with_no_room(&h);
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(runs(&h), [(None, RunState::Open)]);
    assert_eq!(h.w().combination_pushes(), 0, "no other host is live");
    on(&h, "b").step(BRANCH).unwrap();
    assert!(claims(&h).is_empty());
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(runs(&h), [(None, RunState::Open)], "still open");
    assert_eq!(h.w().combination_pushes(), 1);
    on(&h, "b").step(BRANCH).unwrap();
    assert_eq!(claims(&h), ["b"]);
    assert_eq!(h.w().requests()[0].revision, first_combination(&h));
}

/// satisfies: `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`:
/// the lead opened a run whose combination is not on the remote, and `b`,
/// which may claim it and has room, steps the branch: it claims nothing of
/// that run, which stays open, and starts nothing.
#[test]
fn a_host_claims_no_run_of_a_combination_it_cannot_fetch() {
    use sluice_core::records::RunState;
    let h = peers();
    led_by_a_with_no_room(&h);
    on(&h, "a").step(BRANCH).unwrap();
    assert!(h.w().remote_combinations().is_empty());
    on(&h, "b").step(BRANCH).unwrap();
    assert!(!h.w().held_on("b", &first_combination(&h)));
    assert!(claims(&h).is_empty());
    assert_eq!(runs(&h), [(None, RunState::Open)]);
    assert!(h.w().requests().is_empty(), "nothing started");
}

/// The bolt policy with its records on `origin`, its runs taken by the
/// signer `box` or launched on the forge's pool.
fn peers_with_a_pool() -> Harness {
    let p = policy(false, "fail", 4).replace(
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

/// satisfies: `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`,
/// `a-pool-gets-a-run-only-when-no-live-host-has-room`: no live host has
/// room for the run, and the lead claims it for the forge's pool; the
/// combination is on the remote before the pool's job is dispatched, so the
/// job fetches it by its own ref.
#[test]
fn a_pools_combination_is_on_the_remote_before_its_dispatch() {
    let h = peers_with_a_pool();
    h.w().hosts_apart(true);
    h.w().hold_runs(true);
    h.w().be_host("lead");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    keeper(&h).step(BRANCH).unwrap();
    let claim = claims(&h).pop().expect("the pool's claim");
    assert!(claim.starts_with("pool/forge/"), "{claim}");
    assert_eq!(h.w().launches().len(), 1, "dispatched");
    let c = h.doc().candidates[0].clone();
    assert_eq!(
        h.w().remote_combinations(),
        std::collections::BTreeMap::from([((BRANCH.to_string(), c.id), c.revision)])
    );
    assert_eq!(h.w().combination_pushes(), 1);
}

/// The store refuses a host's claim of one run: the round ends, the host
/// claims another run, and its status says the refusal until another host
/// takes the run.
#[test]
fn a_refused_claim_ends_the_round_and_is_over_once_another_host_claims() {
    let h = peers();
    opened(&h);
    h.w()
        .refuses_events(Some(|e| matches!(e, sluice_events::Event::RunClaimed(_))));
    let b = as_signer(&h, "b", Some("box"));
    for _ in 0..3 {
        h.w().answers_at_most(Some(20_000));
        let _ = b.step(BRANCH);
        h.w().answers_at_most(None);
    }
    let refused = || {
        let b = as_signer(&h, "b", Some("box"));
        let refused = b.status(BRANCH).unwrap().store_refused;
        refused.into_iter().map(|r| r.event).collect::<Vec<_>>()
    };
    assert_eq!(refused(), ["RunClaimed"]);
    h.w().refuses_events(None);
    as_signer(&h, "c", Some("box")).step(BRANCH).unwrap();
    assert_eq!(claims(&h), ["c"]);
    assert!(refused().is_empty(), "{:?}", refused());
}

/// A landing that the forge refused is pushed again only while this host knows
/// what the others asked for: with the cloud away from it, a withdrawal can
/// have its place without reaching it.
#[test]
fn a_refused_landing_is_not_pushed_again_while_the_cloud_is_away() {
    let h = peers();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    let tip = h.tip();
    h.w().forge_refuses(BRANCH, Some("the branch is frozen"));
    for _ in 0..4 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(one).state, State::Refused);
    h.w().cloud_away("a", true);
    h.w().forge_refuses(BRANCH, None);
    for _ in 0..3 {
        h.w().advance(chrono::Duration::minutes(2));
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.tip(), tip);
    h.w().cloud_away("a", false);
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.sub(one).state, State::Landed);
}

/// A computer whose lead another one took, since the remote could not be
/// reached from it, still tells how its run ended, on a branch that names no
/// signers too.
#[test]
fn a_host_that_lost_the_lead_ends_its_run_on_a_branch_with_no_signers() {
    ends_what_it_claimed(true);
}

/// So does one that stopped before the checks of its run began.
#[test]
fn a_host_that_lost_the_lead_ends_a_run_that_it_never_started() {
    ends_what_it_claimed(false);
}

/// A branch on a remote whose policy names no signers, each run held.
fn unsigned() -> Harness {
    unsigned_and("")
}

/// [`unsigned`], its policy ending in `more`.
fn unsigned_and(more: &str) -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"open\", \"sandbox\", \"container\"]\nremote = \"origin\"\n",
    ) + more;
    let h = Harness::new(&p);
    h.w().on_remote(BRANCH);
    h.w().hold_runs(true);
    h
}

/// A lead whose own take of the branch is not whole, since the last push had
/// no answer or its cloud is not there yet, goes on with its runs: no other
/// computer leads.
#[test]
fn a_lead_that_takes_its_branch_again_goes_on_with_its_runs() {
    let h = unsigned();
    for (n, file) in [("a", "a/lib"), ("b", "b/lib")] {
        h.work(
            &format!("unit/{n}"),
            &format!("agent-{n}"),
            &[(file, Some("2"))],
        );
        h.submit(&format!("unit/{n}"));
    }
    on(&h, "a").step(BRANCH).unwrap();
    let behind = || {
        let doc = h.doc();
        let last = doc.candidates.last().expect("a combination").clone();
        last.runs[0].ended.clone()
    };
    let first = h.doc().candidates[0].revision.clone();
    h.w().complete(&first);
    h.w().next_push_unread(sluice_fakes::Unread::Lost);
    for _ in 0..3 {
        let _ = on(&h, "a").step(BRANCH);
        assert!(behind().is_none(), "{:?}", behind());
    }

    h.w().restarts("a");
    h.w().cloud_away("a", true);
    for _ in 0..3 {
        let _ = on(&h, "a").step(BRANCH);
        assert!(behind().is_none(), "{:?}", behind());
    }
}

/// A branch with nothing open that owes an outcome tells it in its rounds, in
/// a new process too, and asks its remote nothing and takes no lead for it,
/// nor for the list of quarantined tests, which a round of its work decides.
#[test]
fn a_round_that_only_tells_an_outcome_asks_the_remote_nothing() {
    let h = unsigned_and("\n[quarantine]\n");
    h.w().set_head(BRANCH);
    h.w().hold_runs(false);
    h.w().carrier_fails(Some("the forge is away"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("2"))]);
    let landed = submit_on(&h, "a", "unit/a");
    for _ in 0..6 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(landed).state, State::Landed);

    h.w().restarts("a");
    h.f.quarantine.set(vec![sluice_seams::QuarantineRow {
        task: "a:test".into(),
        test: "t::flaky".into(),
        state: sluice_seams::QuarantineState::Flaky,
        branch: Some(BRANCH.into()),
        combination: Some("c0".into()),
        found_at: "2026-10-11T09:00:00Z".into(),
        quarantined_at: None,
        approvers: Vec::new(),
        passes: 0,
        released_at: None,
        moved: false,
        cause: None,
    }]);
    let (asked, take) = (h.w().fetches(), h.doc().take);
    for away in [true, true, false, false] {
        h.w().carrier_fails(away.then_some("the forge is away"));
        h.w().advance(chrono::TimeDelta::seconds(61));
        let a = on(&h, "a");
        assert_eq!(a.in_play(BRANCH).unwrap(), h.w().delivered().is_empty());
        if a.in_play(BRANCH).unwrap() {
            a.round(BRANCH).unwrap();
        }
    }
    assert_eq!(h.w().delivered().len(), 1);
    assert_eq!((h.w().fetches(), h.doc().take), (asked, take));
    assert!(h.f.quarantine.added().is_empty());
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.f.quarantine.added().len(), 1);
}

/// A lead that died before it told what it owes a drive has it told by the next
/// one, also where the branch is gone from the remote since.
#[test]
fn what_a_dead_lead_owes_a_drive_is_told_though_its_branch_is_gone() {
    let h = unsigned();
    h.w().hold_runs(false);
    h.w().fail_store_adds("d1", Some("the store is locked"));
    h.work("unit/a", "agent-a", &[("a/lib", Some("2"))]);
    let landed = submit_for(&h, on(&h, "a"), "unit/a", Some("d1"));
    for _ in 0..6 {
        on(&h, "a").step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(landed).state, State::Landed);
    assert!(h.w().delivered().is_empty());

    h.w().fail_store_adds("d1", None);
    h.w().delete_branch(BRANCH);
    for _ in 0..3 {
        on(&h, "b").step(BRANCH).unwrap();
        h.w().advance(chrono::TimeDelta::minutes(6));
    }
    assert_eq!(h.doc().lead.as_deref(), Some("b"));
    assert_eq!(h.w().delivered().len(), 1);
    assert!(!on(&h, "b").in_play(BRANCH).unwrap());
}

fn ends_what_it_claimed(started: bool) {
    let h = unsigned();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    if !started {
        h.w().crash(Crash::AfterCheckout);
    }
    assert_eq!(on(&h, "a").step(BRANCH).is_ok(), started);
    let run = || h.doc().candidates[0].runs[0].clone();
    assert_eq!(run().holder(), Some("a"));
    on(&h, "a")
        .seams()
        .state
        .remote_said(BRANCH, sluice_seams::RemoteSaid::Unreached)
        .unwrap();
    for _ in 0..8 {
        h.w().advance(chrono::Duration::minutes(1));
        h.w().shows(sluice_seams::Alive {
            host: "a".into(),
            ..sluice_seams::Alive::default()
        });
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.doc().lead.as_deref(), Some("b"));
    assert!(run().ended.is_none());
    // Its checks passed, and it writes no pass: nothing says who wrote it.
    h.w().complete_all();
    on(&h, "a").step(BRANCH).unwrap();
    let events = h.w().events();
    let lost = |e: &&sluice_events::Event| matches!(e, sluice_events::Event::RunLost(_));
    assert_eq!(events.iter().filter(lost).count(), 1, "{:?}", run());
    let finished = |e: &sluice_events::Event| matches!(e, sluice_events::Event::RunFinished(_));
    assert!(!events.iter().any(finished));
}
