//! See the module's line in `main.rs`. Each test needs git on the path,
//! so the module is in the check-tools tier. What sluice decides over
//! these seams is proven by units over their fakes; these tests check
//! the real tools' side.

#![cfg(feature = "tools")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use sluice::profiles::github::request_refs::{GitRefs, RequestRefs as _};
use sluice::profiles::local_refs::LocalRefs;
use sluice::profiles::places::{GitWorktrees, Listed, Worktrees};
use sluice::profiles::worktrunk::Worktrunk;
use sluice_core::machine::landing::signed::{Names, Trailers};
use sluice_seams::{Branch, CheckedOut, CoveringVerdict, Driver as _, Formed, LandingCommit, Rev};

use crate::support::{self, Repo};
use weir_resident::kit::Kit;

/// What a command printed, its output then its errors.
fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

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

/// A branch's reflog in a real repository names each head that it held: the
/// one it has, one amended away, and none that it never stood at, as a
/// colleague's commit fetched here is. A branch with no reflog, and none of
/// that name, held nothing.
#[test]
fn a_branch_held_the_heads_its_reflog_names() {
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "held-by-branch");
        let first = repo.branch("unit/u", "main", &[("a", Some("1"))]);
        let theirs = repo.branch("unit/theirs", "unit/u", &[("b", Some("2"))]);
        repo.git(&["checkout", "-q", "unit/u"]);
        repo.git(&["commit", "-q", "--amend", "-m", "Amended"]);
        let amended = repo.rev("unit/u");
        assert_ne!(first, amended);
        let refs = GitRefs::new(
            repo.dir(),
            None,
            std::sync::Arc::new(sluice::retry::Policy::command()),
            repo.programs().clone(),
        );
        let held = |branch: &str, r: &str| refs.held_by_branch(branch, &rev(r)).unwrap();
        assert!(held("unit/u", &first), "amended away");
        assert!(held("unit/u", &amended));
        assert!(!held("unit/u", &theirs), "another's");
        assert!(!held("unit/none", &first), "no such branch");
        repo.git(&["update-ref", "refs/heads/unit/quiet", &first]);
        let _ = std::fs::remove_file(repo.dir().join(".git/logs/refs/heads/unit/quiet"));
        assert!(!held("unit/quiet", &first), "no reflog");
    });
}

/// `a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`:
/// git reads each signed result that a landing commit names as one trailer of
/// one line, sorted by check and then system, whatever the subject says; and
/// what git holds reads back as what was named.
#[test]
fn a_landings_signed_results_are_trailers_to_git() {
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "signed-results");
        let r = LocalRefs::open(repo.dir())
            .expect("open")
            .running(repo.programs().clone());
        let onto = repo.rev("main");
        let head = repo.branch("unit/u", "main", &[("b", Some("2"))]);
        let tested = formed(r.form(&rev(&onto), &rev(&head)).unwrap());
        let of = |check: &str, system: &str, c: &str| {
            ((check.to_string(), system.to_string()), c.repeat(64))
        };
        let named = Trailers::from([
            of("cli:build", "linux-x64", "b"),
            of("cli:build", "aarch64-darwin", "a"),
            of("app:dist", "linux-x64", "c"),
        ]);
        let verdict: sluice_core::records::Candidate = serde_json::from_value(serde_json::json!({
            "id": "c1", "on": onto, "submissions": [13], "revision": tested.as_str(),
            "state": "passed", "ran": 2,
        }))
        .unwrap();
        let covering = CoveringVerdict {
            at: rev(&onto),
            result: "passed".into(),
            ran: 2,
            replayed: 0,
        };
        let values = |names: &Names, subject: &str, beside: bool| {
            let sub: sluice_core::records::Submission = serde_json::from_value(serde_json::json!({
                "schema": sluice_core::records::SUBMISSION_SCHEMA, "id": 13, "branch": "main",
                "head": head, "from": { "agent": "agent", "worktree": "unit/u" },
                "submitted": "2026-12-27T10:00:00Z", "after": [], "priority": 0,
                "attempt": 1, "state": "landing", "subject": subject,
            }))
            .unwrap();
            let at = rev(&onto);
            use sluice_core::text::{beside_message, landing_message, signed_results_of};
            let message = match beside {
                true => beside_message("{from}", "main", &sub, &covering, &at, names),
                false => landing_message("{from}", "main", &sub, &verdict, &at, names),
            };
            let landed = r
                .commit(
                    "main",
                    &LandingCommit {
                        tree_of: tested.clone(),
                        parent: rev(&onto),
                        head: rev(&head),
                        message,
                    },
                )
                .unwrap();
            let read = signed_results_of(&r.message(&landed).unwrap());
            let format = "--format=%(trailers:key=Sluice-Signed-Result,valueonly)";
            let printed = repo.git(&["log", "-1", format, landed.as_str()]);
            let lines = printed.lines().map(str::to_string);
            (lines.collect::<Vec<String>>(), read)
        };
        let posing = format!(
            "a page\n\nSluice-Signed-Result: cli:old@any sha256:{}",
            "f".repeat(64)
        );
        for beside in [false, true] {
            for subject in ["feat: a place keeps its launch", posing.as_str()] {
                let (printed, read) = values(&Names::Results(named.clone()), subject, beside);
                assert_eq!(
                    printed,
                    [
                        format!("app:dist@linux-x64 sha256:{}", "c".repeat(64)),
                        format!("cli:build@aarch64-darwin sha256:{}", "a".repeat(64)),
                        format!("cli:build@linux-x64 sha256:{}", "b".repeat(64)),
                    ]
                );
                assert_eq!(read, named);
                for (names, word) in [(Names::None, "none"), (Names::LaterEntry, "later-entry")] {
                    let (printed, read) = values(&names, subject, beside);
                    assert_eq!((printed, read), (vec![word.to_string()], Trailers::new()));
                }
            }
        }
    })
}

/// The local refs' contract with real git
/// (`sluice-forms-a-combination-with-gits-own-merge`): a clean candidate's
/// tree is `git merge-tree`'s, of both parents, and git merges onto it;
/// each kind of conflict git reports names every path; unrelated histories
/// are an error; a landing's trailers read to git as sluice writes them, a
/// landing beside the queue's as passed, each naming the one revision whose
/// gate judged it, whatever words the submit holds, and no line of a subject
/// as one of them; and the commit that landed a head
/// is read from git's walk of the branch's line.
#[test]
fn the_local_refs_against_real_git() {
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "local-refs");
        repo.git(&["switch", "-q", "main"]);
        repo.write("plan.py", "base\n");
        repo.write("del.txt", "keep\n");
        repo.write("old.txt", "rename me\n");
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "base files"]);
        repo.git(&["switch", "-q", "--detach", "main"]);
        let r = LocalRefs::open(repo.dir())
            .expect("open")
            .running(repo.programs().clone());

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
        let sub: sluice_core::records::Submission = serde_json::from_value(serde_json::json!({
            "schema": sluice_core::records::SUBMISSION_SCHEMA, "id": 13, "branch": "bolt/x",
            "head": head, "from": { "agent": "agent", "worktree": "unit/u" },
            "submitted": "2026-11-05T10:00:00Z", "after": [], "priority": 0,
            "attempt": 1, "state": "landing",
        }))
        .unwrap();
        let verdict: sluice_core::records::Candidate = serde_json::from_value(serde_json::json!({
            "id": "c1", "on": onto, "submissions": [13], "revision": candidate.as_str(),
            "state": "passed", "ran": 2,
        }))
        .unwrap();
        let commit = |message: String| {
            r.commit(
                "bolt/x",
                &LandingCommit {
                    tree_of: candidate.clone(),
                    parent: rev(&onto),
                    head: rev(&head),
                    message,
                },
            )
            .unwrap()
        };
        // The `Sluice-*` trailers git reads from a commit's message.
        let sluices = |landed: &Rev| -> Vec<String> {
            let message = repo.git(&["log", "-1", "--format=%B", landed.as_str()]);
            repo.write("message", &format!("{message}\n"));
            repo.git(&["interpret-trailers", "--parse", "--no-divider", "message"])
                .lines()
                .filter(|l| l.starts_with("Sluice-"))
                .map(String::from)
                .collect()
        };
        let landed = commit(sluice_core::text::landing_message(
            sluice_core::policy::LANDING_SUBJECT,
            "bolt/x",
            &sub,
            &verdict,
            &rev(&onto),
            &Names::None,
        ));
        assert_eq!(
            sluices(&landed),
            [
                "Sluice-Submission: 13".to_string(),
                "Sluice-From: agent (unit/u)".to_string(),
                format!("Sluice-Tested: {candidate}"),
                "Sluice-Result: passed (2 run, 0 replayed)".to_string(),
                format!("Sluice-Judged-At: {onto}"),
                "Sluice-Signed-Result: none".to_string(),
            ]
        );

        // Neither a subject nor an agent's name written as the trailer reads
        // to git as one.
        let mut posing = sub.clone();
        posing.subject = Some("Sluice-Judged-At: beef".into());
        posing.from.agent = "agent\nSluice-Judged-At: beef".into();
        let posed = commit(sluice_core::text::landing_message(
            "{from}",
            "bolt/x",
            &posing,
            &verdict,
            &rev(&onto),
            &Names::None,
        ));
        assert_eq!(
            repo.git(&["log", "-1", "--format=%s", posed.as_str()]),
            "Sluice-Judged-At: beef"
        );
        let read = sluices(&posed);
        assert_eq!(read.len(), 6, "{read:?}");
        assert_eq!(
            read[1],
            "Sluice-From: agent Sluice-Judged-At: beef (unit/u)"
        );
        let judged: Vec<&String> = read
            .iter()
            .filter(|l| l.starts_with("Sluice-Judged-At:"))
            .collect();
        assert_eq!(judged, [&format!("Sluice-Judged-At: {onto}")]);

        // A landing beside the queue reads to git as passed: its
        // `Sluice-Result` is one line whose first word is `passed`, whole as
        // written, by either reading of the trailer, and it has no
        // `Sluice-Tested`.
        let covering = CoveringVerdict {
            at: rev(&onto),
            result: "passed".into(),
            ran: 141,
            replayed: 0,
        };
        let beside = commit(sluice_core::text::beside_message(
            sluice_core::policy::LANDING_SUBJECT,
            "bolt/x",
            &sub,
            &covering,
            &rev(&onto),
            &Names::None,
        ));
        let written = format!(
            "passed (0 run, 0 replayed) beside the queue: no required check reads its changes; \
             covered by the result at {onto}, passed (141 run, 0 replayed)"
        );
        assert_eq!(
            sluices(&beside),
            [
                "Sluice-Submission: 13".to_string(),
                "Sluice-From: agent (unit/u)".to_string(),
                format!("Sluice-Result: {written}"),
                format!("Sluice-Judged-At: {onto}"),
                "Sluice-Signed-Result: none".to_string(),
            ]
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

        // A subject that reads as the trailer, on its first line or after a
        // blank one, is none to git: the submission's own number alone is.
        for (subject, first) in [
            (
                "Sluice-Submission: 99",
                "chore(land): #13 Sluice-Submission: 99",
            ),
            (
                "feat: a place keeps its launch\n\nSluice-Submission: 99",
                "feat: a place keeps its launch Sluice-Submission: 99",
            ),
        ] {
            let mut named = sub.clone();
            named.subject = Some(subject.into());
            let landed = commit(sluice_core::text::landing_message(
                sluice_core::policy::LANDING_SUBJECT,
                "bolt/x",
                &named,
                &verdict,
                &rev(&onto),
                &Names::None,
            ));
            assert_eq!(
                repo.git(&["log", "-1", "--format=%s", landed.as_str()]),
                first
            );
            let number = repo.git(&[
                "log",
                "-1",
                "--format=%(trailers:key=Sluice-Submission,valueonly)",
                landed.as_str(),
            ]);
            assert_eq!(number, "13", "{subject:?}");
        }

        // The head is landed by the landing that merged it; the branch's
        // revision before it is on the landing's own line, and so landed
        // itself; a revision the line does not hold is landed by none.
        assert_eq!(
            r.landed_by(&landed, &rev(&head)).unwrap(),
            Some(landed.clone())
        );
        assert_eq!(r.landed_by(&landed, &rev(&onto)).unwrap(), Some(rev(&onto)));
        assert_eq!(r.landed_by(&rev(&onto), &rev(&head)).unwrap(), None);
    });
}

