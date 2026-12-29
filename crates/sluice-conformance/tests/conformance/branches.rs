//! Making and removing a branch sluice lands on, over the fakes.

use sluice_conformance::{policy, Crash, Harness, Rig, BRANCH};
use sluice_core::acts::Aside;
use sluice_core::branches::{AsideRefusal, InUse, MakeRefusal, RemoveRefusal};
use sluice_core::ops::BRANCH_NAME;
use sluice_core::records::State;
use sluice_core::{Peer, Sluice, Step, SubmitHead, SubmitRefusal, SubmitRequest};
use sluice_events::Event;
use sluice_fakes::Unread;
use sluice_seams::{Holder, Rev, Spelling};

/// Any host: `main` is on no remote here, so it has no lead.
fn by() -> Holder {
    Holder {
        client: "one".into(),
        host: "one".into(),
        take: 1,
    }
}

/// `bolt/x` and `main`, each gated, `main` made at `bolt/x`'s revision.
fn harness() -> Harness {
    let h = Harness::new(
        &(policy(false, "fail", 4)
            + "\n[branches.main]\nrequire = [\"#gate\"]\ntimeout = \"20m\"\n"),
    );
    h.sluice().make_branch("main", BRANCH).unwrap().unwrap();
    h
}

/// satisfies: `sluice-makes-a-branch-only-from-a-branch-it-lands-on`
#[test]
fn a_branch_is_made_once_at_the_other_branchs_revision() {
    let h = harness();
    let s = h.sluice();
    let main = s.seams().branch.fetch("main").unwrap().unwrap();
    assert_eq!(s.make_branch("bolt/y", "main").unwrap(), Ok(main.clone()));
    assert_eq!(
        s.seams().branch.fetch("bolt/y").unwrap().as_ref(),
        Some(&main)
    );
    assert_eq!(
        s.make_branch("bolt/y", "main").unwrap(),
        Err(MakeRefusal::Present(Some(main)))
    );
}

/// satisfies: `sluice-makes-a-branch-only-from-a-branch-it-lands-on`
#[test]
fn a_branch_is_made_only_from_and_as_a_branch_sluice_lands_on() {
    let h = harness();
    let s = h.sluice();
    assert_eq!(
        s.make_branch("bolt/y", "nowhere").unwrap(),
        Err(MakeRefusal::NoFrom)
    );
    assert_eq!(
        s.make_branch("other/y", "main").unwrap(),
        Err(MakeRefusal::NotManaged)
    );
    assert_eq!(s.seams().branch.fetch("other/y").unwrap(), None);
}

/// satisfies: `sluice-removes-a-branch-only-once-its-work-landed-elsewhere`
#[test]
fn a_branch_is_removed_only_once_its_work_has_landed_into_another() {
    let h = harness();
    let s = h.sluice();
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let id = h.submit("unit/a");
    assert_eq!(
        s.remove_branch(BRANCH, "main").unwrap(),
        Err(RemoveRefusal::Queued(vec![id]))
    );
    h.w().hold_runs(false);
    h.settle();
    let tip = h.tip();
    assert_eq!(
        s.remove_branch(BRANCH, "main").unwrap(),
        Err(RemoveRefusal::NotLanded(tip.clone()))
    );
    // The bolt lands on main: its revision is now in main's history.
    let main = s.seams().branch.fetch("main").unwrap().unwrap();
    s.seams()
        .branch
        .move_to("main", &by(), &main, &tip)
        .unwrap();
    assert_eq!(s.remove_branch(BRANCH, "main").unwrap(), Ok(tip.clone()));
    assert_eq!(s.seams().branch.fetch(BRANCH).unwrap(), None);
    assert_eq!(
        s.remove_branch(BRANCH, "main").unwrap(),
        Err(RemoveRefusal::Absent)
    );
    // Its records stay, among the finished ones once landed.
    assert_eq!(s.history(BRANCH).unwrap()[0].state, State::Landed);
    // Read as any branch's, the branch said to be gone.
    let status = s.status(BRANCH).unwrap();
    assert!(!status.is_unknown());
    assert!(status.gone);
    assert_eq!(status.at, Some(tip));
    assert_eq!(status.finished, 1);
    assert!(gone_in_overview(&h, BRANCH));
}

/// The overview's view of `branch`, which names it.
fn gone_in_overview(h: &Harness, branch: &str) -> bool {
    h.sluice()
        .overview(None)
        .unwrap()
        .into_iter()
        .find(|b| b.branch == branch)
        .unwrap_or_else(|| panic!("the overview names {branch}"))
        .gone
}

