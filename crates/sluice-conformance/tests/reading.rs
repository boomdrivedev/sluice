//! Reading a branch: a round forms only on a revision holding the
//! branch's last landing, and holds a branch read without it, over the
//! fakes (`a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`).

use sluice_conformance::{Harness, Rig, BRANCH};
use sluice_core::branches::{AcceptRefusal, Acceptance};
use sluice_core::line::Line;
use sluice_core::records::{to_document, BranchHold, Event, State, BRANCH_FILE};
use sluice_core::Step;
use sluice_seams::{Changes, Rev, Written};

/// A bolt that has landed one submission: the harness, the revision it
/// was made at, and the landing.
fn landed_once() -> (Harness, Rev, Rev) {
    let h = Harness::bolt();
    let made = h.tip();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    h.settle();
    assert_eq!(h.sub(one).state, State::Landed);
    let landing = h.tip();
    (h, made, landing)
}

/// The `held` lines of the branch's log, by the revision read and the
/// landing it lacked.
fn held_lines(h: &Harness) -> Vec<(Rev, Rev)> {
    h.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Held { read, lacks } => Some((read, lacks)),
            _ => None,
        })
        .collect()
}

/// What a round did that a hold rules out: merges formed, runs started
/// and moves of the branch.
fn work_done(h: &Harness) -> (usize, usize, usize) {
    (h.w().forms(), h.started().len(), h.moves())
}

/// satisfies: `a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`,
/// `a-branch-moves-only-to-a-passed-candidate-in-chain-order`
#[test]
fn a_revision_behind_the_last_landing_holds_the_branch() {
    let (h, made, landing) = landed_once();
    h.branch_at(BRANCH, &made);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let two = h.submit("unit/b");
    let before = work_done(&h);
    assert_eq!(h.step(), Step::Held);
    assert_eq!(work_done(&h), before, "nothing formed, started or landed");
    assert_eq!(h.sub(two).state, State::Queued);
    assert_eq!(h.tip(), made, "the branch is left where it is read");
    let held = h.doc().held.expect("the records hold the hold");
    assert_eq!((&held.read, &held.lacks), (&made, &landing));
    assert_eq!(held_lines(&h), vec![(made, landing)]);
    // `base` stays the revision last formed on: no `moved` line.
    assert!(!h.events().iter().any(|e| matches!(e, Event::Moved { .. })));
}

/// satisfies: `a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`
#[test]
fn a_revision_beside_the_last_landing_holds_the_branch() {
    let (h, made, landing) = landed_once();
    let beside = h.w().work(&made, &[("c/lib", Some("beside"))]);
    h.branch_at(BRANCH, &beside);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let two = h.submit("unit/b");
    let before = work_done(&h);
    assert_eq!(h.step(), Step::Held);
    assert_eq!(work_done(&h), before);
    assert_eq!(h.sub(two).state, State::Queued);
    assert_eq!(held_lines(&h), vec![(beside, landing)]);
}

/// satisfies: `a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`,
/// `a-branch-moves-only-to-a-passed-candidate-in-chain-order`
#[test]
fn a_commit_on_top_of_the_last_landing_is_formed_on() {
    let (h, _, landing) = landed_once();
    let on_top = h.w().hand_commit(BRANCH, &[("c/lib", Some("by hand"))]);
    h.work_on("unit/a", &on_top, &[("a/more", Some("a3"))]);
    let two = h.submit("unit/a");
    h.settle();
    let s = h.sub(two);
    assert_eq!(s.state, State::Landed);
    assert_eq!(s.tested.unwrap().on, on_top);
    assert_eq!(h.w().parents(&h.tip())[0], on_top);
    assert!(held_lines(&h).is_empty());
    assert_eq!(h.doc().held, None);
    assert_ne!(h.doc().landed, Some(landing));
    assert_eq!(h.doc().landed, Some(h.tip()));
}

