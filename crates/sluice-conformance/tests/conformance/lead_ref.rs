//! The ref on the remote that names a branch's lead, and the pushes that
//! move a branch with it (`a-ref-on-the-remote-names-a-branchs-lead`). The
//! hosts are apart in each test: each holds what it made or fetched, and
//! the branch and its lead ref are on the remote alone.

use std::time::Duration;

use sluice_conformance::{policy, Crash, Harness, Rig, BRANCH};
use sluice_core::branches::RemoveRefusal;
use sluice_core::records::{Event, LandingIntent, State};
use sluice_core::{Peer, Sluice, Step, SubmitHead, SubmitRequest};
use sluice_fakes::Unread;
use sluice_seams::{Holder, Landed, Rev};

/// The bolt, on `origin` with its records, trusting the signer `box` that
/// each host signs as.
fn apart() -> Harness {
    let p = policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n";
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h.w().on_remote(BRANCH);
    h.w().hosts_apart(true);
    h
}

/// The host `name`, with a lease of five minutes.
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

/// `host` as the lead of its `take`th take: a host's copy of the store goes
/// by the host's name here.
fn lead(host: &str, take: u64) -> Holder {
    Holder {
        client: host.into(),
        host: host.into(),
        take,
    }
}

/// `a` leads the branch, and `b` submitted work of its own to it, so its
/// head is on the remote.
fn led_by_a(h: &Harness) -> u64 {
    assert!(on(h, "a").keeps(BRANCH).unwrap());
    assert_eq!(h.w().lead_ref(BRANCH), Some(lead("a", 1)));
    h.w().be_host("b");
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.w().from_host("unit/a", "b");
    let request = SubmitRequest {
        head: SubmitHead::Worktree(h.place("unit/a")),
        branch: BRANCH.into(),
        after: Vec::new(),
        priority: 0,
        subject: None,
        trace: None,
        drive: None,
    };
    let submitted = on(h, "b").submit(&request).expect("submit runs");
    submitted.expect("accepted").id
}

/// `a` tested `b`'s work, decided its landing, and stopped before it pushed
/// it: the submission, and the landing.
fn asleep_before_its_push(h: &Harness) -> (u64, LandingIntent) {
    let one = led_by_a(h);
    on(h, "a").step(BRANCH).unwrap();
    h.w().crash(Crash::BeforeMove);
    assert!(on(h, "a").step(BRANCH).is_err());
    assert_eq!(h.sub(one).state, State::Landing);
    assert!(h.w().pushes().is_empty());
    (one, h.doc().landing.expect("a landing decided"))
}

/// The push of `landing` that `host` sends as `by`, whatever the store says
/// by now.
fn push(h: &Harness, by: &Holder, landing: &LandingIntent) -> Landed {
    let s = on(h, &by.host);
    let branch = &s.seams().branch;
    branch
        .move_to(BRANCH, by, &landing.from, &landing.to)
        .unwrap()
}

/// The lease passes by `host`'s own observation.
fn the_lease_passes(h: &Harness, host: &str) {
    assert_eq!(on(h, host).step(BRANCH).unwrap(), Step::Led);
    h.w().advance(chrono::Duration::minutes(6));
}

/// `host` steps until the submission `id` landed.
fn lands(h: &Harness, host: &str, id: u64) {
    for _ in 0..6 {
        on(h, host).step(BRANCH).unwrap();
    }
    assert_eq!(h.sub(id).state, State::Landed);
}

/// Whether the branch's log blames a submission or says that a landing was
/// refused.
fn blames(h: &Harness) -> bool {
    let events = h.events();
    let blamed = |e: &Event| matches!(e, Event::Blamed { .. } | Event::Refused { .. });
    events.iter().any(blamed)
}