/// A branch made here and removed, every submission to it made
/// elsewhere, so its records hold the revision it was made at alone: a
/// status answers it from them, its queue and its history empty, and
/// says it is gone, as the overview names it; a branch with neither
/// records nor a revision is no branch to a status.
///
/// satisfies: `sluice-removes-a-branch-only-once-its-work-landed-elsewhere`
#[test]
fn a_branch_removed_with_nothing_submitted_here_answers_its_status() {
    let h = harness();
    let s = h.sluice();
    let main = s.make_branch("bolt/y", "main").unwrap().unwrap();
    assert!(!s.status("bolt/y").unwrap().gone);
    assert!(!gone_in_overview(&h, "bolt/y"));
    assert_eq!(s.remove_branch("bolt/y", "main").unwrap(), Ok(main));

    let status = s.status("bolt/y").unwrap();
    assert!(!status.is_unknown(), "{status:?}");
    assert!(status.gone);
    assert_eq!(status.at, None);
    assert!(status.submissions.is_empty());
    assert_eq!(status.finished, 0);
    assert!(s.history("bolt/y").unwrap().is_empty());
    assert!(gone_in_overview(&h, "bolt/y"));
    assert!(!s.status("main").unwrap().gone);

    let never = s.status("bolt/never").unwrap();
    assert!(never.is_unknown());
    assert!(!s
        .overview(None)
        .unwrap()
        .iter()
        .any(|b| b.branch == "bolt/never"));
}

/// satisfies: `sluice-removes-a-branch-only-once-its-work-landed-elsewhere`,
/// `making-or-removing-a-branch-is-no-landing`
#[test]
fn a_removal_names_a_branch_to_have_landed_into() {
    let h = harness();
    let s = h.sluice();
    assert_eq!(
        s.remove_branch(BRANCH, "nowhere").unwrap(),
        Err(RemoveRefusal::NoInto)
    );
    assert!(s.seams().branch.fetch(BRANCH).unwrap().is_some());
}

/// satisfies: `a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`,
/// `sluice-makes-a-branch-only-from-a-branch-it-lands-on`,
/// `sluice-removes-a-branch-only-once-its-work-landed-elsewhere`
#[test]
fn a_branch_made_again_stands_on_the_revision_it_was_made_at() {
    let h = harness();
    let s = h.sluice();
    let made = h.tip();
    s.make_branch("bolt/r", "main").unwrap().unwrap();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.settle();
    let landing = h.tip();
    assert_eq!(h.doc().landed, Some(landing.clone()));
    let main = s.seams().branch.fetch("main").unwrap().unwrap();
    s.seams()
        .branch
        .move_to("main", &by(), &main, &landing)
        .unwrap();
    assert_eq!(
        s.remove_branch(BRANCH, "main").unwrap(),
        Ok(landing.clone())
    );

    // A refused make writes nothing.
    let version = || s.seams().state.read("bolt/r").unwrap().version;
    let before = version();
    let r = s.seams().branch.fetch("bolt/r").unwrap();
    assert_eq!(
        s.make_branch("bolt/r", "main").unwrap(),
        Err(MakeRefusal::Present(r))
    );
    assert_eq!(version(), before);

    // Made again from a branch whose revision lacks the old landing.
    assert_eq!(s.make_branch(BRANCH, "bolt/r").unwrap(), Ok(made.clone()));
    assert_eq!(h.doc().landed, Some(made.clone()));
    h.work("unit/b", "agent-b", &[("b/lib", Some("b2"))]);
    let two = h.submit("unit/b");
    h.settle();
    let sub = h.sub(two);
    assert_eq!(sub.state, State::Landed);
    assert_eq!(sub.tested.unwrap().on, made);
    assert_eq!(h.judged_at(&sub.landed_as.unwrap()), made);
    assert!(!h
        .events()
        .iter()
        .any(|e| matches!(e, sluice_core::records::Event::Held { .. })));
}

/// satisfies: `a-round-forms-nothing-on-a-revision-that-lacks-the-last-landing`,
/// `sluice-removes-a-branch-only-once-its-work-landed-elsewhere`
#[test]
fn a_held_branch_removed_leaves_no_hold() {
    let h = harness();
    let s = h.sluice();
    let made = h.tip();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.settle();
    h.branch_at(BRANCH, &made);
    assert_eq!(h.step(), Step::Held);
    assert!(h.doc().held.is_some());
    assert_eq!(s.remove_branch(BRANCH, "main").unwrap(), Ok(made));
    assert_eq!(h.doc().held, None);
}