/// satisfies: `a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`
#[test]
fn rounds_held_at_one_revision_write_one_line() {
    let (h, made, landing) = landed_once();
    h.branch_at(BRANCH, &made);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    h.submit("unit/b");
    for _ in 0..3 {
        assert_eq!(h.step(), Step::Held);
    }
    assert_eq!(held_lines(&h), vec![(made.clone(), landing.clone())]);
    // Read at another revision lacking it, the hold names that one.
    let beside = h.w().work(&made, &[("c/lib", Some("beside"))]);
    h.branch_at(BRANCH, &beside);
    assert_eq!(h.step(), Step::Held);
    assert_eq!(
        held_lines(&h),
        vec![(made, landing.clone()), (beside.clone(), landing.clone())]
    );
    let round = h.sluice().round(BRANCH).unwrap();
    assert_eq!(round.step, Step::Held);
    let held = round.held.expect("the round says the hold");
    assert_eq!(
        held,
        BranchHold {
            read: beside,
            lacks: landing,
            since: held.since.clone(),
        }
    );
}

/// satisfies: `a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`
#[test]
fn a_run_under_test_finishes_and_lands_once_the_landing_is_back() {
    let (h, made, landing) = landed_once();
    h.w().hold_runs(true);
    h.work_on("unit/a", &landing, &[("a/more", Some("a3"))]);
    let two = h.submit("unit/a");
    h.step();
    assert_eq!(h.sub(two).state, State::Testing);
    let started = h.started().len();
    let combination = h.sub(two).tested.unwrap().combination;

    h.branch_at(BRANCH, &made);
    assert_eq!(h.step(), Step::Held);
    // The run goes on: its result is not read while the branch is held.
    h.w().complete(&combination);
    assert_eq!(h.step(), Step::Held);
    assert_eq!(h.sub(two).state, State::Testing);
    assert_eq!(h.w().live_places().len(), 1, "its place is kept");

    h.branch_at(BRANCH, &landing);
    h.settle();
    let s = h.sub(two);
    assert_eq!(s.state, State::Landed);
    assert_eq!(s.tested.unwrap().on, landing);
    assert_eq!(h.started().len(), started, "no new run");
    assert_eq!(h.doc().held, None);
    assert!(!h.events().iter().any(|e| matches!(e, Event::Moved { .. })));
}

/// The branch's records as an earlier sluice left them: no revision a
/// read must contain, and `base` as given when it is.
fn written_before(h: &Harness, base: Option<&Rev>) {
    let s = h.sluice();
    let lock = s.seams().state.lock(BRANCH).unwrap().expect("the lock");
    let snapshot = s.seams().state.read(BRANCH).unwrap();
    let version = snapshot.version;
    let mut doc = Line::load(BRANCH, snapshot).unwrap().doc;
    doc.landed = None;
    if let Some(b) = base {
        doc.base = Some(b.clone());
    }
    let mut changes = Changes::default();
    changes.put.insert(BRANCH_FILE.into(), to_document(&doc));
    let written = s.seams().state.write(BRANCH, version, changes).unwrap();
    assert!(matches!(written, Written::Written(_)));
    drop(lock);
    assert_eq!(h.doc().landed, None);
}

/// satisfies: `a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`
#[test]
fn an_older_branchs_records_hold_it_by_their_last_landing() {
    let (h, made, landing) = landed_once();
    written_before(&h, None);
    h.branch_at(BRANCH, &made);
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let two = h.submit("unit/b");
    assert_eq!(h.step(), Step::Held);
    assert_eq!(h.sub(two).state, State::Queued);
    assert_eq!(held_lines(&h), vec![(made, landing.clone())]);
    assert_eq!(h.doc().landed, Some(landing), "taken and written");
}

