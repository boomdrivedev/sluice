//! The `local refs` profile against real repositories: section 1's
//! acceptance tests in `docs/plans/phase-1-integrations.md`. The
//! check-tools tier: run with `--features tools`.

#![cfg(feature = "tools")]

mod support;

use sluice::identity::Author;
use sluice::profiles::local_refs::LocalRefs;
use sluice_seams::{Branch, CoveringVerdict, Formed, LandingCommit, Rev};
use support::Repo;

fn rev(s: String) -> Rev {
    Rev::new(s)
}

fn refs(repo: &Repo) -> LocalRefs {
    LocalRefs::open(repo.dir()).expect("open")
}

fn formed(f: Formed) -> Rev {
    match f {
        Formed::Revision(r) => r,
        Formed::Conflict { paths } => panic!("unexpected conflict on {paths:?}"),
    }
}

fn conflict(f: Formed) -> Vec<String> {
    match f {
        Formed::Conflict { paths } => paths,
        Formed::Revision(r) => panic!("expected a conflict, formed {r}"),
    }
}

/// 2, 43: a clean candidate is git's merge, a commit of the two.
#[test]
fn form_clean_is_gits_merge_with_both_parents() {
    let repo = Repo::new("clean");
    let onto = repo.branch("bolt/x", "main", &[("a", Some("1"))]);
    let head = repo.branch("unit/u", "main", &[("b", Some("2"))]);
    let c = formed(
        refs(&repo)
            .form(&rev(onto.clone()), &rev(head.clone()))
            .unwrap(),
    );
    let tree = repo.git(&["merge-tree", "--write-tree", &onto, &head]);
    assert_eq!(repo.rev(&format!("{c}^{{tree}}")), tree);
    assert_eq!(
        repo.git(&["rev-parse", &format!("{c}^1"), &format!("{c}^2")]),
        format!("{onto}\n{head}")
    );
    // One combination forms one commit, whenever it is formed.
    let again = formed(refs(&repo).form(&rev(onto), &rev(head)).unwrap());
    assert_eq!(c, again);
}

/// 3, 12, 65: content, modify/delete, rename/rename and add/add.
#[test]
fn form_conflicts_name_every_path() {
    let repo = Repo::new("conflicts");
    repo.git(&["switch", "-q", "main"]);
    repo.write("plan.py", "base\n");
    repo.write("del.txt", "keep\n");
    repo.write("old.txt", "rename me\n");
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "base files"]);
    repo.git(&["switch", "-q", "--detach", "main"]);
    let r = refs(&repo);

    let a = repo.branch("unit/a", "main", &[("plan.py", Some("a\n"))]);
    let b = repo.branch("unit/b", "main", &[("plan.py", Some("b\n"))]);
    assert_eq!(conflict(r.form(&rev(a), &rev(b)).unwrap()), vec!["plan.py"]);

    let del = repo.branch("unit/del", "main", &[("del.txt", None)]);
    let modi = repo.branch("unit/mod", "main", &[("del.txt", Some("changed\n"))]);
    assert_eq!(
        conflict(r.form(&rev(del), &rev(modi)).unwrap()),
        vec!["del.txt"]
    );

    let r1 = repo.branch_with("unit/r1", "main", &[], &[("old.txt", "new.txt")]);
    let r2 = repo.branch_with("unit/r2", "main", &[], &[("old.txt", "other-name.txt")]);
    let mut paths = conflict(r.form(&rev(r1), &rev(r2)).unwrap());
    paths.sort();
    assert_eq!(paths, vec!["new.txt", "old.txt", "other-name.txt"]);

    let x = repo.branch("unit/x", "main", &[("added.txt", Some("x\n"))]);
    let y = repo.branch("unit/y", "main", &[("added.txt", Some("y\n"))]);
    assert_eq!(
        conflict(r.form(&rev(x), &rev(y)).unwrap()),
        vec!["added.txt"]
    );
}

/// 4, 10: a chain of three, the third conflicting only with the first.
#[test]
fn form_a_chain_of_three() {
    let repo = Repo::new("chain");
    let r = refs(&repo);
    let base = rev(repo.rev("main"));
    let one = repo.branch("unit/1", "main", &[("shared", Some("one\n"))]);
    let two = repo.branch("unit/2", "main", &[("other", Some("two\n"))]);
    let three = repo.branch("unit/3", "main", &[("shared", Some("three\n"))]);
    let c1 = formed(r.form(&base, &rev(one)).unwrap());
    let c2 = formed(r.form(&c1, &rev(two)).unwrap());
    assert_eq!(
        conflict(r.form(&c2, &rev(three.clone())).unwrap()),
        vec!["shared"]
    );
    // Alone on the branch it is clean: the conflict is with the first.
    formed(r.form(&base, &rev(three)).unwrap());
}

