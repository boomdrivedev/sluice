//! The ref on the remote that names a branch's lead, and the pushes that
//! move a branch with it (`a-ref-on-the-remote-names-a-branchs-lead`). The
//! hosts are apart in each test: each holds what it made or fetched, and
//! the branch and its lead ref are on the remote alone.

use std::time::Duration;

use sluice_conformance::{policy, Crash, Harness, Rig, BRANCH};
use sluice_core::branches::RemoveRefusal;
use sluice_core::line::Line;
use sluice_core::records::{Event, LandingIntent, State};
use sluice_core::{
    Clock, Collect, LeadMoved, Peer, Sluice, Step, SubmitHead, SubmitRefusal, SubmitRequest,
};
use sluice_fakes::{PushRecord, Unread};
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
    led_by_a_for(h, None)
}

/// [`led_by_a`], where `b`'s submission names `drive`.
fn led_by_a_for(h: &Harness, drive: Option<&str>) -> u64 {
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
        drive: drive.map(str::to_string),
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
        // It starts again, and leads in a term of its own.
        lands(&h, "b", one);
        assert_eq!(h.w().lead_ref(BRANCH), Some(lead("b", 3)));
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
/// the remote never judged is sent again with the same lease, in a new term
/// of the lead in which the branch was read where it was. One that the remote judged is not.
#[test]
fn a_push_is_sent_again_only_where_the_remote_never_judged_it() {
    let h = apart();
    let one = led_by_a(&h);
    on(&h, "a").step(BRANCH).unwrap();
    h.w().next_push_unread(Unread::Lost);
    assert!(on(&h, "a").step(BRANCH).is_err());
    assert_eq!(h.sub(one).state, State::Landing);
    let left = h.doc().landing.expect("a landing decided");
    assert_eq!(h.tip(), left.from);
    h.w().advance(chrono::Duration::seconds(5));
    lands(&h, "a", one);
    let pushes = h.w().pushes();
    assert_eq!(pushes.len(), 2);
    let of = |p: &PushRecord| (p.from.clone(), p.to.clone());
    assert_eq!(of(&pushes[0]), of(&pushes[1]), "the same push");
    assert!(pushes[0].by.take < pushes[1].by.take, "in a later term");
    assert_eq!(h.tip(), left.to);

    // So is one that a host makes for a push that stopped before it.
    let h = apart();
    let (one, left) = asleep_before_its_push(&h);
    h.w().next_push_unread(Unread::Lost);
    assert!(on(&h, "a").step(BRANCH).is_err());
    h.w().advance(chrono::Duration::seconds(5));
    lands(&h, "a", one);
    let pushes = h.w().pushes();
    assert_eq!(pushes.len(), 2);
    let of = |p: &PushRecord| (p.from.clone(), p.to.clone());
    assert_eq!(of(&pushes[0]), of(&pushes[1]), "the same push");
    assert!(pushes[0].by.take < pushes[1].by.take, "in a later term");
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
    let one = led_by_a(&h);
    on(&h, "a").step(BRANCH).unwrap();
    h.w().next_push_unread(Unread::Made);
    assert!(on(&h, "a").step(BRANCH).is_err());
    assert_eq!(h.sub(one).state, State::Landing, "not known to have landed");
    let left = h.doc().landing.expect("a landing decided");
    lands(&h, "a", one);
    assert_eq!(h.sub(one).landed_as, Some(left.to.clone()));
    assert_eq!(h.tip(), left.to);
    assert_eq!(h.w().pushes().len(), 1);
    assert_eq!(h.w().moves().len(), 1);
    assert!(!blames(&h));
    // The host that it was submitted on tells its session, once, though
    // nothing else is open on the branch.
    assert!(h.w().delivered_to("agent-a").is_empty());
    assert!(on(&h, "b").in_play(BRANCH).unwrap());
    for _ in 0..2 {
        on(&h, "b").step(BRANCH).unwrap();
    }
    assert!(!on(&h, "b").in_play(BRANCH).unwrap());
    assert_eq!(h.w().delivered_to("agent-a").len(), 1);
}

/// satisfies: `one-lead-advances-a-branch-at-a-time@49c042012573`: a host
/// whose store does not sync with the lead's submits nothing and lands
/// nothing, and is told who leads. A move of the lead from another holder
/// than the one that stands changes nothing. A move from the one that stands
/// makes this host the lead, names what stays behind in the store that led
/// it where this computer keeps a copy, and this host's submit is taken.
#[test]
fn another_store_is_refused_and_told_who_leads() {
    for open in [Some(vec![4, 5]), None] {
        let h = apart();
        let theirs = Holder {
            client: "another-store".into(),
            host: "box".into(),
            take: 7,
        };
        h.w().set_lead_ref(BRANCH, Some(theirs.clone()));
        if let Some(open) = &open {
            h.w().keeps_store(BRANCH, &theirs.client, open);
        }
        let s = on(&h, "b");
        assert_eq!(s.named_lead(BRANCH).unwrap(), Some(theirs.clone()));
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
        let refused = s.submit(&request).unwrap().unwrap_err();
        assert_eq!(refused, SubmitRefusal::Led(theirs.clone()));
        assert!(!s.keeps(BRANCH).unwrap(), "it lands nothing");

        let shown = lead("box", 6);
        let held = s.move_lead(BRANCH, &shown).unwrap();
        assert_eq!(held, LeadMoved::Held(Some(theirs.clone())));
        assert_eq!(h.w().lead_ref(BRANCH), Some(theirs.clone()));

        let moved = s.move_lead(BRANCH, &theirs).unwrap();
        assert_eq!(
            moved,
            LeadMoved::Here {
                take: 8,
                left: open
            }
        );
        assert_eq!(h.w().lead_ref(BRANCH), Some(lead("b", 8)));
        let one = s.submit(&request).unwrap().unwrap().id;
        lands(&h, "b", one);
    }
}

/// satisfies: `one-lead-advances-a-branch-at-a-time@49c042012573`: a host
/// that signs with a key which the branch does not list never moves its lead.
#[test]
fn a_host_the_branch_does_not_accept_moves_no_lead() {
    let h = apart();
    let theirs = lead("box", 3);
    h.w().set_lead_ref(BRANCH, Some(theirs.clone()));
    h.w().be_host("b");
    h.w().key_unlisted(true);
    let moved = on(&h, "b").move_lead(BRANCH, &theirs).unwrap();
    assert_eq!(moved, LeadMoved::NotAccepted);
    assert_eq!(h.w().lead_ref(BRANCH), Some(theirs));
}

/// satisfies: `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`:
/// the host that decided an outcome stops before it could record its
/// delivery. The next lead records it, under the same key.
#[test]
fn the_next_lead_records_an_owed_delivery() {
    let h = apart();
    h.w().sync_store("team");
    let one = led_by_a_for(&h, Some("team"));
    h.w().fail_store_adds("team", Some("the disk is full"));
    lands(&h, "a", one);
    let owed = |host: &str| {
        let s = on(&h, host);
        let read = s.seams().state.read(BRANCH).unwrap();
        s.undelivered(&Line::load(BRANCH, read).unwrap()).len()
    };
    assert_eq!(owed("a"), 1);
    h.w().fail_store_adds("team", None);
    the_lease_passes(&h, "b");
    on(&h, "b").step(BRANCH).unwrap();
    assert_eq!(owed("b"), 0);
    let key = format!("this-repository:{BRANCH}:{one}:landed");
    let events = h.w().store_events("team");
    let of = |e: &&sluice_seams::NumberedEvent| {
        e.event.name == "Delivery" && e.event.args["key"] == key.as_str()
    };
    assert_eq!(events.iter().filter(of).count(), 1, "{events:?}");
}

/// satisfies: `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`:
/// once the lead of a branch moved to another store, what is owed of it stays
/// in the store that decided it, and its reader still collects it there.
#[test]
fn a_moved_branch_leaves_what_is_owed_in_its_old_store() {
    let h = apart();
    let one = led_by_a(&h);
    lands(&h, "a", one);
    // The host that it was submitted on records it.
    on(&h, "b").step(BRANCH).unwrap();
    let owed = || {
        let s = on(&h, "b");
        let me = s.seams().driver.session(&h.place("unit/a")).unwrap().from;
        let owed = s.owed(&me, Collect::All).unwrap();
        let ids = owed.outcomes.iter().map(|o| o.submission.id);
        ids.collect::<Vec<_>>()
    };
    let before = owed();
    let elsewhere = Holder {
        client: "another-store".into(),
        host: "studio".into(),
        take: 9,
    };
    h.w().set_lead_ref(BRANCH, Some(elsewhere));
    assert!(!on(&h, "b").keeps(BRANCH).unwrap());
    assert_eq!(before, [one]);
    assert_eq!(owed(), before);
}

/// The fakes' clock as a computer reads it whose own clock is `off` the time.
struct Off<'a> {
    time: &'a dyn Clock,
    off: chrono::Duration,
}