/// satisfies: `a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`,
/// `sluice-makes-a-branch-only-from-a-branch-it-lands-on`,
/// `sluice-removes-a-branch-only-once-its-work-landed-elsewhere`
#[test]
fn an_older_branch_removed_and_made_again_stands_on_its_new_revision() {
    let (h, made, landing) = landed_once();
    // An earlier sluice removed it, made it again where the landing is
    // not, and formed on that revision.
    let again = h.w().work(&made, &[("c/lib", Some("made again"))]);
    h.branch_at(BRANCH, &again);
    written_before(&h, Some(&again));
    h.work_on("unit/a", &again, &[("a/more", Some("a3"))]);
    let two = h.submit("unit/a");
    assert_eq!(h.step(), Step::Stepped);
    assert_eq!(h.doc().landed, Some(again.clone()), "taken from base");
    assert_ne!(h.doc().landed, Some(landing));
    h.settle();
    let s = h.sub(two);
    assert_eq!(s.state, State::Landed);
    assert_eq!(s.tested.unwrap().on, again);
    assert!(held_lines(&h).is_empty());
}

/// A bolt landed once and then read at the revision it was made at,
/// held there, with a submission queued.
fn held_at_made() -> (Harness, Rev, Rev, u64) {
    let (h, made, landing) = landed_once();
    h.branch_at(BRANCH, &made);
    h.work_on("unit/a", &made, &[("b/lib", Some("b2"))]);
    let two = h.submit("unit/a");
    assert_eq!(h.step(), Step::Held);
    (h, made, landing, two)
}

/// satisfies: `a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`
#[test]
fn the_operator_accepts_the_revision_a_branch_is_held_at() {
    let (h, made, landing, two) = held_at_made();
    let accepted = h.sluice().accept_branch(BRANCH, made.short()).unwrap();
    assert_eq!(
        accepted,
        Ok(Acceptance {
            revision: made.clone(),
            lacked: landing.clone(),
        })
    );
    assert_eq!(h.doc().held, None);
    assert_eq!(h.doc().landed, Some(made.clone()));
    assert_eq!(h.tip(), made, "it moves no branch");
    assert!(h.events().contains(&Event::Accepted {
        revision: made.clone(),
        lacked: landing.clone(),
    }));
    // The next round finds the branch moved from what it formed on, and
    // forms the queue on the accepted revision.
    assert_eq!(h.step(), Step::Stepped);
    assert!(h.events().contains(&Event::Moved {
        from: landing,
        to: made.clone(),
    }));
    h.settle();
    let s = h.sub(two);
    assert_eq!(s.state, State::Landed);
    assert_eq!(s.tested.unwrap().on, made);
    assert_eq!(h.w().parents(&h.tip())[0], made);
}

/// satisfies: `a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`
#[test]
fn an_acceptance_names_the_revision_the_branch_is_held_and_read_at() {
    let (h, made, landing, _) = held_at_made();
    let s = h.sluice();
    let version = h.version();
    let refused = |given: &str| s.accept_branch(BRANCH, given).unwrap().unwrap_err();
    let held_at = |read: &Rev| AcceptRefusal::NotHeldAt {
        held: made.clone(),
        read: read.clone(),
    };
    assert_eq!(refused(landing.as_str()), held_at(&made));
    assert_eq!(refused(&made.as_str()[..6]), held_at(&made), "too short");
    // Read at another revision since the hold was recorded: neither is
    // both the one held at and the one read.
    let since = h.w().work(&made, &[("c/lib", Some("since"))]);
    h.branch_at(BRANCH, &since);
    assert_eq!(refused(made.as_str()), held_at(&since));
    assert_eq!(refused(since.as_str()), held_at(&since));
    assert_eq!(h.version(), version, "nothing recorded");

    assert_eq!(
        s.accept_branch("bolt/none", made.as_str()).unwrap(),
        Err(AcceptRefusal::Absent)
    );
    h.w().hold_lock(BRANCH, true);
    assert_eq!(
        s.accept_branch(BRANCH, since.as_str()).unwrap(),
        Err(AcceptRefusal::Busy)
    );
    h.w().hold_lock(BRANCH, false);
}

