//! What a pass of the host process reads and asks, on the fakes' paused
//! clock (129, 152): the passes of the host process run here as
//! `host_process::pass` runs them, in the test's own process.

/// The parts of the tests' support that these tests take.
mod support {
    pub mod fake_host;
    pub mod kit;

    pub use fake_host::*;
    pub use kit::*;
}

/// refused-landing, "Refused every round" and design D3 of the change
/// `sluice-host-makes-each-change`, on the fakes' paused clock: a branch
/// whose one work is a landing the forge refused has its round, which
/// pushes the landing again, at the first pass and then once a minute,
/// however many passes come between; its passes otherwise read its
/// records alone.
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
                    "[branches.\"bolt/*\"]\nrequired = [\"#gate\"]\ntrust = [\"open\", \"sandbox\", \"container\"]\n",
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
        let s =
            sluice_core::Sluice::new(f.seams(), &f.clock).as_peer(sluice::exec::Host::peer(&host));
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
        // The pass's clock, the kit's on tokio's paused clock: it moves
        // only as the test moves it.
        struct Paused(weir_resident::tasks::Clock);
        impl sluice_core::Clock for Paused {
            fn now(&self) -> chrono::DateTime<chrono::Utc> {
                let now = self.0.now();
                chrono::DateTime::from_timestamp(now.unix_timestamp(), now.nanosecond())
                    .expect("a time")
            }
        }
        let clock = Paused(kit.clock());
        let advance = |secs: u64| {
            tokio::runtime::Handle::current()
                .block_on(tokio::time::advance(std::time::Duration::from_secs(secs)))
        };
        let mut kept =
            sluice::host_process::pass::Kept::handed(Default::default(), Default::default());
        let mut pass = || {
            let released = sluice::host_process::pass::release(&s);
            sluice::host_process::pass::pass(&s, &host, &(), &clock, false, &mut kept, &released)
                .unwrap()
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

/// 129, 137: a pass of a repository with nothing in play builds no
/// overview to learn whether the repository has sluice: it reads a
/// branch's revision once, for its intake, and no file of it, where an
/// overview reads the revision again for the branch's view (deneb, 2026-11-27: `sluice daemon`
/// at about half a core, each pass building every repository's overview
/// and parsing its log).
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
                "[branches.\"bolt/*\"]\nrequired = [\"#gate\"]\ntrust = [\"open\", \"sandbox\", \"container\"]\n",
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
        let released = sluice::host_process::pass::release(&s);
        sluice::host_process::pass::pass(&s, &host, &(), &f.clock, false, &mut kept, &released)
            .unwrap()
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