impl Clock for Off<'_> {
    fn now(&self) -> chrono::DateTime<chrono::Utc> {
        self.time.now() + self.off
    }
}

/// satisfies: `a-taker-measures-the-lease-by-its-own-observation`,
/// `one-lead-advances-a-branch-at-a-time`: the clock of the lead `a` is an
/// hour ahead, or an hour behind. `b` takes the branch one lease after it
/// first read `a`'s newest event, by its own clock, and not before.
#[test]
fn the_lease_is_measured_on_the_takers_clock() {
    for hours in [1, -1] {
        let h = apart();
        let clock = Off {
            time: &h.f.clock,
            off: chrono::Duration::hours(hours),
        };
        let a = || {
            h.w().be_host("a");
            let seams = h.sluice().seams();
            Sluice::new(seams, &clock).as_peer(Peer {
                name: "a".into(),
                repository: "this-repository".into(),
                lease: Duration::from_secs(300),
                alive: Duration::from_secs(120),
                signer: Some("box".into()),
                ..Peer::default()
            })
        };
        assert!(a().keeps(BRANCH).unwrap());
        let one = led_by_a(&h);
        assert_eq!(a().step(BRANCH).unwrap(), Step::Stepped);

        // b first reads it long after a wrote it.
        h.w().advance(chrono::Duration::minutes(30));
        assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led);
        h.w().advance(chrono::Duration::minutes(4));
        assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Led, "{hours} h");
        assert_eq!(h.doc().lead.as_deref(), Some("a"));
        h.w().advance(chrono::Duration::minutes(2));
        assert_eq!(on(&h, "b").step(BRANCH).unwrap(), Step::Stepped);
        assert_eq!(h.doc().lead.as_deref(), Some("b"), "{hours} h");
        assert_eq!(h.w().lead_ref(BRANCH), Some(lead("b", 2)));
        lands(&h, "b", one);
        assert_eq!(h.w().moves().len(), 1);
    }
}