/// satisfies: `a-ref-on-the-remote-names-a-branchs-lead`,
/// `one-lead-advances-a-branch-at-a-time`: a change of lead goes event, ref,
/// read, act. `b` stops between its event and the ref: the event stands and
/// the former lead's push still goes, which `b` finds as it reads the branch
/// after the ref, and lands nothing twice. Stopped after the ref, the former
/// lead's push goes no more, and `b` lands the work itself.
#[test]
fn a_change_of_lead_goes_event_ref_read_act() {
    for (crash, named) in [
        (Crash::BeforeLeadRef, lead("a", 1)),
        (Crash::AfterLeadRef, lead("b", 2)),
    ] {
        let h = apart();
        let (one, left) = asleep_before_its_push(&h);
        the_lease_passes(&h, "b");
        h.w().crash(crash);
        assert!(on(&h, "b").step(BRANCH).is_err(), "{crash:?}");
        assert_eq!(h.doc().lead.as_deref(), Some("b"), "the event stands");
        assert_eq!(h.w().lead_ref(BRANCH), Some(named), "{crash:?}");
        assert!(h.w().moves().is_empty(), "b did not act");

        let late = push(&h, &lead("a", 1), &left);
        let goes = crash == Crash::BeforeLeadRef;
        match goes {
            true => assert_eq!(late, Landed::Moved),
            false => assert_eq!(late, Landed::Lost(Some(lead("b", 2)))),
        }
        lands(&h, "b", one);
        assert_eq!(h.w().lead_ref(BRANCH), Some(lead("b", 2)));
        assert_eq!(h.w().moves().len(), 1, "{crash:?}");
        assert_eq!(h.tip() == left.to, goes, "{crash:?}");
        assert!(!blames(&h), "{crash:?}");
    }
}

/// satisfies: `a-ref-on-the-remote-names-a-branchs-lead`,
/// `sluice-removes-a-branch-only-once-its-work-landed-elsewhere`: a removed
/// branch takes its lead ref with it, and a host that does not lead it
/// removes neither and is told who does.
#[test]
fn a_removed_branch_leaves_no_lead_ref() {
    let h = apart();
    let main = h.w().init("main", &[("README", "main")]);
    let one = led_by_a(&h);
    lands(&h, "a", one);
    let tip = h.tip();
    let into = on(&h, "a")
        .seams()
        .branch
        .move_to("main", &lead("a", 1), &main, &tip);
    assert_eq!(into.unwrap(), Landed::Moved);

    assert_eq!(
        on(&h, "b").remove_branch(BRANCH, "main").unwrap(),
        Err(RemoveRefusal::Led(lead("a", 1)))
    );
    assert_eq!(h.tip(), tip);
    assert_eq!(on(&h, "a").remove_branch(BRANCH, "main").unwrap(), Ok(tip));
    let gone = on(&h, "b").seams().branch.fetch(BRANCH).unwrap();
    assert_eq!(gone, None);
    assert_eq!(h.w().lead_ref(BRANCH), None);
}

/// satisfies: `one-lead-advances-a-branch-at-a-time`,
/// `a-ref-on-the-remote-names-a-branchs-lead`: `a` sleeps before its push,
/// `b` takes the lead, and `a` wakes and pushes. The branch is where `a`
/// expected it, and the remote moves neither ref. `b` lands the work, once.
#[test]
fn a_late_push_of_a_former_lead_is_refused_whole() {
    let h = apart();
    let (one, left) = asleep_before_its_push(&h);
    the_lease_passes(&h, "b");
    assert!(on(&h, "b").keeps(BRANCH).unwrap());
    assert_eq!(h.tip(), left.from, "b leads, and did not act yet");

    let late = push(&h, &lead("a", 1), &left);
    assert_eq!(late, Landed::Lost(Some(lead("b", 2))));
    assert_eq!(h.w().pushes().len(), 1, "the late push was sent");
    assert_eq!(h.tip(), left.from);
    assert_eq!(h.w().lead_ref(BRANCH), Some(lead("b", 2)));

    assert_eq!(on(&h, "a").step(BRANCH).unwrap(), Step::Led);
    lands(&h, "b", one);
    assert_eq!(h.w().moves().len(), 1);
    assert!(!blames(&h));
}

