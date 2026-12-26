//! What a pass of the host process reads and asks, on the fakes' paused
//! clock: the passes of the host process run here as `host_process::pass`
//! runs them, in the test's own process.

use crate::support;

/// Refused every round, on the fakes' paused clock
/// (`rounds-alone-push-a-held-landing-once-a-minute-at-most`): a
/// branch whose one work is a landing the forge refused has its round,
/// which pushes the landing again, at the first pass and then once a
/// minute, however many passes come between; its passes otherwise read
/// its records alone.
#[test]
fn a_held_landing_is_pushed_once_a_minute() {
    support::in_kit(|kit| {
        use sluice_core::ops::{SubmitHead, SubmitRequest};
        const BRANCH: &str = "bolt/x";
        let f = sluice_fakes::Fakes::new();
        f.world.init(
            BRANCH,
            &[
                (
                    ".config/sluice.toml",
                    "[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\ntrust = [\"open\", \"sandbox\", \"container\"]\n",
                ),
                ("lib/a.py", "a"),
            ],
        );
        f.world.task("lib:test", "lib/");
        f.world.forge_refuses(BRANCH, Some("push declined"));
        let head = f
            .world
            .work(&f.world.tip(BRANCH), &[("lib/a.py", Some("b"))]);
        f.world.session("unit/a", "agent-a", &head);
        let host = support::FakeHost::new(f.world.clone(), 0);
        // The pass's clock, the kit's on tokio's paused clock: it moves
        // only as the test moves it. The rounds read it too, so a round
        // measures its minute since its last push of the held landing as
        // the pass measures its own.
        struct Paused(weir_resident::tasks::Clock);
        impl sluice_core::Clock for Paused {
            fn now(&self) -> chrono::DateTime<chrono::Utc> {
                let now = self.0.now();
                chrono::DateTime::from_timestamp(now.unix_timestamp(), now.nanosecond())
                    .expect("a time")
            }
        }
        let clock = Paused(kit.clock());
        let s =
            sluice_core::Sluice::new(f.seams(), &clock).as_peer(sluice::exec::Host::peer(&host));
        s.submit(&SubmitRequest {
            head: SubmitHead::Worktree("unit/a".into()),
            branch: BRANCH.into(),
            after: vec![],
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .unwrap()
        .unwrap();
        for _ in 0..10 {
            if s.holds_refused_landing(BRANCH).unwrap() {
                break;
            }
            s.round(BRANCH).unwrap();
        }
        assert!(s.holds_refused_landing(BRANCH).unwrap(), "a landing held");
        let pushes = || f.world.refused_moves().len();
        let advance = |secs: u64| {
            tokio::runtime::Handle::current()
                .block_on(tokio::time::advance(std::time::Duration::from_secs(secs)))
        };
        let mut kept =
            sluice::host_process::pass::Kept::handed(Default::default(), Default::default());
        let mut pass = || {
            let released = sluice::host_process::pass::release(&s, None, None);
            sluice::host_process::pass::pass(&s, &host, &(), &clock, &mut kept, &released).unwrap()
        };
        // Its combination's checkout released first, each round that releases
        // it in play: two minutes of passes.
        for _ in 0..40 {
            advance(3);
            pass();
        }
        advance(61);
        let before = pushes();
        let report = pass();
        assert!(report.held, "{report:?}");
        assert!(!report.in_play, "{report:?}");
        assert_eq!(pushes(), before + 1, "pushed at the minute");
        for _ in 0..19 {
            advance(3);
            pass();
        }
        assert_eq!(pushes(), before + 1, "no push within the minute");
        advance(3);
        pass();
        assert_eq!(pushes(), before + 2, "pushed again a minute on");
    });
}

/// A pass of a repository with nothing in play builds no overview to learn
/// whether the repository has sluice: it reads a branch's revision once, for
/// its intake, and no file of it, where an overview reads the revision again
/// for the branch's view (deneb, 2026-11-27: `sluice daemon` at about half a
/// core, each pass building every repository's overview and parsing its log).
#[test]
fn an_idle_pass_reads_no_branchs_view() {
    use sluice_core::ops::{SubmitHead, SubmitRequest};
    const BRANCH: &str = "bolt/x";
    let f = sluice_fakes::Fakes::new();
    f.world.init(
        BRANCH,
        &[
            (
                ".config/sluice.toml",
                "[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\ntrust = [\"open\", \"sandbox\", \"container\"]\n",
            ),
            ("lib/a.py", "a"),
        ],
    );
    f.world.task("lib:test", "lib/");
    let head = f
        .world
        .work(&f.world.tip(BRANCH), &[("lib/a.py", Some("b"))]);
    f.world.session("unit/a", "agent-a", &head);
    let host = support::FakeHost::new(f.world.clone(), 0);
    let s = sluice_core::Sluice::new(f.seams(), &f.clock).as_peer(sluice::exec::Host::peer(&host));
    s.submit(&SubmitRequest {
        head: SubmitHead::Worktree("unit/a".into()),
        branch: BRANCH.into(),
        after: vec![],
        priority: 0,
        subject: None,
        trace: None,
        drive: None,
    })
    .unwrap()
    .unwrap();
    let mut kept = sluice::host_process::pass::Kept::handed(Default::default(), Default::default());
    let mut pass = || {
        let released = sluice::host_process::pass::release(&s, None, None);
        sluice::host_process::pass::pass(&s, &host, &(), &f.clock, &mut kept, &released).unwrap()
    };
    for _ in 0..20 {
        if !pass().in_play {
            break;
        }
    }
    assert!(!s.in_play(BRANCH).unwrap(), "the submission landed");
    let (revisions, files) = (f.world.revision_reads(), f.world.file_reads());
    let report = pass();
    assert!(!report.in_play && !report.no_sluice, "{report:?}");
    assert_eq!(
        (
            f.world.revision_reads() - revisions,
            f.world.file_reads() - files
        ),
        (1, 0),
        "an idle pass read a branch's revision past its intake's, or a file of it"
    );
}

/// `a-branch-that-cannot-be-read-is-refused-alone@c8d236d40181`: a branch
/// whose records this release cannot read is refused
/// alone. On deneb on 2026-12-03, client/switchboard-kit's `main`
/// held a run `testing`, as sluice 0.93.2 wrote it, and the host
/// process's log named the branch at each pass, 2,073 lines that day.
/// Each pass passes the branch by in the words it was refused with, the
/// log says so once while those words stand, no pass writes to the
/// branch, and the work of every other branch lands.
#[test]
fn a_branch_whose_records_cannot_be_read_is_refused_alone() {
    use sluice_core::ops::{SubmitHead, SubmitRequest};
    use sluice_core::records::{BranchDoc, State};
    const REFUSED: &str = "main";
    const OTHER: &str = "bolt/x";
    const REPOSITORY: &str = "/repositories/kit.git";
    const POLICY: &str = "[branches.main]\nrequire = [\"#gate\"]\ntrust = [\"open\", \"sandbox\", \"container\"]\n\n[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\ntrust = [\"open\", \"sandbox\", \"container\"]\n";
    let f = sluice_fakes::Fakes::new();
    for branch in [REFUSED, OTHER] {
        f.world.init(
            branch,
            &[(".config/sluice.toml", POLICY), ("lib/a.py", "a")],
        );
    }
    f.world.task("lib:test", "lib/");
    // `main`'s records as a host of sluice 0.93.2 wrote them: a
    // combination under test whose run is `testing`, a state this release
    // has no more.
    let tip = f.world.tip(REFUSED);
    let mut doc = serde_json::to_value(BranchDoc::new(REFUSED)).unwrap();
    doc["candidates"] = serde_json::json!([{
        "id": "c1",
        "on": tip,
        "submissions": [1],
        "revision": tip,
        "state": "testing",
        "runs": [{ "checks": ["#gate"], "state": "testing" }],
    }]);
    f.world
        .put_file(REFUSED, "branch", &serde_json::to_vec_pretty(&doc).unwrap());
    let records = (f.world.files(REFUSED), f.world.version(REFUSED));
    let head = f
        .world
        .work(&f.world.tip(OTHER), &[("lib/a.py", Some("b"))]);
    f.world.session("unit/a", "agent-a", &head);
    let host = support::FakeHost::new(f.world.clone(), 0);
    let s = sluice_core::Sluice::new(f.seams(), &f.clock).as_peer(sluice::exec::Host::peer(&host));
    let id = s
        .submit(&SubmitRequest {
            head: SubmitHead::Worktree("unit/a".into()),
            branch: OTHER.into(),
            after: vec![],
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .unwrap()
        .unwrap()
        .id;
    let mut kept = sluice::host_process::pass::Kept::handed(Default::default(), Default::default());
    let mut logged: Vec<String> = Vec::new();
    let mut words = None;
    for _ in 0..20 {
        let released = sluice::host_process::pass::release(&s, None, None);
        let report =
            sluice::host_process::pass::pass(&s, &host, &(), &f.clock, &mut kept, &released)
                .unwrap();
        assert_eq!(
            report.failed.keys().collect::<Vec<_>>(),
            [REFUSED],
            "{report:?}"
        );
        assert!(report.in_play, "a branch that cannot be read is in play");
        let said = &report.failed[REFUSED];
        assert!(said.contains("unknown variant `testing`"), "{said}");
        words = Some(said.clone());
        logged.extend(report.logged(REPOSITORY));
    }
    let words = words.unwrap();
    assert_eq!(
        s.state(id).unwrap().map(|sub| sub.state),
        Some(State::Landed),
        "{OTHER}'s submission lands past {REFUSED}"
    );
    assert_eq!(
        logged
            .iter()
            .filter(|l| l.contains(REFUSED) || l.contains(&words))
            .collect::<Vec<_>>(),
        [&format!(
            "{REPOSITORY}: {REFUSED} could not be read, passed by: {words}"
        )],
        "said once in twenty passes"
    );
    assert_eq!(
        (f.world.files(REFUSED), f.world.version(REFUSED)),
        records,
        "no pass wrote to {REFUSED}"
    );
}

/// An outcome whose hand-over failed is handed over by a later pass, though
/// nothing else is open on its branch, and the passes between ask nothing.
#[test]
fn a_quiet_branch_hands_over_what_it_owes() {
    support::in_kit(|kit| {
        use sluice_core::ops::{SubmitHead, SubmitRequest};
        const BRANCH: &str = "bolt/x";
        let f = sluice_fakes::Fakes::new();
        f.world.init(
            BRANCH,
            &[
                (
                    ".config/sluice.toml",
                    "[branches.\"bolt/*\"]\nrequire = [\"#gate\"]\ntrust = [\"open\", \"sandbox\", \"container\"]\n",
                ),
                ("lib/a.py", "a"),
            ],
        );
        f.world.task("lib:test", "lib/");
        let head = f
            .world
            .work(&f.world.tip(BRANCH), &[("lib/a.py", Some("b"))]);
        f.world.session("unit/a", "agent-a", &head);
        let host = support::FakeHost::new(f.world.clone(), 0);
        struct Paused(weir_resident::tasks::Clock);
        impl sluice_core::Clock for Paused {
            fn now(&self) -> chrono::DateTime<chrono::Utc> {
                let now = self.0.now();
                chrono::DateTime::from_timestamp(now.unix_timestamp(), now.nanosecond())
                    .expect("a time")
            }
        }
        let clock = Paused(kit.clock());
        let s =
            sluice_core::Sluice::new(f.seams(), &clock).as_peer(sluice::exec::Host::peer(&host));
        f.world.carrier_fails(Some("the forge is away"));
        s.submit(&SubmitRequest {
            head: SubmitHead::Worktree("unit/a".into()),
            branch: BRANCH.into(),
            after: vec![],
            priority: 0,
            subject: None,
            trace: None,
            drive: None,
        })
        .unwrap()
        .unwrap();
        let mut kept =
            sluice::host_process::pass::Kept::handed(Default::default(), Default::default());
        let mut pass = || {
            tokio::runtime::Handle::current()
                .block_on(tokio::time::advance(std::time::Duration::from_secs(3)));
            let released = sluice::host_process::pass::release(&s, None, None);
            sluice::host_process::pass::pass(&s, &host, &(), &clock, &mut kept, &released).unwrap()
        };
        for _ in 0..10 {
            pass();
        }
        assert!(f.world.live_places().is_empty());
        assert!(f.world.delivered().is_empty());
        assert!(!pass().in_play, "it waits for its next try");

        f.world.carrier_fails(None);
        for _ in 0..25 {
            pass();
        }
        assert_eq!(f.world.delivered().len(), 1);
        assert!(!pass().in_play);
    });
}