/// The worktrees git lists for the repository, by folder.
fn worktree_folders(repo: &Repo) -> Vec<PathBuf> {
    repo.git(&["worktree", "list", "--porcelain"])
        .lines()
        .filter_map(|l| l.strip_prefix("worktree ").map(PathBuf::from))
        .collect()
}

/// `git worktree add` of a worktree on a new branch `branch` at `at`.
fn add_worktree(repo: &Repo, branch: &str, at: &Path) {
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        branch,
        at.to_str().unwrap(),
        "main",
    ]);
}

/// The git worktree places' contract with real git
/// (`a-place-is-a-detached-git-worktree-with-no-hook-run`): a checkout
/// added holds exactly its revision, detached, with no hook run, and is
/// clean until something is written in it; git lists it at its revision;
/// the worktrees on a branch read with no process are git's own list; git
/// keeps a lock's reason and refuses to remove a locked checkout in its own
/// words; a checkout removed leaves nothing in git's worktrees, a prune
/// lets go of a gone folder's entry and keeps a locked one's, and no other
/// ref or worktree moves.
#[test]
fn the_git_worktree_places_against_real_git() {
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "places");
        let cand = rev(&repo.branch("cand", "main", &[("src/lib", Some("candidate\n"))]));
        repo.git(&["branch", "-D", "cand"]);
        repo.git(&["switch", "-q", "main"]);
        let at = support::folder(&kit, "places-worktrees");
        let session = at.as_path().join("session");
        add_worktree(&repo, "unit/a", &session);
        std::fs::write(session.join("work"), "uncommitted\n").unwrap();
        let gone = at.as_path().join("gone");
        add_worktree(&repo, "unit/gone", &gone);
        std::fs::remove_dir_all(&gone).unwrap();
        let held = at.as_path().join("held");
        add_worktree(&repo, "unit/held", &held);
        repo.git(&[
            "worktree",
            "lock",
            "--reason",
            "away",
            held.to_str().unwrap(),
        ]);
        std::fs::remove_dir_all(&held).unwrap();
        let common = repo.dir().join(".git");
        let hook = common.join("hooks/post-checkout");
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        std::fs::write(
            &hook,
            "#!/bin/sh\necho ran >> \"$(git rev-parse --git-common-dir)/post-checkout.log\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let others = || {
            format!(
                "{}\n{}",
                repo.git(&["for-each-ref", "--format=%(refname) %(objectname)"]),
                std::fs::read_to_string(session.join("work")).unwrap()
            )
        };
        let before = others();
        let w = GitWorktrees::new(&common, repo.programs().clone());

        // Exactly the candidate, as git made it, with no hook run in it.
        let place = at.as_path().join("place");
        w.add(&place, &cand).unwrap();
        assert_eq!(
            repo.git(&["-C", place.to_str().unwrap(), "rev-parse", "HEAD"]),
            cand.as_str()
        );
        assert_eq!(
            std::fs::read_to_string(place.join("src/lib")).unwrap(),
            "candidate\n"
        );
        assert!(!common.join("post-checkout.log").exists());
        assert!(w.clean(&place).unwrap());
        std::fs::write(place.join("debris"), "x").unwrap();
        assert!(!w.clean(&place).unwrap());
        std::fs::remove_file(place.join("debris")).unwrap();
        assert!(w.listed(&place).unwrap());
        assert_eq!(
            w.entry(&place).unwrap(),
            Some(Listed {
                head: Some(cand.clone()),
                locked: None
            })
        );

        // The worktrees on a branch, read with no process, are git's list.
        let out = repo.git_raw(&["worktree", "list", "--porcelain", "-z"]);
        assert!(out.status.success());
        let mut listed = parse_worktree_list(&out.stdout);
        for c in &mut listed {
            if let Ok(p) = std::fs::canonicalize(&c.worktree) {
                c.worktree = p;
            }
        }
        listed.sort_by(|a, b| a.worktree.cmp(&b.worktree));
        let mut read = w.checked_out().unwrap();
        read.sort_by(|a, b| a.worktree.cmp(&b.worktree));
        assert_eq!(read, listed);
        let mut branches: Vec<&str> = read.iter().map(|c| c.branch.as_str()).collect();
        branches.sort();
        assert_eq!(branches, ["main", "unit/a", "unit/held"]);

        // A lock: git lists its reason, and refuses the removal in its words.
        let reason = "a person looks at it";
        repo.git(&[
            "worktree",
            "lock",
            "--reason",
            reason,
            place.to_str().unwrap(),
        ]);
        assert_eq!(
            w.entry(&place).unwrap().unwrap().locked.as_deref(),
            Some(reason)
        );
        let refused = w.remove(&place).unwrap().unwrap_err();
        assert!(refused.contains("locked"), "{refused}");
        assert!(place.is_dir());
        w.unlock(&place).unwrap();
        assert_eq!(w.entry(&place).unwrap().unwrap().locked, None);

        // Removed, nothing of it is left in git's worktrees; a prune lets go
        // of the gone folder's entry and keeps the locked one's.
        w.remove(&place).unwrap().unwrap();
        assert!(!place.exists());
        assert!(!w.listed(&place).unwrap());
        assert_eq!(w.entry(&place).unwrap(), None);
        w.prune().unwrap();
        let folders = worktree_folders(&repo);
        assert!(!folders.contains(&gone), "{folders:?}");
        assert!(folders.contains(&held), "{folders:?}");
        assert_eq!(others(), before);
    });
}

/// A repository whose `bolt/x` is gated on one command, with the
/// settings, the state and a herdr of a folder of the kit's: the kit
/// holds the stop command of the host process its commands start, which
/// ends its runs.
struct Gated {
    repo: Repo,
    home: PathBuf,
}

impl Gated {
    fn new(kit: &Kit, name: &str) -> Gated {
        let repo = Repo::new(kit, name);
        repo.write(
            ".config/sluice.toml",
            "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
             [branches.\"bolt/*\"]\ntrust = [\"open\", \"sandbox\", \"container\"]\n",
        );
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "sluice's policy"]);
        repo.git(&["branch", "bolt/x", "main"]);
        let home = support::folder(kit, &format!("{name}-home"));
        std::fs::create_dir_all(home.join("config/sluice")).unwrap();
        std::fs::write(home.join("config/sluice/config.toml"), "[runs]\nmax = 2\n").unwrap();
        // First on the path of every command, so no round reaches the
        // host's own herdr.
        let herdr = home.join("bin/herdr");
        std::fs::create_dir_all(herdr.parent().unwrap()).unwrap();
        std::fs::write(&herdr, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&herdr, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let g = Gated { repo, home };
        let command = g.command(env!("CARGO_BIN_EXE_sluice"), g.repo.dir());
        support::stops_host(kit, &support::env_of(&command));
        g
    }

    /// A session's worktree on `unit/<name>` off `bolt/x`, with one commit
    /// of `changes`.
    fn session(&self, name: &str, changes: &[(&str, &str)]) -> PathBuf {
        let dir = self.home.join(format!("s-{name}"));
        self.repo.git(&[
            "worktree",
            "add",
            "-q",
            "-b",
            &format!("unit/{name}"),
            dir.to_str().unwrap(),
            "bolt/x",
        ]);
        for (p, c) in changes {
            std::fs::write(dir.join(p), c).unwrap();
        }
        let at = dir.to_str().unwrap();
        self.repo.git(&["-C", at, "add", "-A"]);
        self.repo.git(&["-C", at, "commit", "-q", "-m", name]);
        dir
    }

    /// `program` in `dir`, as a session runs it: isolated, with the test's
    /// settings, state and herdr, and sluice's binaries on its path, its
    /// host process passing only when asked.
    fn command(&self, program: &str, dir: &Path) -> Command {
        let bin = Path::new(env!("CARGO_BIN_EXE_sluice")).parent().unwrap();
        let path = format!(
            "{}:{}:{}",
            self.home.join("bin").display(),
            bin.display(),
            std::env::var("PATH").unwrap()
        );
        let mut c = Command::new(program);
        support::isolated(&mut c, self.repo.kit())
            .current_dir(dir)
            .env("PATH", path)
            .env("XDG_CONFIG_HOME", self.home.join("config"))
            .env("XDG_STATE_HOME", self.home.join("state"))
            .env("SLUICE_ROUND_SLEEP", "record")
            .env_remove("SLUICE_AGENT")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .stdin(Stdio::null());
        c
    }
}

/// `wt-submit`'s main path
/// (`wt-submit-is-sluice-submit-and-removes-the-worktree-on-landing`): `wt
/// submit` runs `wt-submit`, which runs `sluice submit` from the session's
/// worktree; the head lands on the branch, the submit exits 0 saying so,
/// and the landed session's worktree is removed, as `wt merge` removes it,
/// with no place sluice made left behind.
#[test]
fn wt_submit_lands_a_session() {
    support::in_kit(|kit| {
        let g = Gated::new(&kit, "wt-submit");
        let a = g.session("a", &[("a.txt", "a\n")]);
        let mut wt = g.command("wt", &a);
        wt.args(["submit", "bolt/x"]);
        let out = g.repo.programs().output("wt", wt).unwrap();
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        assert!(text(&out).contains("landed"), "{}", text(&out));
        assert_eq!(g.repo.git(&["show", "bolt/x:a.txt"]), "a");
        assert!(!a.exists(), "{}", text(&out));
        assert!(!g.repo.git(&["worktree", "list"]).contains("sluice/.places"));
    });
}

