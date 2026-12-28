use sluice_seams::Rev;

use super::*;
use crate::policy::Policy;
use crate::records::{Made, RESULT_SCHEMA};

const NOW: &str = "2026-12-27T12:00:00Z";

/// The SHA-256 that `c` stands for.
fn hash(c: char) -> String {
    c.to_string().repeat(64)
}

/// A pass of `task` on `system` that a run pushed, signed at `at` as `c`.
fn pass(task: &str, system: Option<&str>, at: &str, c: char) -> ResultLine {
    ResultLine {
        schema: RESULT_SCHEMA.into(),
        at: at.into(),
        kind: ResultKind::Ran,
        task: task.into(),
        hash: "k".into(),
        outcome: Outcome::Pass,
        host: None,
        executor: None,
        branch: "main".into(),
        combination: Rev::new("c1"),
        worktree: None,
        system: system.map(str::to_string),
        signer: Some("box".into()),
        took_ms: None,
        attempts: None,
        tests: None,
        figures: Default::default(),
        made: Some(Made {
            files: BTreeMap::from([("k.tar.gz".into(), hash('d'))]),
            pushed: true,
            signed: hash(c),
        }),
        again: false,
    }
}

fn check(task: &str, system: Option<&str>) -> Asked {
    Asked {
        task: task.into(),
        system: system.map(str::to_string),
        by: task.into(),
    }
}

fn named(of: &[(&str, &str, char)]) -> Trailers {
    let one =
        |(task, system, c): &(&str, &str, char)| ((task.to_string(), system.to_string()), hash(*c));
    of.iter().map(one).collect()
}

fn repair(of: char, at: &str, c: char) -> Repair {
    Repair {
        of: hash(of),
        by: ResultLine {
            again: true,
            ..pass("cli:build", Some("linux"), at, c)
        },
    }
}

/// `a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`:
/// each case of what a landing commit names.
#[test]
fn what_a_landing_commit_names() {
    let build = [check("cli:build", Some("linux"))];
    let both = [
        check("cli:build", Some("linux")),
        check("cli:build", Some("mac")),
    ];
    let of = |c| Ok(Names::Results(named(&[("cli:build", "linux", c)])));
    let at = |at, c| pass("cli:build", Some("linux"), at, c);
    let before = named(&[("cli:build", "linux", 'b')]);
    let none = Trailers::new();
    let unchanged = BTreeSet::from(["cli:build".to_string()]);
    let land = LandingOf {
        later: false,
        pushes: true,
        asked: &build,
        counted: &[],
        before: &before,
        unchanged: &unchanged,
        earlier: &none,
        repairs: &[],
        now: NOW,
    };

    // One on a later one's result, on a branch that pushes and on one that
    // does not.
    for pushes in [true, false] {
        let later = LandingOf {
            later: true,
            pushes,
            ..land
        };
        assert_eq!(names(&later), Ok(Names::LaterEntry));
    }
    // No push, and no check that makes a file.
    let silent = LandingOf {
        pushes: false,
        ..land
    };
    assert_eq!(names(&silent), Ok(Names::None));
    let bare = LandingOf { asked: &[], ..land };
    assert_eq!(names(&bare), Ok(Names::None));

    // The last signed, in either order; of one second, the greater hash.
    let (old, new) = (
        at("2026-12-27T11:00:00Z", 'f'),
        at("2026-12-27T11:05:00Z", '1'),
    );
    let same = at("2026-12-27T12:05:00+01:00", '2');
    for counted in [
        vec![old.clone(), new.clone()],
        vec![new.clone(), old.clone()],
    ] {
        let two = LandingOf {
            counted: &counted,
            ..land
        };
        assert_eq!(names(&two), of('1'));
    }
    for counted in [[new.clone(), same.clone()], [same, new.clone()]] {
        let two = LandingOf {
            counted: &counted,
            ..land
        };
        assert_eq!(names(&two), of('2'));
    }

    // A copy, whatever the age of what it names.
    assert_eq!(names(&land), of('b'));
    // A pass by `--again` of the copied one takes its place, the newest, up to
    // seven days old, and never that of the combination's own.
    let repairs = [
        repair('b', "2026-12-20T12:00:00Z", '3'),
        repair('b', "2026-12-26T12:00:00Z", '4'),
        repair('a', "2026-12-27T11:00:00Z", '5'),
    ];
    let mended = LandingOf {
        repairs: &repairs,
        ..land
    };
    assert_eq!(names(&mended), of('4'));
    let own = LandingOf {
        counted: std::slice::from_ref(&old),
        ..mended
    };
    assert_eq!(names(&own), of('f'));
    let late = [repair('b', "2026-12-19T12:00:00Z", '4')];
    let late = LandingOf {
        repairs: &late,
        ..land
    };
    assert_eq!(names(&late), of('b'));
    let mut failed = repair('b', "2026-12-26T12:00:00Z", '4');
    failed.by.outcome = Outcome::Fail;
    let failed = [failed];
    let failed = LandingOf {
        repairs: &failed,
        ..land
    };
    assert_eq!(names(&failed), of('b'));

    // None is copied for a check that the host did not read as unchanged,
    // whatever `--again` made of it. One that ran is named all the same.
    let changed = LandingOf {
        unchanged: &BTreeSet::new(),
        ..mended
    };
    assert_eq!(names(&changed), Err(Lacks(build.to_vec())));
    let ran = LandingOf {
        counted: std::slice::from_ref(&old),
        ..changed
    };
    assert_eq!(names(&ran), of('f'));
    // Nor where an earlier commit of the push names another, and so where it
    // names the same, or the same pass by `--again`.
    let earlier = |c| named(&[("cli:build", "linux", c)]);
    for (land, c, found) in [
        (land, 'c', Err(Lacks(build.to_vec()))),
        (land, 'b', of('b')),
        (mended, '4', of('4')),
    ] {
        let behind = LandingOf {
            earlier: &earlier(c),
            ..land
        };
        assert_eq!(names(&behind), found, "{c}");
    }

    // One that is required no more is not copied.
    let more = named(&[("cli:build", "linux", 'b'), ("cli:old", "linux", 'c')]);
    let less = LandingOf {
        before: &more,
        ..land
    };
    assert_eq!(names(&less), of('b'));

    // Two systems, one of its own and one copied.
    let copied = named(&[("cli:build", "linux", 'b'), ("cli:build", "mac", 'c')]);
    let two = LandingOf {
        asked: &both,
        counted: std::slice::from_ref(&new),
        before: &copied,
        ..land
    };
    let split = named(&[("cli:build", "linux", '1'), ("cli:build", "mac", 'c')]);
    assert_eq!(names(&two), Ok(Names::Results(split)));

    // One with neither lands nothing, and neither does one whose only pass
    // pushed nothing.
    let mut kept = new;
    kept.made.as_mut().unwrap().pushed = false;
    for counted in [vec![], vec![kept]] {
        let lacks = LandingOf {
            counted: &counted,
            before: &none,
            ..land
        };
        assert_eq!(names(&lacks), Err(Lacks(build.to_vec())));
    }

    // On no named system, the system of the result, or the word for any.
    let anywhere = [check("cli:build", None)];
    let (here, nowhere) = (
        [at("2026-12-27T11:00:00Z", '1')],
        [pass("cli:build", None, "2026-12-27T11:00:00Z", '1')],
    );
    for (counted, system) in [(&here, "linux"), (&nowhere, ANY_SYSTEM)] {
        let any = LandingOf {
            asked: &anywhere,
            counted,
            ..land
        };
        let found = named(&[("cli:build", system, '1')]);
        assert_eq!(names(&any), Ok(Names::Results(found)));
    }
    let any = LandingOf {
        asked: &anywhere,
        ..land
    };
    assert_eq!(names(&any), of('b'));

    a_tag_asks_for_its_own_checks();
}