/// satisfies: `one-lead-advances-a-branch-at-a-time`,
/// `a-ref-on-the-remote-names-a-branchs-lead`: the ref names a host of
/// another store as `a` pushes its landing. Nothing is recorded as landed or
/// refused, nobody is blamed or told, and `a` leads no more. Once no lead
/// ref stands there, `a` takes the lead again and the work lands.
#[test]
fn a_push_refused_at_the_lead_ref_blames_nobody() {
    let h = apart();
    let (one, left) = asleep_before_its_push(&h);
    let other = lead("laptop", 7);
    h.w().set_lead_ref(BRANCH, Some(other.clone()));

    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.tip(), left.from);
    assert!(!h.sub(one).state.is_out(), "it keeps its place");
    assert!(!blames(&h));
    assert!(
        h.w().refused_moves().is_empty(),
        "the forge refused nothing"
    );
    assert!(h.w().delivered_to("agent-a").is_empty());
    assert_eq!(on(&h, "a").step(BRANCH).unwrap(), Step::Led);
    assert_eq!(h.w().lead_ref(BRANCH), Some(other), "nor written over");

    h.w().set_lead_ref(BRANCH, None);
    on(&h, "a").seams().branch.ask(BRANCH).unwrap();
    lands(&h, "a", one);
    assert_eq!(h.w().moves().len(), 1);
    assert!(!blames(&h));
}

/// satisfies: `a-landing-moves-the-branch-only-from-the-revision-it-expects`,
/// `a-push-is-tried-again-only-with-its-first-lease`: a push names the
/// revision that its landing was decided on. Where a person moved the branch
/// since, it moves nothing, and the landing forms again on what the branch
/// holds.
#[test]
fn a_push_carries_the_lease_it_was_decided_on() {
    let h = apart();
    let (one, left) = asleep_before_its_push(&h);
    let person = h.w().hand_commit(BRANCH, &[("c/lib", Some("c2"))]);

    let stale = push(&h, &lead("a", 1), &left);
    assert_eq!(stale, Landed::Elsewhere(Some(person.clone())));
    assert_eq!(h.tip(), person);
    lands(&h, "a", one);
    let leases: Vec<Rev> = h.w().pushes().into_iter().map(|p| p.from).collect();
    assert_eq!(leases, [left.from, person.clone()]);
    let moves = h.w().moves();
    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0].from, person, "the person's commit stays");
}

/// satisfies: `a-push-is-tried-again-only-with-its-first-lease`: a push that
/// the remote never judged is sent again with the same lease, once the
/// branch was read where it was. One that the remote judged is not.
#[test]
fn a_push_is_sent_again_only_where_the_remote_never_judged_it() {
    let h = apart();
    let (one, left) = asleep_before_its_push(&h);
    h.w().next_push_unread(Unread::Lost);
    assert!(on(&h, "a").step(BRANCH).is_err());
    assert_eq!(h.sub(one).state, State::Landing);
    assert_eq!(h.tip(), left.from);
    lands(&h, "a", one);
    let pushes = h.w().pushes();
    assert_eq!(pushes.len(), 2);
    assert_eq!(pushes[0], pushes[1], "the same push, lease and all");
    assert_eq!(h.tip(), left.to);

    let h = apart();
    let (one, left) = asleep_before_its_push(&h);
    h.w().hand_commit(BRANCH, &[("c/lib", Some("c2"))]);
    let judged = push(&h, &lead("a", 1), &left);
    assert!(matches!(judged, Landed::Elsewhere(_)), "{judged:?}");
    lands(&h, "a", one);
    let again = |p: &&sluice_fakes::PushRecord| p.to.as_ref() == Some(&left.to);
    assert_eq!(h.w().pushes().iter().filter(again).count(), 1);
}

/// satisfies: `a-push-is-tried-again-only-with-its-first-lease`,
/// `a-landing-stands-once-the-branch-holds-its-work`: the connection ends
/// after the remote took a landing. The next step reads the branch, finds
/// the landing there and records it, and pushes nothing more.
#[test]
fn a_push_with_no_read_answer_is_settled_by_reading_the_branch() {
    let h = apart();
    let (one, left) = asleep_before_its_push(&h);
    h.w().next_push_unread(Unread::Made);
    assert!(on(&h, "a").step(BRANCH).is_err());
    assert_eq!(h.sub(one).state, State::Landing, "not known to have landed");
    lands(&h, "a", one);
    assert_eq!(h.sub(one).landed_as, Some(left.to.clone()));
    assert_eq!(h.tip(), left.to);
    assert_eq!(h.w().pushes().len(), 1);
    assert_eq!(h.w().moves().len(), 1);
    assert!(!blames(&h));
    // The host that it was submitted on tells its session, once.
    assert!(h.w().delivered_to("agent-a").is_empty());
    for _ in 0..2 {
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert_eq!(h.w().delivered_to("agent-a").len(), 1);
}