/// The worktrunk driver's contract with real git: what git answers the
/// driver in each kind of folder. A worktree on a branch is its session at
/// its head, its top level as its path, every path git status holds beyond
/// its commits; its own git directory is the worktree with no path; a
/// detached worktree is on no branch and no one's; a bare clone and a git
/// directory are the worktree on the branch their `HEAD` names, with no
/// path and nothing held, a branch with no commit yet among them, and no
/// one's while `HEAD` is on no branch
/// (`a-delivery-read-with-no-files-checked-out-reads-as-a-worktree-on-its-branch`);
/// the checkout on main holds what git status gives.
#[test]
fn the_worktrunk_driver_against_real_git() {
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "wt-driver");
        repo.git(&["switch", "-q", "main"]);
        let at = support::folder(&kit, "wt-driver-worktrees");
        // The driver reads with gix, and starts no program.
        let driver = Worktrunk::new("h", support::no_programs(&kit));
        let read = |f: &dyn Fn() -> anyhow::Result<()>| {
            sluice::caller::as_caller(Default::default(), f).unwrap();
        };

        // A session's worktree, holding work beyond its commits.
        let a = at.as_path().join("a");
        add_worktree(&repo, "unit/a", &a);
        let in_a = |args: &[&str]| {
            let mut all = vec!["-C", a.to_str().unwrap()];
            all.extend(args);
            repo.git(&all)
        };
        std::fs::write(a.join("a.txt"), "a\n").unwrap();
        std::fs::write(a.join("b.txt"), "b\n").unwrap();
        in_a(&["add", "-A"]);
        in_a(&["commit", "-q", "-m", "a"]);
        std::fs::write(a.join("a.txt"), "changed\n").unwrap();
        std::fs::write(a.join("new.txt"), "n\n").unwrap();
        read(&|| {
            let session = driver.session(a.to_str().unwrap())?;
            assert_eq!(session.head.0, repo.rev("unit/a"));
            assert!(!session.detached);
            assert_eq!(session.dirty, [" M a.txt", "?? new.txt"]);
            assert_eq!(session.from.worktree, "unit/a");
            assert_eq!(session.from.path.as_deref(), a.to_str());
            let own = in_a(&["rev-parse", "--absolute-git-dir"]);
            let me = driver.recipient(&own)?.expect("a's own");
            assert_eq!((me.worktree.as_str(), me.path.as_deref()), ("unit/a", None));
            Ok(())
        });

        // Detached: on no branch, and no one's.
        let d = at.as_path().join("d");
        add_worktree(&repo, "unit/d", &d);
        repo.git(&["-C", d.to_str().unwrap(), "switch", "-q", "--detach"]);
        read(&|| {
            assert!(driver.session(d.to_str().unwrap())?.detached);
            assert_eq!(driver.recipient(d.to_str().unwrap())?, None);
            Ok(())
        });

        // A bare clone and the repository's git directory.
        let bare = at.as_path().join("bare.git");
        repo.git(&[
            "clone",
            "-q",
            "--bare",
            repo.dir().to_str().unwrap(),
            bare.to_str().unwrap(),
        ]);
        repo.write("untracked.txt", "u\n");
        for dir in [bare.clone(), repo.dir().join(".git")] {
            read(&|| {
                let me = driver
                    .recipient(dir.to_str().unwrap())?
                    .unwrap_or_else(|| panic!("{} read as no one's", dir.display()));
                assert_eq!(
                    (me.worktree.as_str(), me.path.as_deref()),
                    ("main", None),
                    "{}",
                    dir.display()
                );
                let session = driver.session(dir.to_str().unwrap())?;
                assert!(session.dirty.is_empty(), "{:?}", session.dirty);
                assert_eq!(session.from.path, None);
                Ok(())
            });
        }
        let b = bare.to_str().unwrap();
        repo.git(&["--git-dir", b, "symbolic-ref", "HEAD", "refs/heads/nothing"]);
        read(&|| {
            let me = driver.recipient(b)?.expect("a branch with no commit");
            assert_eq!(
                (me.worktree.as_str(), me.path.as_deref()),
                ("nothing", None)
            );
            Ok(())
        });
        let tip = repo.rev("main");
        repo.git(&["--git-dir", b, "update-ref", "--no-deref", "HEAD", &tip]);
        read(&|| {
            assert_eq!(driver.recipient(b)?, None);
            Ok(())
        });

        // The checkout on main: its path, and what it holds beyond.
        read(&|| {
            let me = driver
                .recipient(repo.dir().to_str().unwrap())?
                .expect("the checkout's");
            assert_eq!(me.worktree, "main");
            assert_eq!(me.path.as_deref(), repo.dir().to_str());
            let session = driver.session(repo.dir().to_str().unwrap())?;
            assert_eq!(session.dirty, ["?? untracked.txt"]);
            Ok(())
        });
    });
}

/// A worktree's session reads as git shows it, with no git, since sluice
/// host reads a worktree, a branch, a head and a remote's address with gix:
/// a change in the index, a change in the worktree, both on one path, a
/// rename, a deletion, untracked files in a new folder, and an ignored
/// file, which the session leaves out, each as `git status --porcelain=v1
/// -z --untracked-files=all` gives it.
#[test]
fn a_worktrees_session_reads_as_git_shows_it() {
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "session-read");
        repo.git(&["switch", "-q", "main"]);
        let at = support::folder(&kit, "session-read-worktrees");
        let a = at.as_path().join("a");
        add_worktree(&repo, "unit/a", &a);
        let in_a = |args: &[&str]| {
            let mut all = vec!["-C", a.to_str().unwrap()];
            all.extend(args);
            repo.git(&all)
        };
        let write = |path: &str, text: &str| {
            let p = a.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        write(".gitignore", "*.log\n");
        for f in ["index.txt", "work.txt", "both.txt", "gone.txt"] {
            write(f, &format!("{f}\n"));
        }
        write(
            "old.txt",
            "a file long enough that git takes its move for a rename\n",
        );
        in_a(&["add", "-A"]);
        in_a(&["commit", "-q", "-m", "files"]);
        write("index.txt", "staged\n");
        in_a(&["add", "index.txt"]);
        write("work.txt", "changed\n");
        write("both.txt", "staged\n");
        in_a(&["add", "both.txt"]);
        write("both.txt", "and changed\n");
        in_a(&["mv", "old.txt", "new.txt"]);
        std::fs::remove_file(a.join("gone.txt")).unwrap();
        write("fresh/one.txt", "1\n");
        write("fresh/two.txt", "2\n");
        write("run.log", "ignored\n");

        let status = repo.programs().output("git", {
            let mut git = support::git_command(&kit);
            git.current_dir(&a)
                .args(["status", "--porcelain=v1", "-z", "--untracked-files=all"]);
            git
        });
        let shown = sluice::profiles::worktrunk::dirty(&status.unwrap().stdout);
        let driver = Worktrunk::new("h", support::no_programs(&kit));
        let session =
            sluice::caller::as_caller(Default::default(), || driver.session(a.to_str().unwrap()))
                .unwrap();
        assert_eq!(session.dirty, shown);
        assert_eq!(
            session.dirty,
            [
                "MM both.txt",
                " D gone.txt",
                "M  index.txt",
                "R  new.txt <- old.txt",
                " M work.txt",
                "?? fresh/one.txt",
                "?? fresh/two.txt",
            ]
        );
        assert_eq!(session.head.0, repo.rev("unit/a"));
        assert_eq!(session.from.worktree, "unit/a");
        assert_eq!(session.from.path.as_deref(), a.to_str());
    });
}

/// A worktree's top and a revision named in a folder read with gix, as git
/// answers them, with no git: the top from a folder deep in a linked
/// worktree and from the checkout on main, none in a bare repository, a git
/// folder or a folder in no repository; a branch, an annotated tag peeled
/// to its commit, a short commit and `HEAD` in a linked worktree each read
/// as git verifies it, and a name of no commit or of a tree reads as none.
#[test]
fn a_worktrees_top_and_a_revision_read_with_no_git() {
    use sluice::profiles::{revision_in, worktree_top};
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "top-and-revision");
        repo.git(&["switch", "-q", "main"]);
        let at = support::folder(&kit, "top-and-revision-worktrees");
        let a = at.as_path().join("a");
        add_worktree(&repo, "unit/a", &a);
        std::fs::create_dir_all(a.join("deep/er")).unwrap();
        std::fs::write(a.join("a.txt"), "a\n").unwrap();
        repo.git(&["-C", a.to_str().unwrap(), "add", "-A"]);
        repo.git(&["-C", a.to_str().unwrap(), "commit", "-q", "-m", "a"]);
        let git_top =
            |dir: &Path| repo.git(&["-C", dir.to_str().unwrap(), "rev-parse", "--show-toplevel"]);

        let deep = a.join("deep/er");
        assert_eq!(worktree_top(&deep), Some(git_top(&deep)));
        assert_eq!(worktree_top(repo.dir()), Some(git_top(repo.dir())));
        let bare = at.as_path().join("bare.git");
        repo.git(&[
            "clone",
            "-q",
            "--bare",
            repo.dir().to_str().unwrap(),
            bare.to_str().unwrap(),
        ]);
        assert_eq!(worktree_top(&bare), None);
        assert_eq!(worktree_top(&repo.dir().join(".git")), None);
        let nowhere = support::folder(&kit, "in-no-repository");
        std::fs::create_dir_all(&nowhere).unwrap();
        assert_eq!(worktree_top(&nowhere), None);

        repo.git(&["tag", "-a", "-m", "a tag", "v1", "main"]);
        let main = repo.rev("main");
        assert_eq!(
            revision_in(repo.dir(), "main").as_deref(),
            Some(main.as_str())
        );
        assert_eq!(
            revision_in(repo.dir(), "v1").as_deref(),
            Some(main.as_str())
        );
        assert_eq!(
            revision_in(&deep, &main[..12]).as_deref(),
            Some(main.as_str())
        );
        assert_eq!(revision_in(&deep, "HEAD"), Some(repo.rev("unit/a")));
        assert_eq!(revision_in(repo.dir(), "nowhere"), None);
        let tree = repo.rev("main^{tree}");
        assert_eq!(revision_in(repo.dir(), &tree), None);
        assert_eq!(revision_in(&nowhere, "main"), None);
    });
}

/// A repository's hooks folder is found with gix where git finds it, with
/// no git: with `core.hooksPath` unset, the common folder's `hooks`, from
/// the checkout and from a linked worktree; set outside the worktrees, that
/// folder; set inside one, a tracked folder that sluice will not write,
/// naming the worktree.
#[test]
fn a_hooks_folder_is_found_as_git_finds_it() {
    use sluice::protect::hooks_of;
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "hooks-folder");
        repo.git(&["switch", "-q", "main"]);
        let at = support::folder(&kit, "hooks-folder-worktrees");
        let a = at.as_path().join("a");
        add_worktree(&repo, "unit/a", &a);
        let git_hooks = |dir: &Path| {
            PathBuf::from(repo.git(&[
                "-C",
                dir.to_str().unwrap(),
                "rev-parse",
                "--path-format=absolute",
                "--git-path",
                "hooks",
            ]))
        };

        for dir in [repo.dir(), a.as_path()] {
            assert_eq!(hooks_of(dir).unwrap(), git_hooks(dir), "{}", dir.display());
        }

        let outside = support::folder(&kit, "hooks-folder-shared");
        std::fs::create_dir_all(&outside).unwrap();
        let outside = outside.canonicalize().unwrap();
        repo.git(&["config", "core.hooksPath", outside.to_str().unwrap()]);
        for dir in [repo.dir(), a.as_path()] {
            assert_eq!(hooks_of(dir).unwrap(), outside, "{}", dir.display());
            assert_eq!(hooks_of(dir).unwrap(), git_hooks(dir), "{}", dir.display());
        }

        let inside = a.join(".githooks");
        repo.git(&["config", "core.hooksPath", inside.to_str().unwrap()]);
        assert_eq!(git_hooks(repo.dir()), inside);
        let refused = format!("{:#}", hooks_of(repo.dir()).unwrap_err());
        assert!(
            refused.starts_with(&format!(
                "core.hooksPath is {}, inside the worktree {}: sluice will not write a tracked hook",
                inside.display(),
                a.display()
            )),
            "{refused}"
        );
    });
}