/// 5: a missing object and unrelated histories are errors, not conflicts.
#[test]
fn form_errors_are_not_conflicts() {
    let repo = Repo::new("errors");
    let r = refs(&repo);
    let main = rev(repo.rev("main"));
    let missing = rev("0123456789abcdef0123456789abcdef01234567".into());
    assert!(r.form(&main, &missing).is_err());
    repo.git(&["switch", "-q", "--orphan", "orphan"]);
    repo.write("lonely", "1\n");
    repo.git(&["add", "lonely"]);
    repo.git(&["commit", "-q", "-m", "orphan"]);
    let orphan = rev(repo.rev("HEAD"));
    assert!(r.form(&main, &orphan).is_err());
}

/// 6, 23, 44: one landing commit, its tree the tested candidate's.
#[test]
fn commit_writes_the_landing() {
    let repo = Repo::new("commit");
    let r = refs(&repo);
    let onto = rev(repo.branch("bolt/x", "main", &[("a", Some("1"))]));
    let head = rev(repo.branch("unit/u", "main", &[("b", Some("2"))]));
    let candidate = formed(r.form(&onto, &head).unwrap());
    let message = "Land #12: unit/u\n\nSluice-Submission: 12\nSluice-From: agent (unit/u)\nSluice-Tested: CAND\nSluice-Result: passed (2 run, 0 replayed)\n"
        .replace("CAND", candidate.as_str());
    let landed = r
        .commit(
            "bolt/x",
            &LandingCommit {
                tree_of: candidate.clone(),
                parent: onto.clone(),
                head: head.clone(),
                message,
            },
        )
        .unwrap();
    let raw = repo.git(&["cat-file", "-p", landed.as_str()]);
    assert!(
        raw.contains(&format!("parent {onto}\nparent {head}\n")),
        "{raw}"
    );
    assert!(raw.contains("\nauthor sluice <sluice@localhost> "), "{raw}");
    assert!(
        raw.contains("\ncommitter sluice <sluice@localhost> "),
        "{raw}"
    );
    assert_eq!(
        repo.rev(&format!("{landed}^{{tree}}")),
        repo.rev(&format!("{candidate}^{{tree}}"))
    );
    let body = repo.git(&["log", "-1", "--format=%B", landed.as_str()]);
    let out = support::git_command()
        .args(["interpret-trailers", "--parse"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut c| {
            use std::io::Write;
            c.stdin.take().unwrap().write_all(body.as_bytes())?;
            c.wait_with_output()
        })
        .unwrap();
    let trailers = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        trailers
            .lines()
            .filter(|l| l.starts_with("Sluice-"))
            .count(),
        4,
        "{trailers}"
    );
}

/// Record 0019 as amended 2026-11-18; rule core.43: a landing written as
/// an author names it as its author and committer, its tree the
/// combination's, while the combination stays sluice's.
#[test]
fn commit_as_names_its_author() {
    let repo = Repo::new("commit-as");
    let r = refs(&repo);
    let onto = rev(repo.branch("bolt/x", "main", &[("a", Some("1"))]));
    let head = rev(repo.branch("unit/u", "main", &[("b", Some("2"))]));
    let candidate = formed(r.form(&onto, &head).unwrap());
    let author = Author {
        name: "a fake".into(),
        email: "fake@identity.invalid".into(),
    };
    let landed = r
        .commit_as(
            &LandingCommit {
                tree_of: candidate.clone(),
                parent: onto.clone(),
                head: head.clone(),
                message: "Land #12: unit/u\n".into(),
            },
            &author,
        )
        .unwrap();
    let raw = repo.git(&["cat-file", "-p", landed.as_str()]);
    assert!(
        raw.contains("\nauthor a fake <fake@identity.invalid> "),
        "{raw}"
    );
    assert!(
        raw.contains("\ncommitter a fake <fake@identity.invalid> "),
        "{raw}"
    );
    assert!(
        raw.contains(&format!("parent {onto}\nparent {head}\n")),
        "{raw}"
    );
    assert_eq!(
        repo.rev(&format!("{landed}^{{tree}}")),
        repo.rev(&format!("{candidate}^{{tree}}"))
    );
    let formed_raw = repo.git(&["cat-file", "-p", candidate.as_str()]);
    assert!(
        formed_raw.contains("\nauthor sluice <sluice@localhost> 0 +0000\n"),
        "{formed_raw}"
    );
}