/// After the second push in a row with no known end, the next one waits: each
/// such end takes a new term, and the wait is not begun anew by the read of
/// the branch in it. One known end begins it anew.
#[test]
fn a_push_waits_longer_after_each_that_had_no_answer() {
    let h = apart();
    let one = led_by_a(&h);
    on(&h, "a").step(BRANCH).unwrap();
    for _ in 0..5 {
        h.w().next_push_unread(Unread::Lost);
        assert!(on(&h, "a").step(BRANCH).is_err());
        h.w().advance(chrono::Duration::minutes(11));
    }
    h.w().next_push_unread(Unread::Lost);
    assert!(on(&h, "a").step(BRANCH).is_err());
    let pushes = h.w().pushes().len();
    on(&h, "a").step(BRANCH).unwrap();
    assert_eq!(h.w().pushes().len(), pushes, "the next waits");
    assert_eq!(h.sub(one).state, State::Landing);
    h.w().advance(chrono::Duration::minutes(11));
    lands(&h, "a", one);
    let s = on(&h, "a");
    assert!(s.seams().state.own(BRANCH).unwrap().unanswered.is_none());
}

/// A lead whose read of the branch fails right after its lead ref stands
/// decides nothing on what it read before, until a read succeeds.
#[test]
fn a_lead_decides_nothing_before_it_read_the_branch_in_its_term() {
    let h = apart();
    let s = on(&h, "a");
    h.w().before_commit(|world| {
        world.refuse_reads(BRANCH, Some("fatal: Authentication failed"));
    });
    let step = s.step(BRANCH);
    assert_eq!(h.w().lead_ref(BRANCH), Some(lead("a", 1)), "{step:?}");
    assert!(!s.seams().state.own(BRANCH).unwrap().moved);
    h.w().refuse_reads(BRANCH, None);
    s.step(BRANCH).unwrap();
    assert!(s.seams().state.own(BRANCH).unwrap().moved);
}