/// `name` aside at `at`.
fn aside(name: &str, at: &Rev) -> Aside {
    Aside {
        to: name.into(),
        at: at.clone(),
    }
}

/// The host `name` with the default lease of five minutes.
fn on<'a>(h: &'a Harness, name: &str) -> Sluice<'a> {
    h.w().be_host(name);
    h.sluice().as_peer(Peer {
        name: name.into(),
        ..Peer::default()
    })
}

/// A branch of ended work gives up its name with every commit on it, landed
/// into another branch or not, and the new branch of that name starts at its
/// own base. A name that is taken aside gets a number. On a remote it goes in
/// one push, and one that stopped before it was recorded is not pushed again.
#[test]
fn a_taken_name_moves_the_old_branch_aside() {
    let h = harness();
    let s = h.sluice();
    let revision = |branch: &str| s.seams().branch.fetch(branch).unwrap();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    h.submit("unit/a");
    h.settle();
    let old = h.tip();
    let main = revision("main").unwrap();
    assert_ne!(old, main);

    let first = format!("ended/{BRANCH}");
    let moved = s.set_aside_branch(BRANCH).unwrap();
    assert_eq!(moved, Ok(aside(&first, &old)));
    assert_eq!(revision(BRANCH), None);
    assert_eq!(revision(&first), Some(old.clone()));
    assert_eq!(h.doc().landed, None);
    assert_eq!(h.doc().made_from, None);
    assert_eq!(
        s.set_aside_branch(BRANCH).unwrap(),
        Err(AsideRefusal::Absent)
    );

    assert_eq!(s.make_branch(BRANCH, "main").unwrap(), Ok(main.clone()));
    assert_eq!(h.doc().landed, Some(main.clone()));
    assert_eq!(h.doc().made_from.as_deref(), Some("main"));
    let second = format!("{first}-2");
    let moved = s.set_aside_branch(BRANCH).unwrap();
    assert_eq!(moved, Ok(aside(&second, &main)));
    assert_eq!(revision(&first), Some(old), "the first stays");

    s.make_branch("bolt/r", "main").unwrap().unwrap();
    h.w().on_remote("bolt/r");
    h.w().crash(Crash::AfterMove);
    assert!(s.set_aside_branch("bolt/r").is_err());
    let moved = s.set_aside_branch("bolt/r").unwrap();
    assert_eq!(moved, Ok(aside("ended/bolt/r", &main)));
    assert_eq!(h.w().pushes().len(), 1, "one push");
    assert_eq!(revision("bolt/r"), None);
    assert_eq!(revision("ended/bolt/r"), Some(main));
}

/// A push that takes a branch from its name and has no answer can still
/// arrive. The next call reads the branch in a new term, goes on with what
/// happened, and says so of the branch; a removal that stopped before it said
/// so too.
#[test]
fn a_branch_that_went_with_no_answer_is_said_to_be_gone() {
    let h = harness();
    let main = h.w().tip("main");
    let s = h.sluice();
    for (branch, unread) in [("bolt/lost", Unread::Lost), ("bolt/made", Unread::Made)] {
        s.make_branch(branch, "main").unwrap().unwrap();
        h.w().on_remote(branch);
        h.w().next_push_unread(unread);
        assert!(s.set_aside_branch(branch).is_err());
        h.w().advance(chrono::Duration::seconds(5));
        let to = format!("ended/{branch}");
        let moved = s.set_aside_branch(branch).unwrap();
        assert_eq!(moved, Ok(aside(&to, &main)));
        let said = h.w().events().into_iter();
        let archived = said.filter(|e| matches!(e, Event::BranchArchived(e) if e.branch == branch));
        assert_eq!(archived.count(), 1);
    }
    s.make_branch("bolt/gone", "main").unwrap().unwrap();
    h.w().on_remote("bolt/gone");
    h.w().crash(Crash::AfterMove);
    assert!(s.remove_branch("bolt/gone", "main").is_err());
    assert_eq!(s.remove_branch("bolt/gone", "main").unwrap(), Ok(main));
    let said = h.w().events();
    assert!(matches!(said.last(), Some(Event::BranchDeleted(e)) if e.branch == "bolt/gone"));
    assert_eq!(
        s.remove_branch("bolt/gone", "main").unwrap(),
        Err(RemoveRefusal::Absent)
    );
}