/// satisfies: `a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`
#[test]
fn a_branch_that_is_not_held_has_nothing_to_accept() {
    let (h, _, landing) = landed_once();
    let version = h.version();
    assert_eq!(
        h.sluice().accept_branch(BRANCH, landing.as_str()).unwrap(),
        Err(AcceptRefusal::NotHeld(landing))
    );
    assert_eq!(h.version(), version, "nothing recorded");
}

/// satisfies: `a-read-of-sluice-changes-nothing`: a status read held, once
/// the host process's reading is current, reads every branch as the host
/// holds it and asks no remote: no fetch of the branch and no read of its
/// records afresh. One that is not held reads them afresh, and a round never
/// reads held.
#[test]
fn a_held_status_asks_no_remote() {
    let h = Harness::bolt();
    h.w().on_remote(BRANCH);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let one = h.submit("unit/a");
    let (fetches, reads) = (h.w().fetches(), h.w().state_reads());
    let status = h.sluice().holding().status(BRANCH).unwrap();
    assert_eq!(status.submissions.len(), 1);
    assert_eq!(status.submissions[0].id, one);
    assert_eq!(
        (h.w().fetches(), h.w().state_reads()),
        (fetches, reads),
        "a held status asked a remote"
    );
    h.sluice().status(BRANCH).unwrap();
    assert!(h.w().fetches() + h.w().state_reads() > fetches + reads);
    assert!(h.sluice().holding().round(BRANCH).is_err());
}

/// satisfies: `a-queues-home-is-read-from-its-records-and-moves-in-written-steps`:
/// the overview's branch and a branch's status name its home, `in this host's
/// own files` and `on origin`, and, while a move is written, where it goes,
/// since when, and how many combinations under test it waits for.
#[test]
fn the_overview_names_each_branchs_home_and_its_move() {
    use sluice_core::overview::{HomeView, MovingView};
    let unsigned = sluice_conformance::policy(false, "fail", 4);
    let signed = unsigned.replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n";
    let home_of = |h: &Harness| {
        let s = h.sluice();
        let view = s
            .overview(None)
            .unwrap()
            .into_iter()
            .find(|b| b.branch == BRANCH)
            .expect("the overview lists the branch");
        let status = s.status(BRANCH).unwrap().home;
        assert_eq!(
            view.home, status,
            "the overview and the status say one home"
        );
        view.home.expect("a home")
    };

    let h = Harness::new(&unsigned);
    h.w().hold_runs(true);
    h.work(
        "unit/p",
        "agent-p",
        &[(".config/sluice.toml", Some(&signed))],
    );
    let p = h.submit("unit/p");
    let at = h.w().work(&h.sub(p).head, &[("a/lib", Some("a2"))]);
    h.w().session("unit/a", "agent-a", &at);
    h.submit("unit/a");
    h.step();
    let here = home_of(&h);
    assert_eq!(
        here,
        HomeView {
            at: "here".into(),
            moving: None
        }
    );
    assert_eq!(here.line(), "in this host's own files");
    let first = h
        .doc()
        .candidates
        .iter()
        .find(|c| c.submissions == [p])
        .unwrap()
        .revision
        .clone();
    h.w().complete(&first);
    h.step();
    h.step();
    let moving = home_of(&h);
    let since = match &moving.moving {
        Some(MovingView { to, since, waiting }) => {
            assert_eq!((to.as_str(), *waiting), ("origin", 1));
            since.clone()
        }
        None => panic!("no move: {moving:?}"),
    };
    assert_eq!(
        moving.line(),
        format!("moving to origin since {since}, waiting for 1 combination under test")
    );
    let v = serde_json::to_value(&moving).unwrap();
    assert_eq!(v["at"], "here");
    assert_eq!(v["moving"]["to"], "origin");

    let h = Harness::new(&signed);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    let origin = home_of(&h);
    assert_eq!(origin.line(), "on origin");
}