/// A place's entry, its revision and its lock, and whether a place is
/// clean with ignored files counted, read with gix as git shows them, with
/// no git: the main worktree, a detached place, a place locked with a
/// reason and one locked with none, and a gone folder matched by its
/// spelling, each as `git worktree list --porcelain -z` lists it; a place
/// clean as made, and not clean with a changed file, an untracked one or
/// an ignored one.
#[test]
fn a_places_entry_and_cleanness_read_as_git_shows_them() {
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "place-entries");
        repo.write(".gitignore", "*.log\n");
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "ignore logs"]);
        let main = repo.rev("main");
        let at = support::folder(&kit, "place-entries-worktrees");
        let add = |name: &str| {
            let place = at.as_path().join(name);
            repo.git(&[
                "worktree",
                "add",
                "-q",
                "--detach",
                place.to_str().unwrap(),
                "main",
            ]);
            place
        };
        let place = add("place");
        let held = add("held");
        repo.git(&[
            "worktree",
            "lock",
            "--reason",
            "away for now",
            held.to_str().unwrap(),
        ]);
        let bare_lock = add("bare-lock");
        repo.git(&["worktree", "lock", bare_lock.to_str().unwrap()]);
        let gone = add("gone");
        std::fs::remove_dir_all(&gone).unwrap();

        // git's own list, by each folder's spelling.
        let out = repo.git_raw(&["worktree", "list", "--porcelain", "-z"]);
        assert!(out.status.success());
        let mut git: Vec<(PathBuf, Listed)> = Vec::new();
        for entry in out
            .stdout
            .split(|b| *b == 0)
            .collect::<Vec<_>>()
            .split(|f| f.is_empty())
        {
            let mut listed = Listed {
                head: None,
                locked: None,
            };
            let mut path = None;
            for f in entry {
                let f = String::from_utf8_lossy(f);
                if let Some(p) = f.strip_prefix("worktree ") {
                    path = Some(PathBuf::from(p));
                } else if let Some(h) = f.strip_prefix("HEAD ") {
                    listed.head = Some(rev(h));
                } else if f == "locked" {
                    listed.locked = Some(String::new());
                } else if let Some(why) = f.strip_prefix("locked ") {
                    listed.locked = Some(why.to_string());
                }
            }
            git.extend(path.map(|p| (p, listed)));
        }
        assert_eq!(git.len(), 5, "{git:?}");

        let w = GitWorktrees::new(&repo.dir().join(".git"), support::no_programs(&kit));
        for (path, listed) in &git {
            assert_eq!(
                w.entry(path).unwrap().as_ref(),
                Some(listed),
                "{}",
                path.display()
            );
        }
        assert_eq!(
            w.entry(&held).unwrap(),
            Some(Listed {
                head: Some(rev(&main)),
                locked: Some("away for now".into())
            })
        );
        assert_eq!(
            w.entry(&bare_lock).unwrap().unwrap().locked.as_deref(),
            Some("")
        );
        assert_eq!(w.entry(&gone).unwrap().unwrap().head, Some(rev(&main)));
        assert_eq!(w.entry(&at.as_path().join("never")).unwrap(), None);

        assert!(w.clean(&place).unwrap());
        for (file, text) in [
            ("README", "changed\n"),
            ("new.txt", "untracked\n"),
            ("run.log", "ignored\n"),
        ] {
            let before = std::fs::read(place.join(file)).ok();
            std::fs::write(place.join(file), text).unwrap();
            assert!(!w.clean(&place).unwrap(), "{file}");
            match before {
                Some(b) => std::fs::write(place.join(file), b).unwrap(),
                None => std::fs::remove_file(place.join(file)).unwrap(),
            }
            assert!(w.clean(&place).unwrap(), "{file} put back");
        }
        assert!(!w.clean(&gone).unwrap());
    });
}

/// The commit that landed a revision is found by a first-parent walk with
/// gix, as git's `rev-list --first-parent --ancestry-path` names it, with
/// no git: the repository is opened with no child call, so a git started
/// fails the read. A head landed by a merge is landed by that merge, with
/// later commits on the line; a revision landed by a fast-forward is on
/// the line, and so landed itself; a revision the line does not hold is
/// landed by none.
#[test]
fn the_commit_that_landed_a_revision_is_found_with_no_git() {
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "landed-by");
        repo.git(&["switch", "-q", "main"]);
        let head = repo.branch("unit/a", "main", &[("a", Some("1"))]);
        repo.git(&["switch", "-q", "main"]);
        repo.write("m", "main moves\n");
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "main moves"]);
        repo.git(&["merge", "-q", "--no-ff", "-m", "land a", "unit/a"]);
        let merge = repo.rev("main");
        let quick = repo.branch("unit/b", "main", &[("b", Some("2"))]);
        repo.git(&["switch", "-q", "main"]);
        repo.git(&["merge", "-q", "--ff-only", "unit/b"]);
        repo.write("later", "after both\n");
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "later"]);
        let tip = repo.rev("main");
        let elsewhere = repo.branch("unit/c", &merge, &[("c", Some("3"))]);

        // What git's walk names: the last of the line, or the revision
        // where that commit's first parent is the revision.
        let git_landed = |of: &str| {
            let line = repo.git(&[
                "rev-list",
                "--first-parent",
                "--ancestry-path",
                &format!("{of}..{tip}"),
            ]);
            match line.lines().last() {
                None => of.to_string(),
                Some(oldest) if repo.rev(&format!("{oldest}^1")) == of => of.to_string(),
                Some(oldest) => oldest.to_string(),
            }
        };
        let r = LocalRefs::open(repo.dir()).expect("open");
        assert_eq!(
            r.landed_by(&rev(&tip), &rev(&head)).unwrap(),
            Some(rev(&merge))
        );
        assert_eq!(git_landed(&head), merge);
        assert_eq!(
            r.landed_by(&rev(&tip), &rev(&quick)).unwrap(),
            Some(rev(&quick))
        );
        assert_eq!(git_landed(&quick), quick);
        assert_eq!(
            r.landed_by(&rev(&tip), &rev(&tip)).unwrap(),
            Some(rev(&tip))
        );
        assert_eq!(r.landed_by(&rev(&tip), &rev(&elsewhere)).unwrap(), None);
    });
}

/// Each test's git reaches only the remotes the test makes
/// (`a-host-fetches-only-for-an-act-even-under-load@19964faff924`): a
/// repository in the kit's folder, by its path or by `file://`; and git
/// refuses every other remote before it reaches it, by the transport the
/// fence allows none of: GitHub by https and by ssh, an http address off
/// the loopback, this checkout, a repository outside the kit's folder, by
/// its path or by `file://`, and any path that climbs with `..`, the
/// test's own `origin` among them, since git cannot tell one that stays in
/// the folder.
/// sluice's own call to a remote, made in the test's process through the
/// kit's programs, is refused alike.
#[test]
fn a_tests_git_reaches_only_the_remotes_the_test_makes() {
    use sluice::profiles::pushed_refs::{Call, Git, Reach, Transport as _};
    use sluice::profiles::repository_address::{Does, Way};
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "fenced");
        let origin = repo.bare_origin();
        for remote in [
            origin.display().to_string(),
            format!("file://{}", origin.display()),
        ] {
            let out = repo.git_raw(&["ls-remote", &remote]);
            assert!(out.status.success(), "{remote}: {}", text(&out));
            assert!(!out.stdout.is_empty(), "{remote}: {}", text(&out));
        }

        let checkout = std::fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .expect("this checkout");
        let checkout = checkout.display();
        for (remote, transport) in [
            (
                "https://github.com/boomdrivedev/sluice".to_string(),
                "https",
            ),
            ("git@github.com:boomdrivedev/sluice".to_string(), "ssh"),
            ("http://example.invalid/r.git".to_string(), "fenced"),
            (checkout.to_string(), "fenced"),
            (format!("file://{checkout}"), "fenced"),
            ("../fenced-origin.git".to_string(), "fenced"),
        ] {
            let out = repo.git_raw(&["ls-remote", &remote]);
            assert!(!out.status.success(), "{remote} was reached");
            let refused = format!("transport '{transport}' not allowed");
            assert!(text(&out).contains(&refused), "{remote}: {}", text(&out));
        }

        let git_dir = repo.dir().join(".git");
        let github = "https://github.com/boomdrivedev/sluice";
        let git = Git(repo.programs().clone());
        let settings = git.settings(&git_dir).unwrap();
        let way = Way::of(&settings, "origin", Does::Fetch, Some(github)).unwrap();
        let reach = Reach {
            git_dir: &git_dir,
            common_dir: &git_dir,
            remote: github,
            way: &way,
            speaker: None,
            held: None,
            limit: std::time::Duration::from_secs(60),
        };
        let tried = git.call(&reach, &Call::Head).unwrap();
        assert!(!tried.out.status.success(), "sluice's call was reached");
        let said = String::from_utf8_lossy(&tried.out.stderr);
        assert!(said.contains("transport 'https' not allowed"), "{said}");
    });
}

/// Where git reaches a remote, by each setting that sends a fetch or a push
/// elsewhere, worked out from the settings: as `git remote get-url`
/// answers for a fetch and, with `--push --all`, for a push. A prefix is found
/// in the text as it is written, the longest one is taken and the first of
/// equal ones, `pushInsteadOf` is for a remote with no `pushurl`, and an empty
/// address clears those before it.
#[test]
fn a_remote_is_reached_where_git_says() {
    use sluice::profiles::pushed_refs::{Git, Transport as _};
    use sluice::profiles::repository_address::{Does, Way};
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "remote-reached");
        let git_dir = repo.dir().join(".git");
        let config = git_dir.join("config");
        let own = std::fs::read_to_string(&config).unwrap();
        let origin = "[remote \"origin\"]\n\turl = https://Forge.test/acme/shop\n";
        for rules in [
            "",
            "[url \"git@forge.test:\"]\n\tinsteadOf = https://Forge.test/\n",
            "[url \"git@forge.test:\"]\n\tinsteadOf = https://forge.test/\n",
            "[url \"a:\"]\n\tinsteadOf = https://\n[url \"b:\"]\n\tinsteadOf = https://Forge.test/\n",
            "[url \"a:\"]\n\tinsteadOf = https://\n[url \"b:\"]\n\tinsteadOf = https://\n",
            "[url \"a:\"]\n\tinsteadOf = x\n[url \"b:\"]\n\tinsteadOf = https://\n\
             [url \"a:\"]\n\tinsteadOf = https://\n",
            "[url \"p:\"]\n\tpushInsteadOf = https://\n[url \"i:\"]\n\tinsteadOf = https://\n",
            "[url \"p:\"]\n\tpushInsteadOf = https://\n[url \"i:\"]\n\tinsteadOf = https://\n\
             [remote \"origin\"]\n\tpushurl = https://Forge.test/acme/site\n",
            "[remote \"origin\"]\n\turl = ssh://forge.test/acme/site\n",
            "[remote \"origin\"]\n\turl = ssh://forge.test/acme/site\n\
             [url \"p:\"]\n\tpushInsteadOf = https://\n",
        ] {
            std::fs::write(&config, format!("{own}{origin}{rules}")).unwrap();
            let settings = Git(repo.programs().clone()).settings(&git_dir).unwrap();
            let way = |does| Way::of(&settings, "origin", does, None).unwrap();
            let fetch = repo.git(&["remote", "get-url", "origin"]);
            assert_eq!(way(Does::Fetch).url(), fetch, "{rules}");
            let push = repo.git(&["remote", "get-url", "--push", "--all", "origin"]);
            assert_eq!(way(Does::Push).urls(), push.lines().collect::<Vec<_>>(), "{rules}");
        }
    });
}

/// A child call whose every child has `env` beside its own.
struct With {
    run: weir_resident::children::Direct,
    env: Vec<(String, String)>,
}

impl weir_resident::children::Run for With {
    fn output(
        &self,
        mut call: weir_resident::children::Call,
        halt: &weir_resident::children::Halt,
    ) -> std::io::Result<weir_resident::children::Ended> {
        call.command_mut().envs(self.env.iter().cloned());
        self.run.output(call, halt)
    }
}