/// 23, 140; record 0083; rule core.39: a landing beside committed as
/// sluice writes it reads to git as passed: its `Sluice-Result` is one
/// line whose first word is `passed`, whole as written, by either reading
/// of the trailer, and it has no `Sluice-Tested`.
#[test]
fn a_landing_beside_reads_as_passed_to_git() {
    let repo = Repo::new("beside");
    let r = refs(&repo);
    let onto = rev(repo.branch("bolt/x", "main", &[("a", Some("1"))]));
    let head = rev(repo.branch("unit/d", "main", &[("docs/guide.md", Some("guide"))]));
    let candidate = formed(r.form(&onto, &head).unwrap());
    let sub: sluice_core::records::Submission = serde_json::from_value(serde_json::json!({
        "schema": sluice_core::records::SUBMISSION_SCHEMA, "id": 13, "branch": "bolt/x",
        "head": head.as_str(), "from": { "agent": "agent", "worktree": "unit/d" },
        "submitted": "2026-11-05T10:00:00Z", "after": [], "priority": 0,
        "attempt": 1, "state": "landing",
    }))
    .unwrap();
    let covering = CoveringVerdict {
        at: onto.clone(),
        result: "passed".into(),
        ran: 141,
        replayed: 0,
    };
    let message = sluice_core::text::beside_message(
        sluice_core::policy::LANDING_SUBJECT,
        "bolt/x",
        &sub,
        &covering,
    );
    let landed = r
        .commit(
            "bolt/x",
            &LandingCommit {
                tree_of: candidate,
                parent: onto.clone(),
                head,
                message,
            },
        )
        .unwrap();
    let written = format!(
        "passed (0 run, 0 replayed) beside the queue: no required check reads its changes; \
         covered by the result at {onto}, passed (141 run, 0 replayed)"
    );
    assert_eq!(onto.as_str().len(), 40);
    for format in [
        "--format=%(trailers:key=Sluice-Result,valueonly)",
        "--format=%(trailers:key=Sluice-Result,valueonly,separator=%x20)",
    ] {
        let result = repo.git(&["log", "-1", format, landed.as_str()]);
        assert_eq!(result.lines().count(), 1, "{format}: {result}");
        assert_eq!(result.split_whitespace().next(), Some("passed"), "{format}");
        assert_eq!(result, written, "{format}");
    }
    let tested = repo.git(&[
        "log",
        "-1",
        "--format=%(trailers:key=Sluice-Tested,valueonly)",
        landed.as_str(),
    ]);
    assert_eq!(tested, "");
}

/// The common directory is the same from a linked worktree.
#[test]
fn the_common_dir_is_one_from_every_worktree() {
    let repo = Repo::new("common");
    let linked = repo.dir().with_extension("linked");
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "--detach",
        linked.to_str().unwrap(),
        "main",
    ]);
    let from_main = refs(&repo).common_dir().unwrap();
    let from_linked = LocalRefs::open(&linked).unwrap().common_dir().unwrap();
    assert_eq!(from_main, from_linked);
    assert_eq!(from_main, repo.dir().join(".git"));
    let _ = std::fs::remove_dir_all(&linked);
}

/// 129: in a bare repository with worktrees, the default branch is the
/// bare repository's HEAD from every worktree, whatever each has checked
/// out, and the branches are the repository's.
#[test]
fn a_bare_repositorys_default_branch_is_its_own_heads() {
    let repo = Repo::new("bare-src");
    repo.branch("bolt/x", "main", &[("a", Some("1"))]);
    repo.git(&["switch", "-q", "main"]);
    let bare = support::Scratch::new("bare.git");
    repo.git(&["clone", "-q", "--bare", ".", bare.path().to_str().unwrap()]);
    let wt = bare.path().join("bolt");
    let git = |args: &[&str]| {
        let mut a = vec!["--git-dir", bare.path().to_str().unwrap()];
        a.extend(args);
        repo.git(&a)
    };
    git(&["worktree", "add", "-q", wt.to_str().unwrap(), "bolt/x"]);
    let r = LocalRefs::open(&wt).unwrap();
    let named = git(&["symbolic-ref", "--short", "-q", "HEAD"]);
    assert_eq!(named, "main");
    assert_eq!(r.default_branch().unwrap().as_deref(), Some("main"));
    let mut listed: Vec<String> = git(&["for-each-ref", "--format=%(refname:short)", "refs/heads"])
        .lines()
        .map(str::to_string)
        .collect();
    listed.sort();
    let mut read = r.branch_names().unwrap();
    read.sort();
    assert_eq!(read, listed);
}