/// A branch whose records are on its remote, trusting the signer `box`,
/// led by `a`, which signs as `box`; and `a` itself, with no room, so the
/// run it opens waits open.
fn led_with_no_room(h: &Harness) -> sluice_core::Sluice<'_> {
    h.w().be_host("a");
    let s = h.sluice().as_peer(sluice_core::Peer {
        name: "a".into(),
        repository: "this-repository".into(),
        lease: std::time::Duration::from_secs(300),
        alive: std::time::Duration::from_secs(120),
        signer: Some("box".into()),
        systems: None,
        expire_after: sluice_core::EXPIRE_AFTER,
        version: None,
    });
    h.w().no_room();
    s
}

/// The bolt's policy with its records on `origin`, trusting `box`.
fn signed() -> Harness {
    let p = sluice_conformance::policy(false, "fail", 4).replace(
        "trust = [\"open\", \"sandbox\", \"container\"]\n",
        "trust = [\"box\"]\nremote = \"origin\"\n",
    ) + "\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n";
    let h = Harness::new(&p);
    h.w().signs_as("box");
    h
}

/// satisfies: `an-entrys-state-is-readable-from-every-host-that-submits-to-its-branch`:
/// a status reads each run's state: a run waiting for room says since when.
#[test]
fn a_run_waiting_for_room_says_since_when() {
    let h = signed();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    led_with_no_room(&h).step(BRANCH).unwrap();
    h.w().advance(chrono::Duration::minutes(12));
    led_with_no_room(&h).step(BRANCH).unwrap();
    let view = h.sluice().branch_view_of(BRANCH).unwrap();
    let c = &view.candidates[0];
    let run = &c.runs[0];
    assert_eq!(run.state, sluice_core::records::RunState::Open);
    let opened = h.doc().candidates[0].runs[0]
        .opened
        .clone()
        .expect("when it opened");
    assert_eq!(run.since.as_deref(), Some(opened.as_str()));
    let now = chrono::DateTime::parse_from_rfc3339(&opened)
        .unwrap()
        .to_utc()
        + chrono::Duration::minutes(12);
    let said = sluice_core::overview::run_time(c, now).expect("a line of its runs");
    assert_eq!(said, format!("waiting for room since {opened}"));
    assert!(!said.contains(" of "), "no time against its limit: {said}");
}

/// satisfies: `an-entrys-state-is-readable-from-every-host-that-submits-to-its-branch`:
/// a status reads each run's state: a running run's time runs from its own
/// start, against its time limit.
#[test]
fn a_running_runs_time_is_its_own() {
    let h = signed();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    led_with_no_room(&h).step(BRANCH).unwrap();
    // It waits 30 minutes for room, then runs.
    h.w().advance(chrono::Duration::minutes(30));
    led_with_no_room(&h).step(BRANCH).unwrap();
    h.w().has_room();
    h.sluice()
        .as_peer(sluice_core::Peer {
            name: "a".into(),
            repository: "this-repository".into(),
            lease: std::time::Duration::from_secs(300),
            alive: std::time::Duration::from_secs(120),
            signer: Some("box".into()),
            systems: None,
            expire_after: sluice_core::EXPIRE_AFTER,
            version: None,
        })
        .step(BRANCH)
        .unwrap();
    let running = h.doc().candidates[0].runs[0]
        .running
        .clone()
        .expect("its own start");
    let view = h.sluice().branch_view_of(BRANCH).unwrap();
    let c = &view.candidates[0];
    assert_eq!(c.runs[0].since.as_deref(), Some(running.as_str()));
    let now = chrono::DateTime::parse_from_rfc3339(&running)
        .unwrap()
        .to_utc()
        + chrono::Duration::minutes(4);
    assert_eq!(
        sluice_core::overview::run_time(c, now).as_deref(),
        Some("4m00s of 20m")
    );
}