/// A rewrite moves a call wherever git reads it: in the repository's own
/// settings, in the user's, and in git's environment. The way is worked out
/// once, and git goes there: a rule written after it, one for the very address
/// that it goes to among them, moves neither a fetch nor a push.
#[test]
fn a_call_goes_where_its_way_was_worked_out_whatever_is_set_after() {
    use sluice::profiles::pushed_refs::{Call, Git, Reach, Transport as _};
    use sluice::profiles::repository_address::Way;
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "one-way");
        let shop = repo.bare_origin();
        let site = support::folder(&kit, "one-way-site.git");
        repo.git(&["clone", "-q", "--bare", ".", site.to_str().unwrap()]);
        for (bare, branch) in [(&shop, "shop"), (&site, "site")] {
            repo.git(&[
                "push",
                "-q",
                bare.to_str().unwrap(),
                &format!("main:{branch}"),
            ]);
        }
        let at = "https://github.com/acme/shop";
        repo.git(&["remote", "set-url", "origin", at]);
        let git_dir = repo.dir().join(".git");
        let config = git_dir.join("config");
        let own = std::fs::read_to_string(&config).unwrap();
        let rule =
            |to: &Path, from: &str| format!("[url \"{}\"]\n\tinsteadOf = {from}\n", to.display());
        let kits = support::isolation::test_git_config(&kit);
        let global = kit.state().join("one-way.gitconfig");
        let main = repo.rev("main");
        for place in ["the repository", "the user", "the environment"] {
            let of = |here: &str| {
                if here == place {
                    rule(&site, at)
                } else {
                    String::new()
                }
            };
            std::fs::write(&config, format!("{own}{}", of("the repository"))).unwrap();
            let users = format!("[include]\n\tpath = {}\n{}", kits.display(), of("the user"));
            std::fs::write(&global, users).unwrap();
            let mut env = vec![
                ("GIT_CONFIG_GLOBAL".into(), global.display().to_string()),
                ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
            ];
            if place == "the environment" {
                let given = format!("'url.{}.insteadOf'='{at}'", site.display());
                env.push(("GIT_CONFIG_PARAMETERS".into(), given));
            }
            let git = Git(sluice::programs::Programs::new(
                std::sync::Arc::new(With {
                    run: weir_resident::children::Direct::new(kit.state()).unwrap(),
                    env,
                }),
                None,
                std::sync::Arc::new(sluice::runs::DirectSupervisors::new(kit.state())),
            ));
            let settings = git.settings(&git_dir).unwrap();
            let fetch = Call::Fetch {
                refspecs: &["+refs/heads/*:refs/fetched/*"],
                prune: true,
            };
            let refspec = format!("+{main}:refs/heads/pushed");
            let push = Call::Push {
                refspec: &refspec,
                lease: None,
            };
            let ways = [fetch, push].map(|call| {
                (
                    call,
                    Way::of(&settings, "origin", call.does(), None).unwrap(),
                )
            });
            // Each address now leads to the shop, the one worked out too.
            let after = [at.to_string(), site.display().to_string()].map(|from| rule(&shop, &from));
            std::fs::write(&config, format!("{own}{}", after.concat())).unwrap();
            for (call, way) in &ways {
                assert_eq!(way.url(), site.to_str().unwrap(), "{place}");
                let reach = Reach {
                    git_dir: &git_dir,
                    common_dir: &git_dir,
                    remote: "origin",
                    way,
                    speaker: None,
                    held: None,
                    limit: std::time::Duration::from_secs(60),
                };
                let tried = git.call(&reach, call).unwrap();
                assert!(tried.out.status.success(), "{place}: {}", text(&tried.out));
            }
            repo.git(&["rev-parse", "--verify", "-q", "refs/fetched/site"]);
            let shops = repo.git_raw(&["rev-parse", "--verify", "-q", "refs/fetched/shop"]);
            assert!(!shops.status.success(), "{place}: the shop was fetched");
            let has = |bare: &Path| bare.join("refs/heads/pushed").exists();
            assert!(
                has(&site) && !has(&shop),
                "{place}: the push went elsewhere"
            );
            std::fs::remove_file(site.join("refs/heads/pushed")).unwrap();
        }
    });
}

/// The host of an SSH address is what the ssh that git runs says, by the
/// settings that it reads, `core.sshCommand`'s among them: a name of the
/// user's is its `HostName`, with GitHub's host for SSH on HTTPS's port as
/// GitHub. One whose `HostName` is an IP address is refused, and so is an IP
/// address in the remote itself. Where that ssh is not there, the refusal names
/// the host.
#[test]
fn an_ssh_alias_is_read_as_ssh_reads_it() {
    use sluice::profiles::pushed_refs::{Git, Transport as _};
    use sluice::profiles::repository_address::{Does, SshHost, Way};
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "ssh-alias");
        let hosts = kit.state().join("ssh-alias.config");
        std::fs::write(
            &hosts,
            "Host gh-work\n\tHostName github.com\n\
             Host gh-443\n\tHostName ssh.github.com\n\tPort 443\n\
             Host other\n\tHostName forge.test\n\tPort 7999\n\
             Host tunnel\n\tHostName 127.0.0.1\n\tPort 2222\n",
        )
        .unwrap();
        let git = Git(repo.programs().clone());
        let git_dir = repo.dir().join(".git");
        let address = |command: &str, url: &str| {
            repo.git(&["config", "core.sshCommand", command]);
            repo.git(&["config", "remote.origin.url", url]);
            let settings = git.settings(&git_dir).unwrap();
            let way = Way::of(&settings, "origin", Does::Fetch, None).unwrap();
            let ssh = |host: &SshHost| git.ssh(&settings, host);
            let address = way.repository(&ssh);
            address
                .map(|at| at.unwrap().to_string())
                .map_err(|e| format!("{e:#}"))
        };
        let ssh = format!("ssh -F '{}'", hosts.display());
        for (url, is) in [
            ("git@gh-work:acme/shop.git", "https://github.com/acme/shop"),
            ("ssh://git@gh-443/acme/shop", "https://github.com/acme/shop"),
            ("git@github.com:acme/shop", "https://github.com/acme/shop"),
            ("git@other:acme/shop", "https://forge.test:7999/acme/shop"),
            (
                "ssh://git@other:22/acme/shop",
                "https://forge.test/acme/shop",
            ),
        ] {
            assert_eq!(address(&ssh, url).as_deref(), Ok(is), "{url}");
        }
        let said = address(&ssh, "git@tunnel:acme/shop").unwrap_err();
        assert!(said.contains("`tunnel` is `127.0.0.1`"), "{said}");
        for (url, host) in [
            ("git@10.0.0.5:acme/shop", "10.0.0.5"),
            ("ssh://git@[::1]:2222/acme/shop", "::1"),
        ] {
            let said = address(&ssh, url).unwrap_err();
            assert!(said.contains(&format!("is at `{host}`")), "{said}");
        }
        let said = address("/nowhere/ssh", "git@gh-work:acme/shop").unwrap_err();
        assert!(said.contains("which host `gh-work` is"), "{said}");
    });
}

/// A computer with git and no ssh on its PATH, as a small container is: an
/// SSH remote that sluice's app reaches over HTTPS, or that a rewrite sends
/// there, is read as its repository. One that git reaches over SSH is refused
/// with its host.
#[test]
fn a_computer_with_no_ssh_reads_an_ssh_remote_that_goes_over_https() {
    use sluice::profiles::pushed_refs::{Git, Transport as _};
    use sluice::profiles::repository_address::{Does, SshHost, Way};
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "no-ssh");
        repo.git(&["remote", "add", "origin", "git@github.com:acme/shop.git"]);
        let git_dir = repo.dir().join(".git");
        let bin = support::folder(&kit, "no-ssh-bin");
        let path = std::env::var_os("PATH").unwrap();
        let real = std::env::split_paths(&path)
            .map(|dir| dir.join("git"))
            .find(|git| git.is_file())
            .expect("git");
        std::os::unix::fs::symlink(real, bin.join("git")).unwrap();
        let git = Git(sluice::programs::Programs::new(
            std::sync::Arc::new(With {
                run: weir_resident::children::Direct::new(kit.state()).unwrap(),
                env: vec![("PATH".into(), bin.display().to_string())],
            }),
            None,
            std::sync::Arc::new(sluice::runs::DirectSupervisors::new(kit.state())),
        ));
        let address = |app: Option<&str>| {
            let settings = git.settings(&git_dir).unwrap();
            let ssh = |host: &SshHost| git.ssh(&settings, host);
            let of = |does| Way::of(&settings, "origin", does, app)?.repository(&ssh);
            of(Does::Fetch)
                .and_then(|_| of(Does::Push))
                .map(|at| at.unwrap().to_string())
                .map_err(|e| format!("{e:#}"))
        };
        let shop = "https://github.com/acme/shop";
        let app = "https://github.com/acme/shop.git";
        assert_eq!(address(Some(app)).as_deref(), Ok(shop));
        let said = address(None).unwrap_err();
        assert!(said.contains("which host `github.com` is"), "{said}");
        repo.git(&[
            "config",
            "url.https://github.com/.insteadOf",
            "git@github.com:",
        ]);
        assert_eq!(address(None).as_deref(), Ok(shop));
    });
}

/// A remote's address, with its `insteadOf` rewrites, and a stored
/// `http.<url>.extraHeader` for it, read with gix as git reads them, with
/// no git: the longest prefix rewrites, as `git ls-remote --get-url`
/// answers; a header is stored for an exact URL, a path prefix on a whole
/// component, and a wildcard host label, the best match's value deciding,
/// as `git config --get-urlmatch http.extraheader` answers; an address
/// nothing rewrites has no header to read.
#[test]
fn a_remotes_address_and_header_read_as_git_reads_them() {
    use sluice::profiles::pushed_refs::{Git, Transport as _};
    support::in_kit(|kit| {
        let repo = Repo::new(&kit, "address-and-header");
        let config = |key: &str, value: &str| {
            repo.git(&["config", "--add", key, value]);
        };
        config("url.https://forge.test/o/.insteadOf", "ex:");
        config("url.https://forge.test/.insteadOf", "e");
        config("url.https://forge.test/team/.insteadOf", "team:");
        config("url.https://forge.test/teamwork/.insteadOf", "teamwork:");
        config("url.https://git.wild.test/.insteadOf", "wild:");
        config("url.https://a.b.wild.test/.insteadOf", "deep:");
        config("url.https://forge.test/quiet/.insteadOf", "quiet:");
        config(
            "http.https://forge.test/o/r.git.extraheader",
            "AUTHORIZATION: exact",
        );
        config(
            "http.https://forge.test/team.extraheader",
            "AUTHORIZATION: team",
        );
        config(
            "http.https://*.wild.test.extraheader",
            "AUTHORIZATION: wild",
        );
        config(
            "http.https://forge.test/quiet.extraheader",
            "AUTHORIZATION: shadowed",
        );
        config("http.https://forge.test/quiet/r.git.extraheader", "");

        let git_dir = repo.dir().join(".git");
        let way = Git(support::no_programs(&kit));
        let git_url = |url: &str| repo.git(&["ls-remote", "--get-url", url]);
        let git_header = |url: &str| {
            let out = repo.git_raw(&["config", "--get-urlmatch", "http.extraheader", url]);
            out.status.success() && !out.stdout.trim_ascii().is_empty()
        };
        for (url, reached, header) in [
            ("ex:r.git", "https://forge.test/o/r.git", true),
            ("team:r.git", "https://forge.test/team/r.git", true),
            ("teamwork:r.git", "https://forge.test/teamwork/r.git", false),
            ("wild:r.git", "https://git.wild.test/r.git", true),
            ("deep:r.git", "https://a.b.wild.test/r.git", false),
            ("quiet:r.git", "https://forge.test/quiet/r.git", false),
            (
                "https://forge.test/o/r.git",
                "https://forge.test/o/r.git",
                false,
            ),
        ] {
            let read = way.reached(&git_dir, url);
            assert_eq!(read.url, reached, "{url}");
            assert_eq!(read.url, git_url(url), "{url}");
            assert_eq!(read.header, header, "{url}");
            assert_eq!(read.header, reached != url && git_header(reached), "{url}");
        }
    });
}

