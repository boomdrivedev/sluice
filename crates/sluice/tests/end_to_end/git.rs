//! See the module's line in `main.rs`. Each test needs git on the path,
//! so the module is in the check-tools tier. What sluice decides over
//! these seams is proven by units over their fakes; these tests check
//! the real tools' side.

#![cfg(feature = "tools")]

use sluice::profiles::local_refs::LocalRefs;
use sluice_seams::{Branch, CoveringVerdict, Formed, LandingCommit, Rev};

use crate::support::Repo;

fn rev(s: &str) -> Rev {
    Rev::new(s)
}

fn formed(f: Formed) -> Rev {
    match f {
        Formed::Revision(r) => r,
        Formed::Conflict { paths } => panic!("unexpected conflict on {paths:?}"),
    }
}

fn conflict(f: Formed) -> Vec<String> {
    match f {
        Formed::Conflict { mut paths } => {
            paths.sort();
            paths
        }
        Formed::Revision(r) => panic!("expected a conflict, formed {r}"),
    }
}

/// The local refs' contract with real git (section 1; 2 to 6, 10, 12,
/// 23, 43, 65, 122, 140; record 0083; rule core.39): a clean candidate's
/// tree is `git merge-tree`'s, of both parents, and git merges onto it;
/// each kind of conflict git reports names every path; unrelated
/// histories are an error; a landing's trailers read to git as sluice
/// writes them, a landing beside the queue's as passed; and the commit
/// that landed a head is read from git's walk of the branch's line.
#[test]
fn the_local_refs_against_real_git() {
    let repo = Repo::new("local-refs");
    repo.git(&["switch", "-q", "main"]);
    repo.write("plan.py", "base\n");
    repo.write("del.txt", "keep\n");
    repo.write("old.txt", "rename me\n");
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "base files"]);
    repo.git(&["switch", "-q", "--detach", "main"]);
    let r = LocalRefs::open(repo.dir()).expect("open");

    // A clean candidate is git's merge, a commit of the two.
    let onto = repo.branch("bolt/x", "main", &[("a", Some("1"))]);
    let head = repo.branch("unit/u", "main", &[("b", Some("2"))]);
    let candidate = formed(r.form(&rev(&onto), &rev(&head)).unwrap());
    let tree = repo.git(&["merge-tree", "--write-tree", &onto, &head]);
    assert_eq!(repo.rev(&format!("{candidate}^{{tree}}")), tree);
    assert_eq!(
        repo.git(&[
            "rev-parse",
            &format!("{candidate}^1"),
            &format!("{candidate}^2")
        ]),
        format!("{onto}\n{head}")
    );
    // git merges onto a candidate: a head that adds what the candidate's
    // first parent added conflicts there, and nowhere else.
    let again = repo.branch("unit/again", "main", &[("a", Some("3"))]);
    assert_eq!(conflict(r.form(&candidate, &rev(&again)).unwrap()), ["a"]);
    formed(r.form(&rev(&head), &rev(&again)).unwrap());

    // Content, modify/delete, rename/rename and add/add.
    let a = repo.branch("unit/a", "main", &[("plan.py", Some("a\n"))]);
    let b = repo.branch("unit/b", "main", &[("plan.py", Some("b\n"))]);
    assert_eq!(conflict(r.form(&rev(&a), &rev(&b)).unwrap()), ["plan.py"]);
    let del = repo.branch("unit/del", "main", &[("del.txt", None)]);
    let modi = repo.branch("unit/mod", "main", &[("del.txt", Some("changed\n"))]);
    assert_eq!(
        conflict(r.form(&rev(&del), &rev(&modi)).unwrap()),
        ["del.txt"]
    );
    let r1 = repo.branch_with("unit/r1", "main", &[], &[("old.txt", "new.txt")]);
    let r2 = repo.branch_with("unit/r2", "main", &[], &[("old.txt", "other-name.txt")]);
    assert_eq!(
        conflict(r.form(&rev(&r1), &rev(&r2)).unwrap()),
        ["new.txt", "old.txt", "other-name.txt"]
    );
    let x = repo.branch("unit/x", "main", &[("added.txt", Some("x\n"))]);
    let y = repo.branch("unit/y", "main", &[("added.txt", Some("y\n"))]);
    assert_eq!(conflict(r.form(&rev(&x), &rev(&y)).unwrap()), ["added.txt"]);

    // Unrelated histories are an error, not a conflict.
    repo.git(&["switch", "-q", "--orphan", "orphan"]);
    repo.write("lonely", "1\n");
    repo.git(&["add", "lonely"]);
    repo.git(&["commit", "-q", "-m", "orphan"]);
    let orphan = repo.rev("HEAD");
    repo.git(&["switch", "-q", "--detach", "main"]);
    assert!(r.form(&rev(&onto), &rev(&orphan)).is_err());

    // A landing's trailers, as sluice writes them, are git's trailers.
    let message = "Land #12: unit/u\n\nSluice-Submission: 12\nSluice-From: agent (unit/u)\n\
                   Sluice-Tested: CAND\nSluice-Result: passed (2 run, 0 replayed)\n"
        .replace("CAND", candidate.as_str());
    let landed = r
        .commit(
            "bolt/x",
            &LandingCommit {
                tree_of: candidate.clone(),
                parent: rev(&onto),
                head: rev(&head),
                message,
            },
        )
        .unwrap();
    let trailers = repo.git(&[
        "log",
        "-1",
        "--format=%(trailers:only,unfold)",
        landed.as_str(),
    ]);
    assert_eq!(
        trailers
            .lines()
            .filter(|l| l.starts_with("Sluice-"))
            .count(),
        4,
        "{trailers}"
    );

    // A landing beside the queue reads to git as passed: its
    // `Sluice-Result` is one line whose first word is `passed`, whole as
    // written, by either reading of the trailer, and it has no
    // `Sluice-Tested`.
    let sub: sluice_core::records::Submission = serde_json::from_value(serde_json::json!({
        "schema": sluice_core::records::SUBMISSION_SCHEMA, "id": 13, "branch": "bolt/x",
        "head": head, "from": { "agent": "agent", "worktree": "unit/u" },
        "submitted": "2026-11-05T10:00:00Z", "after": [], "priority": 0,
        "attempt": 1, "state": "landing",
    }))
    .unwrap();
    let covering = CoveringVerdict {
        at: rev(&onto),
        result: "passed".into(),
        ran: 141,
        replayed: 0,
    };
    let beside = r
        .commit(
            "bolt/x",
            &LandingCommit {
                tree_of: candidate.clone(),
                parent: rev(&onto),
                head: rev(&head),
                message: sluice_core::text::beside_message(
                    sluice_core::policy::LANDING_SUBJECT,
                    "bolt/x",
                    &sub,
                    &covering,
                ),
            },
        )
        .unwrap();
    let written = format!(
        "passed (0 run, 0 replayed) beside the queue: no required check reads its changes; \
         covered by the result at {onto}, passed (141 run, 0 replayed)"
    );
    for format in [
        "--format=%(trailers:key=Sluice-Result,valueonly)",
        "--format=%(trailers:key=Sluice-Result,valueonly,separator=%x20)",
    ] {
        let result = repo.git(&["log", "-1", format, beside.as_str()]);
        assert_eq!(result.lines().count(), 1, "{format}: {result}");
        assert_eq!(result, written, "{format}");
    }
    let tested = repo.git(&[
        "log",
        "-1",
        "--format=%(trailers:key=Sluice-Tested,valueonly)",
        beside.as_str(),
    ]);
    assert_eq!(tested, "");

    // 122: the head is landed by the landing that merged it; the
    // branch's revision before it is on the landing's own line, and so
    // landed itself; a revision the line does not hold is landed by none.
    assert_eq!(
        r.landed_by(&landed, &rev(&head)).unwrap(),
        Some(landed.clone())
    );
    assert_eq!(r.landed_by(&landed, &rev(&onto)).unwrap(), Some(rev(&onto)));
    assert_eq!(r.landed_by(&rev(&onto), &rev(&head)).unwrap(), None);
}