/// A tag's checks are asked for by their own names, on each system that the
/// policy asks the tag on, and those that make no file not at all. One that
/// the policy names too is asked for by that name.
fn a_tag_asks_for_its_own_checks() {
    let policy = Policy::parse(
        "[tests]\nrunner = \"fake\"\n\n[branches.main]\nrequire = [\"#gate\", \"cli:dist\"]\n\
         remote = \"origin\"\ntrust = [\"box\"]\nsystems = [\"linux\", \"mac\"]\n\n\
         [signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\n\
         [cache]\npush = \"push {folder}\"\n\n\
         [systems]\nlinux = { os = \"linux\", arch = \"x86_64\" }\n\
         mac = { os = \"macos\", arch = \"aarch64\" }\n",
    )
    .unwrap();
    let rules = policy.rules_for("main").unwrap().unwrap();
    let held = |tasks: &[&str], making: &[&str]| TasksHeld {
        tasks: tasks.iter().map(|t| t.to_string()).collect(),
        kept_out: Vec::new(),
        makes_files: making.iter().map(|t| t.to_string()).collect(),
    };
    let held = BTreeMap::from([
        (
            "#gate".to_string(),
            held(
                &["cli:build", "cli:dist", "cli:lint"],
                &["cli:build", "cli:dist"],
            ),
        ),
        ("cli:dist".to_string(), held(&["cli:dist"], &["cli:dist"])),
    ]);
    let asked = asked(rules, &held);
    let of = |task: &str, system: &str, by: &str| Asked {
        by: by.into(),
        ..check(task, Some(system))
    };
    assert_eq!(
        asked,
        [
            of("cli:build", "linux", "#gate"),
            of("cli:build", "mac", "#gate"),
            of("cli:dist", "linux", "cli:dist"),
            of("cli:dist", "mac", "cli:dist"),
        ]
    );
    let before = named(&[("cli:build", "linux", 'b'), ("cli:dist", "mac", 'c')]);
    assert_eq!(
        missing(&before, &asked),
        [asked[1].clone(), asked[2].clone()]
    );
    let silent = Rules {
        pushes: false,
        ..rules.clone()
    };
    assert_eq!(super::asked(&silent, &held), []);
}