/// A commit in a protected repository, to a branch sluice does not protect,
/// goes through, since the git hook's script starts sluice only to decide, and
/// the hook sluice's chains gets each transaction whole in each state, as git
/// gives a hook it runs itself.
#[test]
fn a_chained_hook_gets_each_transaction_whole() {
    use std::os::unix::fs::PermissionsExt;
    support::in_kit(|kit| {
        let repo = guarded(&kit, "one-sluice");
        repo.git(&["switch", "-q", "unit/a"]);
        stops_host_of(&repo, "no-state");
        let marks = support::folder(&kit, "one-sluice-marks");
        let script = |path: &Path, text: String| {
            std::fs::write(path, text).unwrap();
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        let hooks = repo.dir().join(".git/hooks");
        let chained = marks.join("chained");
        std::fs::create_dir_all(&hooks).unwrap();
        script(
            &hooks.join("reference-transaction"),
            format!(
                "#!/bin/sh\necho \"state $1\" >> '{at}'\n\
                 while IFS= read -r line; do echo \"$line\" >> '{at}'; done\n",
                at = chained.display()
            ),
        );
        let env = support::env_of(&sluice_command(&repo, sluice_bin(), "no-state", &[]));
        let service = support::service_of(sluice_bin(), &env);
        assert!(sluice::protect::install_at(&hooks, &service).unwrap());

        let mut git = support::git_command(&kit);
        git.current_dir(repo.dir())
            .args(["commit", "-q", "--allow-empty", "-m", "one"])
            .env("XDG_CONFIG_HOME", repo.dir().join(".git/no-config"))
            .env("XDG_STATE_HOME", repo.dir().join(".git/no-state"))
            .env("GIT_AUTHOR_NAME", "test")
            .env("GIT_AUTHOR_EMAIL", "test@localhost")
            .env("GIT_COMMITTER_NAME", "test")
            .env("GIT_COMMITTER_EMAIL", "test@localhost");
        let out = repo.programs().output("git", git).unwrap();
        assert!(out.status.success(), "{}", text(&out));

        let said = std::fs::read_to_string(&chained).unwrap();
        // What git gives a hook it runs itself, the same commit's, with no
        // shim before it: each state's transaction, whole.
        let plain = support::folder(&kit, "one-sluice-plain");
        let alone = Repo::clone_of(&kit, repo.dir(), "one-sluice-alone");
        alone.git(&["switch", "-q", "unit/a"]);
        std::fs::create_dir_all(alone.dir().join(".git/hooks")).unwrap();
        script(
            &alone.dir().join(".git/hooks/reference-transaction"),
            format!(
                "#!/bin/sh\necho \"state $1\" >> '{at}'\n\
                 while IFS= read -r line; do echo \"$line\" >> '{at}'; done\n",
                at = plain.join("log").display()
            ),
        );
        alone.git(&["commit", "-q", "--allow-empty", "-m", "one"]);
        let given = std::fs::read_to_string(plain.join("log")).unwrap();
        let shape = |text: &str| -> Vec<String> {
            text.lines()
                .map(|l| match l.split(' ').collect::<Vec<_>>()[..] {
                    [_, _, name] => format!("old new {name}"),
                    _ => l.to_string(),
                })
                .collect()
        };
        assert_eq!(
            shape(&said),
            shape(&given),
            "the chained hook's transactions"
        );
        assert!(said.contains(" refs/heads/unit/a\n"), "{said}");
    });
}

pub(crate) fn sluice_bin() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_sluice"))
}

/// A repository in the kit's folder `name` whose policy protects
/// `bolt/*`, with `bolt/x` and a work branch `unit/a` one commit ahead of
/// it.
pub(crate) fn guarded(kit: &Kit, name: &str) -> Repo {
    let repo = Repo::new(kit, name);
    repo.write(
        ".config/sluice.toml",
        "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
         [branches.\"bolt/*\"]\ntrust = [\"open\", \"sandbox\", \"container\"]\n",
    );
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "policy"]);
    repo.git(&["branch", "bolt/x", "main"]);
    repo.branch("unit/a", "main", &[("a.txt", Some("a\n"))]);
    repo
}

/// `program`, a sluice, in `repo` with `args`, its settings the test's
/// own and its state the test's folder `.git/<state>`.
pub(crate) fn sluice_command(repo: &Repo, program: &Path, state: &str, args: &[&str]) -> Command {
    let mut c = Command::new(program);
    support::isolated(&mut c, repo.kit())
        .current_dir(repo.dir())
        .args(args)
        .env("XDG_CONFIG_HOME", repo.dir().join(".git/no-config"))
        .env("XDG_STATE_HOME", repo.dir().join(".git").join(state));
    c
}

/// [`sluice_command`] run to its end through the kit's children.
pub(crate) fn sluice_in(repo: &Repo, program: &Path, state: &str, args: &[&str]) -> Output {
    let c = sluice_command(repo, program, state, args);
    repo.programs().output("sluice", c).unwrap()
}

/// The kit given the stop command of the `sluice host` that a sluice, or
/// git's hook, starts for the state folder `.git/<state>` of `repo`.
fn stops_host_of(repo: &Repo, state: &str) {
    let command = sluice_command(repo, sluice_bin(), state, &[]);
    support::stops_host(repo.kit(), &support::env_of(&command));
}

/// git in `dir`, as a session runs it.
fn git_in(repo: &Repo, dir: &Path, args: &[&str]) -> Output {
    let mut all = vec!["-C", dir.to_str().unwrap()];
    all.extend(args);
    repo.git_raw(&all)
}

/// The standing causes of refused writes of `bolt/x`, as `sluice status`
/// lists them, from a `sluice host` held while it reads: one that git's
/// hook started ends once nothing asks it.
fn refused_writes(repo: &Repo) -> Vec<serde_json::Value> {
    let asked = ["status", "bolt/x", "--json"];
    let env = support::env_of(&sluice_command(repo, sluice_bin(), "no-state", &[]));
    let _held = sluice::host_process::client::Client::new(sluice_bin(), env)
        .unwrap()
        .reach()
        .expect("the host process");
    let out = sluice_in(repo, sluice_bin(), "no-state", &asked);
    assert!(out.status.success(), "{}", text(&out));
    let doc: serde_json::Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
    doc["refused_writes"]
        .as_array()
        .unwrap_or_else(|| panic!("no refused writes: {doc}"))
        .clone()
}