/// An open submission, a worktree and a lead on another host that lives each
/// keep a branch where it is, and the refusal names which. A lead that wrote
/// nothing for the lease keeps nothing.
#[test]
fn a_branch_in_use_is_never_moved_aside() {
    let h = harness();
    let used = |s: &Sluice<'_>| match s.set_aside_branch(BRANCH).unwrap() {
        Err(AsideRefusal::InUse(used)) => {
            assert_eq!(s.in_use(BRANCH).unwrap(), Some(used.clone()));
            used
        }
        other => panic!("{other:?}"),
    };
    h.w().hold_runs(true);
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let id = h.submit("unit/a");
    h.step();
    assert_eq!(used(&h.sluice()), InUse::Submissions(vec![id]));
    h.w().hold_runs(false);
    h.w().complete_all();
    h.settle();
    let tip = h.tip();

    h.w().check_out("/w/bolt", Some(BRANCH));
    assert_eq!(used(&h.sluice()), InUse::Worktree("/w/bolt".into()));
    h.w().check_out("/w/bolt", None);

    h.w().on_remote(BRANCH);
    assert!(on(&h, "this-host").keeps(BRANCH).unwrap());
    assert_eq!(used(&on(&h, "b")), InUse::Led("this-host".into()));
    h.w().advance(chrono::Duration::minutes(4));
    assert_eq!(used(&on(&h, "b")), InUse::Led("this-host".into()));
    assert_eq!(h.tip(), tip, "nothing moved");

    h.w().advance(chrono::Duration::minutes(2));
    let moved = on(&h, "b").set_aside_branch(BRANCH).unwrap();
    assert_eq!(moved, Ok(aside(&format!("ended/{BRANCH}"), &tip)));
    assert_eq!(h.w().lead_ref(BRANCH), None);
}

/// A branch whose name is above the bound of the store's events takes no
/// submission: the name is refused whole, and never cut.
#[test]
fn a_branch_with_too_long_a_name_takes_no_submission() {
    let h = harness();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let submit = |characters: usize| {
        let request = SubmitRequest {
            head: SubmitHead::Worktree(h.place("unit/a")),
            branch: format!("bolt/{}", "é".repeat(characters - 5)),
            after: Vec::new(),
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        };
        h.sluice().submit(&request).unwrap().unwrap_err()
    };
    assert_eq!(submit(BRANCH_NAME), SubmitRefusal::NoBranch);
    assert_eq!(submit(BRANCH_NAME + 1), SubmitRefusal::LongName);
}

/// Where a host's file system joins large and small letters, a branch has one
/// queue, its own: no submission is taken to it or of it under other letters,
/// and it is neither made again, removed nor moved aside under them, loose or
/// packed. Where names are exact, each is a name of its own.
#[test]
fn a_branch_in_other_letters_is_the_one_that_is_there() {
    let h = harness();
    h.work("unit/a", "agent-a", &[("a/lib", Some("a2"))]);
    let s = h.sluice();
    let other = BRANCH.to_uppercase().replace("BOLT", "bolt");
    let submit = |head: SubmitHead, branch: &str| {
        let request = SubmitRequest {
            head,
            branch: branch.into(),
            after: Vec::new(),
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        };
        h.sluice().submit(&request).unwrap()
    };
    let place = || SubmitHead::Worktree(h.place("unit/a"));
    assert_eq!(submit(place(), &other), Err(SubmitRefusal::NoBranch));

    h.w().joins(Spelling::Letters);
    let at = h.tip();
    for packed in [false, true] {
        if packed {
            h.w().pack(BRANCH);
        }
        let named = SubmitHead::Branch(other.clone());
        for (head, branch) in [(place(), other.as_str()), (named, "main")] {
            match submit(head, branch) {
                // A packed one is not there by another name to be read.
                Err(SubmitRefusal::NoHead(_)) if packed => {}
                Err(SubmitRefusal::Unfit(why)) => {
                    assert!(
                        why.contains(&format!("{other} is {BRANCH} on this host")),
                        "{why}"
                    )
                }
                other => panic!("{other:?}"),
            }
        }
        let made = s.make_branch(&other, "main").unwrap();
        assert_eq!(made, Err(MakeRefusal::Present(Some(at.clone()))));
        let removed = s.remove_branch(&other, "main").unwrap();
        assert_eq!(removed, Err(RemoveRefusal::Absent));
        let moved = s.set_aside_branch(&other).unwrap();
        assert_eq!(moved, Err(AsideRefusal::Absent));
        assert_eq!(h.tip(), at);
    }
    assert!(submit(place(), BRANCH).is_ok());
}