/// The branch protection's contract with real git
/// (`the-protection-refuses-a-change-of-a-guarded-refs-value`): git runs
/// the hook already there after sluice's, with the same transaction, and
/// its refusal refuses; every way git moves a protected branch runs the
/// `reference-transaction` hook, which refuses it before git's own error,
/// naming the command as git ran it and both revisions, and the branch
/// stays; they stand in the branch's status as one cause, git's, under the rule
/// that refused them, with no word of a command; and the system's own git runs
/// the hook too.
#[test]
fn the_branch_protection_against_real_git() {
    support::in_kit(|kit| {
        let repo = guarded(&kit, "protect-git");
        stops_host_of(&repo, "no-state");
        let hooks = repo.dir().join(".git/hooks");
        std::fs::create_dir_all(&hooks).unwrap();
        let theirs =
            "#!/bin/sh\ninput=$(cat)\necho \"$input\" >> \"$(dirname \"$0\")/../theirs.log\"\n\
                      [ \"$1\" = prepared ] && echo \"$input\" | grep -q refs/heads/refused && exit 1\n\
                      exit 0\n";
        std::fs::write(hooks.join("reference-transaction"), theirs).unwrap();
        std::fs::set_permissions(
            hooks.join("reference-transaction"),
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        let out = sluice_in(&repo, sluice_bin(), "no-state", &["protect"]);
        assert!(out.status.success(), "{}", text(&out));
        let at = support::folder(&kit, "protect-git-worktrees");
        let held = at.as_path().join("bolt");
        repo.git(&["worktree", "add", "-q", held.to_str().unwrap(), "bolt/x"]);

        // The hook that was there runs after sluice's, and refuses.
        repo.git(&["branch", "fine", "main"]);
        let log = std::fs::read_to_string(repo.dir().join(".git/theirs.log")).unwrap();
        assert!(log.contains("refs/heads/fine"), "{log}");
        let out = repo.git_raw(&["branch", "refused", "main"]);
        assert_eq!(out.status.code(), Some(128), "{}", text(&out));

        let tip = repo.rev("bolt/x");
        let head = repo.rev("unit/a");
        let root = repo.dir().to_path_buf();
        let attempts: Vec<(PathBuf, Vec<&str>)> = vec![
            (held.clone(), vec!["merge", "-q", "unit/a"]),
            (
                held.clone(),
                vec!["merge", "-q", "--no-ff", "-m", "m", "unit/a"],
            ),
            (
                held.clone(),
                vec!["commit", "-q", "--allow-empty", "-m", "on bolt"],
            ),
            (held.clone(), vec!["reset", "-q", "--hard", "unit/a"]),
            (held.clone(), vec!["rebase", "-q", "unit/a"]),
            (root.clone(), vec!["update-ref", "refs/heads/bolt/x", &head]),
            (
                root.clone(),
                vec!["update-ref", "refs/heads/bolt/x", &head, &tip],
            ),
            (root.clone(), vec!["branch", "-f", "bolt/x", "unit/a"]),
            (root.clone(), vec!["fetch", "-q", ".", "unit/a:bolt/x"]),
        ];
        for (dir, args) in &attempts {
            // git refuses to force a checked-out branch itself; these reach
            // the hook once no worktree holds it.
            if args[0] == "branch" {
                repo.git(&["worktree", "remove", "--force", held.to_str().unwrap()]);
            }
            let out = git_in(&repo, dir, args);
            let t = text(&out);
            assert_eq!(out.status.code(), Some(128), "git {args:?}: {t}");
            let ours = t
                .find("error: bolt/x is protected by sluice; submit the change to sluice instead")
                .unwrap_or_else(|| panic!("git {args:?}: {t}"));
            let gits = t.find("fatal:").unwrap_or(t.len());
            assert!(ours < gits, "sluice's lines come first: {t}");
            assert!(
                t.contains(&format!("would move it from {}", Rev::new(&tip).short())),
                "git {args:?}: {t}"
            );
            // The command as git ran it, and both revisions.
            if args[..] == ["update-ref", "refs/heads/bolt/x", head.as_str()] {
                assert!(
                    t.contains(&format!(
                        "update-ref refs/heads/bolt/x {head}` would move it from {} to {}",
                        Rev::new(&tip).short(),
                        Rev::new(&head).short()
                    )),
                    "{t}"
                );
            }
            assert_eq!(repo.rev("bolt/x"), tip, "git {args:?} moved it");
            // Bring the worktree level again, as the refusal says.
            if held.exists() {
                let _ = git_in(&repo, &held, &["merge", "--abort"]);
                let _ = git_in(&repo, &held, &["rebase", "--abort"]);
                let out = git_in(&repo, &held, &["reset", "-q", "--hard"]);
                assert!(out.status.success(), "{}", text(&out));
            }
        }
        // The branch's status holds what the host process found, and no word
        // of a command: one cause, git's.
        let refused = refused_writes(&repo);
        assert_eq!(refused.len(), 1, "{refused:?}");
        let cause = &refused[0];
        assert_eq!(cause["ref"], "refs/heads/bolt/x", "{cause}");
        assert_eq!(cause["from"], tip.as_str(), "{cause}");
        assert_eq!(cause["to"], head.as_str(), "{cause}");
        assert_eq!(
            cause["command"], "git, under a [branches] pattern",
            "{cause}"
        );
        assert!(
            cause["times"].as_u64().unwrap() >= attempts.len() as u64,
            "{cause}"
        );

        // The system's git, which ignores hooks named in config, runs the
        // file hook.
        if Path::new("/usr/bin/git").exists() {
            let mut apple = Command::new("/usr/bin/git");
            support::isolated(&mut apple, &kit)
                .args(["-c", "credential.helper="])
                .current_dir(repo.dir())
                .args(["update-ref", "refs/heads/bolt/x", "unit/a"])
                .env_remove("GIT_DIR")
                .env("XDG_CONFIG_HOME", repo.dir().join(".git/no-config"))
                .env("XDG_STATE_HOME", repo.dir().join(".git/no-state"));
            let out = repo.programs().output("git", apple).unwrap();
            assert_eq!(out.status.code(), Some(128), "{}", text(&out));
            assert_eq!(repo.rev("bolt/x"), tip);
        }
    });
}

/// A write of a protected branch by its name in other letters, over git's own
/// refs: refused where the file system joins the two names, the branch loose
/// and packed, and the making of a branch of its own where it does not.
#[test]
fn a_protected_branch_in_other_letters_against_real_git() {
    support::in_kit(|kit| {
        let repo = guarded(&kit, "protect-letters");
        stops_host_of(&repo, "no-state");
        let out = sluice_in(&repo, sluice_bin(), "no-state", &["protect"]);
        assert!(out.status.success(), "{}", text(&out));
        let (tip, head) = (repo.rev("bolt/x"), repo.rev("unit/a"));
        let joined = repo.dir().join(".git/refs/HEADS").exists();
        for name in ["refs/heads/Bolt/x", "refs/heads/bolt/X"] {
            for pack in [false, true] {
                if pack {
                    repo.git(&["pack-refs", "--all"]);
                }
                let out = git_in(&repo, repo.dir(), &["update-ref", name, &head]);
                let t = text(&out);
                assert_eq!(out.status.success(), !joined, "{name}: {t}");
                assert_eq!(t.contains("bolt/x is protected by sluice"), joined, "{t}");
                assert_eq!(repo.rev("bolt/x"), tip, "{name}, packed {pack}");
                if !joined {
                    repo.git(&["update-ref", "-d", name]);
                }
            }
        }
    });
}

/// Who deletes a branch over real git
/// (`the-protection-refuses-a-deletion-of-a-branch-in-the-hosts-own-files`):
/// git's deletion and git's rename of a branch in the host's own files are
/// refused, the branch loose and packed; git's packing passes; a branch that
/// sluice does not land on is renamed and deleted, as flume does with a
/// place's; and `sluice branch set-aside` and `sluice branch delete` do both
/// to a branch that sluice lands on.
#[test]
fn sluice_alone_deletes_a_protected_branch_against_real_git() {
    support::in_kit(|kit| {
        let repo = guarded(&kit, "protect-delete");
        stops_host_of(&repo, "no-state");
        let ran = |args: &[&str]| {
            let out = sluice_in(&repo, sluice_bin(), "no-state", args);
            assert!(out.status.success(), "sluice {args:?}: {}", text(&out));
        };
        let there = |name: &str| {
            let name = format!("refs/heads/{name}");
            let out = repo.git_raw(&["show-ref", "--verify", "--quiet", &name]);
            out.status.success()
        };
        repo.git(&["branch", "bolt/y", "main"]);
        ran(&["protect"]);
        let tip = repo.rev("bolt/x");
        for pack in [false, true] {
            if pack {
                repo.git(&["pack-refs", "--all", "--prune"]);
                assert!(!repo.dir().join(".git/refs/heads/bolt/x").exists());
            }
            for args in [
                &["branch", "-D", "bolt/x"][..],
                &["update-ref", "-d", "refs/heads/bolt/x"],
                &["branch", "-m", "bolt/x", "unit/moved"],
            ] {
                let out = git_in(&repo, repo.dir(), args);
                let t = text(&out);
                assert!(!out.status.success(), "git {args:?}: {t}");
                assert!(t.contains("bolt/x is protected by sluice"), "{t}");
                assert!(
                    t.contains("`sluice branch delete bolt/x --into <branch>`"),
                    "{t}"
                );
                assert_eq!(repo.rev("bolt/x"), tip, "git {args:?}, packed {pack}");
                assert!(!there("unit/moved"), "git {args:?}, packed {pack}");
            }
        }

        repo.git(&["branch", "fix/a", "unit/a"]);
        repo.git(&["branch", "-m", "fix/a", "fix/a-2"]);
        assert!(!there("fix/a") && there("fix/a-2"));
        repo.git(&["branch", "-D", "fix/a-2"]);
        assert!(!there("fix/a-2"));

        ran(&["branch", "set-aside", "bolt/y"]);
        assert!(!there("bolt/y") && there("ended/bolt/y"));
        ran(&["branch", "delete", "bolt/x", "--into", "main"]);
        assert!(!there("bolt/x"));
    });
}

/// `from` at `to` too, an executable at a path of its own: a hard link,
/// or, where the two folders are on different file systems, a copy
/// written, synced and closed before anything runs it.
fn executable_at(from: &Path, to: &Path) {
    if std::fs::hard_link(from, to).is_ok() {
        return;
    }
    use std::os::unix::fs::OpenOptionsExt as _;
    let mut src = std::fs::File::open(from).unwrap();
    let mut dst = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o755)
        .open(to)
        .unwrap();
    std::io::copy(&mut src, &mut dst).unwrap();
    dst.sync_all().unwrap();
}

/// `sluice protect`'s main path and `sluice hook`'s
/// (`the-hook-runs-the-sluice-that-installed-it`,
/// `the-git-hook-asks-sluice-host`): `sluice host`, kept by a sluice at
/// another path, makes `sluice protect`, which installs the hook naming
/// that sluice's path, says so and names a worktree that holds a protected
/// branch; removes it, saying so; and installs it again under `--json`.
/// Then a person's write to a protected branch, from a shell with another
/// state folder, where the service that installed the hook does not run, starts
/// that service again through the hook, which says so and refuses the write;
/// none is started for the shell's own folder.
#[test]
fn sluice_protect_and_its_hook_through_sluice_host() {
    support::in_kit(|kit| {
        let repo = guarded(&kit, "protect-host");
        for state in ["no-state", "host-state", "hook-state"] {
            stops_host_of(&repo, state);
        }
        let at = support::folder(&kit, "protect-host-worktrees");
        let held = at.as_path().join("bolt");
        repo.git(&["worktree", "add", "-q", held.to_str().unwrap(), "bolt/x"]);
        let host = repo.dir().join(".git/host-sluice");
        executable_at(sluice_bin(), &host);
        let real = |p: &Path| std::fs::canonicalize(p).unwrap().display().to_string();

        // `sluice host`, started by the sluice at `host` and kept running:
        // a read starts none (`a-read-of-sluice-changes-nothing`).
        let _host = support::daemon_like(&kit, &sluice_command(&repo, &host, "host-state", &[]));
        let out = sluice_in(&repo, sluice_bin(), "host-state", &["protect"]);
        assert!(out.status.success(), "{}", text(&out));
        assert!(
            text(&out).contains("branch protection installed"),
            "{}",
            text(&out)
        );
        assert!(
            text(&out).contains(&format!(
                "warning: {} has bolt/x checked out: sluice moves bolt/x under it",
                real(&held)
            )),
            "{}",
            text(&out)
        );
        let hook = repo.dir().join(".git/hooks/reference-transaction");
        let written = std::fs::read_to_string(&hook).unwrap();
        assert!(written.contains(&real(&host)), "{written}");
        assert!(!written.contains(&real(sluice_bin())), "{written}");

        let out = sluice_in(&repo, sluice_bin(), "host-state", &["protect", "--remove"]);
        assert!(out.status.success(), "{}", text(&out));
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "branch protection removed\n"
        );
        assert!(!hook.exists());
        let out = sluice_in(
            &repo,
            sluice_bin(),
            "host-state",
            &["protect", "--remove", "--json"],
        );
        assert!(out.status.success(), "{}", text(&out));
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap(),
            serde_json::json!({"protection": "removed", "changed": false})
        );
        let out = sluice_in(&repo, sluice_bin(), "host-state", &["protect", "--json"]);
        assert!(out.status.success(), "{}", text(&out));
        let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(doc["protection"], "installed", "{doc}");
        assert_eq!(doc["changed"], true, "{doc}");
        assert_eq!(doc["held"][0]["branch"], "bolt/x", "{doc}");

        // A write where the service that installed the hook does not run.
        for args in [["protect", "--remove"], ["protect", "--json"]] {
            let on = match args[1] {
                "--remove" => "host-state",
                _ => "hook-state",
            };
            let out = sluice_in(&repo, sluice_bin(), on, &args);
            assert!(out.status.success(), "{}", text(&out));
        }
        let out = sluice_in(&repo, sluice_bin(), "hook-state", &["host", "--stop"]);
        assert!(out.status.success(), "{}", text(&out));
        let state = repo.dir().join(".git/hook-state");
        let shells = repo.dir().join(".git/shell-state");
        repo.with_host(&repo.dir().join(".git/no-config"), &shells);
        let tip = repo.rev("bolt/x");
        let head = repo.rev("unit/a");
        let out = repo.git_raw(&["update-ref", "refs/heads/bolt/x", &head, &tip]);
        let t = text(&out);
        assert_eq!(out.status.code(), Some(128), "{t}");
        assert!(t.contains("bolt/x is protected by sluice"), "{t}");
        assert_eq!(t.matches("so git's hook started one").count(), 1, "{t}");
        assert_eq!(repo.rev("bolt/x"), tip);
        assert!(!shells.exists(), "a service of the shell's own folder");
        let log = std::fs::read_to_string(state.join("sluice/host/log")).unwrap_or_default();
        assert!(log.contains(" started, pid "), "{log}");
        // Its line names the repository, by the path the host found it at, and
        // the log holds no word of the command.
        let refused = format!(
            "reference transaction, {:?}: refused in ",
            real(&repo.dir().join(".git"))
        );
        assert!(log.lines().any(|l| l.contains(&refused)), "{log}");
        assert!(!log.contains("update-ref"), "{log}");
    });
}

/// The environment of a service of the test's: each of its folders in the
/// kit's folder `name`, and nothing of this computer's own service.
fn folders_of(kit: &Kit, name: &str) -> Vec<(&'static str, PathBuf)> {
    let at = support::folder(kit, name);
    [
        ("HOME", "home"),
        ("XDG_STATE_HOME", "state"),
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_DATA_HOME", "data"),
        ("XDG_CACHE_HOME", "cache"),
        ("XDG_RUNTIME_DIR", "run"),
    ]
    .into_iter()
    .map(|(variable, folder)| {
        let folder = at.join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        (variable, folder)
    })
    .collect()
}

/// The two services of [`a_hook_asks_its_own_service_and_no_other`] and the
/// hook that a sluice wrote before it named its service.
struct Two {
    /// The computer's own, the older: its folders and its state folder.
    first: (Vec<(&'static str, PathBuf)>, PathBuf),
    /// The newer, with folders of its own.
    second: (Vec<(&'static str, PathBuf)>, PathBuf),
    newer: PathBuf,
}

impl Two {
    fn new(kit: &Kit, name: &str) -> (Two, PathBuf) {
        let older = support::packaged(kit, &format!("{name}-older"), Some("1.0.0"));
        let newer = support::packaged(kit, &format!("{name}-newer"), Some("2.0.0"));
        let of = |which: &str| {
            let folders = folders_of(kit, &format!("{name}-{which}"));
            let state = folders[1].1.join("sluice");
            (folders, state)
        };
        let two = Two {
            first: of("first"),
            second: of("second"),
            newer,
        };
        (two, older)
    }

    /// `program` in `dir` with the folders `folders`.
    fn command(
        kit: &Kit,
        program: &Path,
        folders: &[(&'static str, PathBuf)],
        dir: &Path,
    ) -> Command {
        let mut c = Command::new(program);
        support::isolated(&mut c, kit)
            .current_dir(dir)
            .envs(folders.iter().map(|(k, v)| (k, v)));
        c
    }

    /// git with `args` in `dir`, in the first service's environment.
    fn git(&self, repo: &Repo, dir: &Path, args: &[&str]) -> Output {
        let mut git = support::git_command(repo.kit());
        git.current_dir(dir)
            .args(args)
            .envs(self.first.0.iter().map(|(k, v)| (k, v)));
        repo.programs().output("git", git).unwrap()
    }

    /// Each service stopped by its own sluice: a host process hands over to no
    /// older one, so the kit's own stop, of no version, is refused.
    fn stop(&self, repo: &Repo, older: &Path) {
        for (program, folders) in [(older, &self.first.0), (&self.newer, &self.second.0)] {
            let mut stop = Two::command(repo.kit(), program, folders, repo.dir());
            stop.args(["host", "--stop"]);
            let out = repo.programs().output("sluice", stop).unwrap();
            assert!(out.status.success(), "{}", text(&out));
        }
    }

    /// How many transactions the service of `state` judged, by its log.
    fn judged(state: &Path) -> usize {
        let log = std::fs::read_to_string(state.join("host/log")).unwrap_or_default();
        log.matches("reference transaction, ").count()
    }
}

/// Two services on one computer, an older one and a newer one with folders of
/// its own: git in the newer one's clone, run with the older one's
/// environment, asks the newer one, whose rule refuses a write to a protected
/// branch. So it is in a clone, in a linked worktree and in a bare clone. The
/// older one is asked nothing and goes on as the process that it was, with the
/// hook's own socket and with none, as a still older sluice has it.
#[test]
fn a_hook_asks_its_own_service_and_no_other() {
    support::in_kit(|kit| {
        let (two, older) = Two::new(&kit, "two");
        let repo = guarded(&kit, "two-clone");
        repo.git(&["switch", "-q", "main"]);
        let bare = repo.bare_origin();
        let linked = support::folder(&kit, "two-worktrees").join("linked");
        repo.git(&["worktree", "add", "-q", linked.to_str().unwrap(), "unit/a"]);
        let plain = support::folder(&kit, "two-plain");
        let first = Two::command(&kit, &older, &two.first.0, &plain);
        let second = Two::command(&kit, &two.newer, &two.second.0, &plain);
        let _first = support::daemon_like(&kit, &first);
        let _second = support::daemon_like(&kit, &second);
        let version = two.first.1.join("host/version");
        let before = std::fs::read_to_string(&version).unwrap();

        let service = support::service_of(&two.newer, &support::env_of(&second));
        for hooks in [repo.dir().join(".git/hooks"), bare.join("hooks")] {
            assert!(sluice::protect::install_at(&hooks, &service).unwrap());
        }
        let (tip, head) = (repo.rev("bolt/x"), repo.rev("unit/a"));
        let refused = |dir: &Path| {
            let judged = Two::judged(&two.second.1);
            let out = two.git(
                &repo,
                dir,
                &["update-ref", "refs/heads/bolt/x", &head, &tip],
            );
            let t = text(&out);
            assert!(!out.status.success(), "{}: {t}", dir.display());
            assert!(t.contains("bolt/x is protected by sluice"), "{t}");
            assert!(Two::judged(&two.second.1) > judged, "the second judged it");
        };
        for dir in [repo.dir(), linked.as_path(), bare.as_path()] {
            refused(dir);
        }
        let env = support::env_of(&first);
        let client = sluice::host_process::client::Client::new(&older, env).unwrap();
        std::fs::remove_file(&client.paths().hook).unwrap();
        for dir in [repo.dir(), linked.as_path(), bare.as_path()] {
            refused(dir);
        }
        // The deletion of a branch that sluice does not protect goes.
        repo.git(&["branch", "gone", "main"]);
        let out = two.git(&repo, repo.dir(), &["branch", "-D", "gone"]);
        assert!(out.status.success(), "{}", text(&out));

        assert_eq!(std::fs::read_to_string(&version).unwrap(), before);
        let named = client
            .answering()
            .unwrap()
            .expect("the first answers")
            .named;
        assert_eq!(named.version, "1.0.0");
        assert_eq!(Two::judged(&two.first.1), 0, "the first judged nothing");
        two.stop(&repo, &older);
    });
}

/// The case itself: two installs with two state folders on one computer, the
/// second newer. The second's `sluice host` writes the hook in its clone, and
/// a branch is deleted there from a shell with the first's folders. The first
/// is a sluice from before the hook had a socket of its own. Its service is
/// the same process with the same start as before, and its `newest` names the
/// same sluice; the second judged the deletion.
#[test]
fn a_branch_deleted_from_another_installs_shell_leaves_that_install_as_it_was() {
    support::in_kit(|kit| {
        let (two, older) = Two::new(&kit, "case");
        let repo = guarded(&kit, "case-clone");
        repo.git(&["switch", "-q", "main"]);
        repo.git(&["branch", "gone", "main"]);
        let plain = support::folder(&kit, "case-plain");
        let first = Two::command(&kit, &older, &two.first.0, &plain);
        let second = Two::command(&kit, &two.newer, &two.second.0, &plain);
        let _first = support::daemon_like(&kit, &first);
        let _second = support::daemon_like(&kit, &second);

        let mut protect = Two::command(&kit, &two.newer, &two.second.0, repo.dir());
        protect.arg("protect");
        let out = repo.programs().output("sluice", protect).unwrap();
        assert!(out.status.success(), "{}", text(&out));
        let hook = repo.dir().join(".git/hooks/reference-transaction");
        let written = std::fs::read_to_string(&hook).unwrap();
        for its in [&two.newer, &two.second.0[1].1] {
            let its = format!("'{}'", its.display());
            assert!(written.contains(&its), "{its} in {written}");
        }

        let env = support::env_of(&first);
        let client = sluice::host_process::client::Client::new(&older, env).unwrap();
        std::fs::remove_file(&client.paths().hook).unwrap();
        let named = || {
            client
                .answering()
                .unwrap()
                .expect("the first answers")
                .named
        };
        let newest = || std::fs::read_to_string(client.paths().newest()).unwrap();
        let (process, ran) = (named(), newest());
        let judged = Two::judged(&two.second.1);

        let out = two.git(&repo, repo.dir(), &["branch", "-D", "gone"]);
        assert!(out.status.success(), "{}", text(&out));
        assert!(Two::judged(&two.second.1) > judged, "the second judged it");

        let after = named();
        assert_eq!(after.pid, process.pid, "the same process");
        assert_eq!(after.since, process.since, "the same start");
        assert_eq!(after.version, "1.0.0");
        assert_eq!(newest(), ran);
        assert_eq!(Two::judged(&two.first.1), 0, "the first judged nothing");
        two.stop(&repo, &older);
    });
}

/// A hook that a sluice wrote before a hook named its service is written anew
/// as its service starts, naming it: git run with another service's
/// environment is then judged by the hook's own.
#[test]
fn a_hook_written_before_is_written_anew_as_its_service_starts() {
    support::in_kit(|kit| {
        let (two, older) = Two::new(&kit, "before");
        let repo = guarded(&kit, "before-clone");
        let hook = repo.dir().join(".git/hooks/reference-transaction");
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        let newer = two.newer.display();
        std::fs::write(
            &hook,
            format!(
                "#!/bin/sh\n# sluice: refuses updates to branches sluice protects (docs: branch \
                 protection). Installed by sluice.\n\
                 input=$(cat)\n\
                 case \"$1\" in\n\
                 prepared)\n\
                 \x20 if [ -x '{newer}' ]; then\n\
                 \x20   printf '%s\\n' \"$input\" | '{newer}' hook reference-transaction \"$1\" || exit $?\n\
                 \x20 fi\n\
                 \x20 ;;\n\
                 esac\n"
            ),
        )
        .unwrap();
        std::fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        let plain = support::folder(&kit, "before-plain");
        let first = Two::command(&kit, &older, &two.first.0, &plain);
        let _first = support::daemon_like(&kit, &first);
        // Started in the clone, so the clone is one that it serves.
        let second = Two::command(&kit, &two.newer, &two.second.0, repo.dir());
        let _second = support::daemon_like(&kit, &second);
        let version = two.first.1.join("host/version");
        let before = std::fs::read_to_string(&version).unwrap();
        // Its answer comes once it has written its hooks.
        let mut status = Two::command(&kit, &two.newer, &two.second.0, repo.dir());
        status.args(["status", "bolt/x"]);
        let out = repo.programs().output("sluice", status).unwrap();
        let written = std::fs::read_to_string(&hook).unwrap();
        let state = two.second.0[1].1.display().to_string();
        assert!(
            written.contains(&format!("XDG_STATE_HOME='{state}'")),
            "{written}\n{}",
            text(&out)
        );

        let (tip, head) = (repo.rev("bolt/x"), repo.rev("unit/a"));
        let write = ["update-ref", "refs/heads/bolt/x", &head, &tip];
        let out = two.git(&repo, repo.dir(), &write);
        assert!(!out.status.success(), "{}", text(&out));
        assert!(text(&out).contains("bolt/x is protected"), "{}", text(&out));
        assert_eq!(std::fs::read_to_string(&version).unwrap(), before);
        assert_eq!(Two::judged(&two.first.1), 0, "the first judged nothing");
        assert!(Two::judged(&two.second.1) > 0, "the second judged it");
        two.stop(&repo, &older);
    });
}

/// The worktrees `git worktree list --porcelain -z` names with a branch
/// checked out: a bare entry, a detached one and one whose directory is
/// gone (`prunable`) are left out. What `Checkout::checked_out` reads
/// with no process is held to this.
fn parse_worktree_list(out: &[u8]) -> Vec<CheckedOut> {
    let mut found = Vec::new();
    let mut fields: Vec<&[u8]> = Vec::new();
    let mut flush = |fields: &mut Vec<&[u8]>| {
        let mut worktree = None;
        let mut head = None;
        let mut branch = None;
        let mut gone = false;
        for f in fields.drain(..) {
            let f = String::from_utf8_lossy(f);
            if let Some(w) = f.strip_prefix("worktree ") {
                worktree = Some(PathBuf::from(w));
            } else if let Some(h) = f.strip_prefix("HEAD ") {
                head = Some(Rev::new(h));
            } else if let Some(b) = f.strip_prefix("branch refs/heads/") {
                branch = Some(b.to_string());
            } else if f.starts_with("prunable") {
                gone = true;
            }
        }
        if let (Some(worktree), Some(head), Some(branch), false) = (worktree, head, branch, gone) {
            found.push(CheckedOut {
                worktree,
                branch,
                head,
            });
        }
    };
    for f in out.split(|b| *b == 0) {
        if f.is_empty() {
            flush(&mut fields);
        } else {
            fields.push(f);
        }
    }
    flush(&mut fields);
    found
}
