//! See the module's line in `main.rs`. Each test needs git on the path,
//! so the module is in the check-tools tier. What sluice decides over
//! these seams is proven by units over their fakes; these tests check
//! the real tools' side.

#![cfg(feature = "tools")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use sluice::profiles::local_refs::LocalRefs;
use sluice::profiles::places::{parse_worktree_list, GitWorktrees, Listed, Worktrees};
use sluice::profiles::worktrunk::Worktrunk;
use sluice_seams::{Branch, CoveringVerdict, Driver as _, Formed, LandingCommit, Rev};

use crate::support::{child, Repo, Scratch};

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

/// The git worktree places' contract with real git (C.1's git worktree
/// row; 25, 33, 34, 123, 129; ADR 0024; records 0115, 0120, 0122; rule
/// core.16): a checkout added holds exactly its revision, detached, with
/// no hook run, and is clean until something is written in it; git lists
/// it at its revision; the worktrees on a branch read with no process are
/// git's own list; git keeps a lock's reason and refuses to remove a
/// locked checkout in its own words; a checkout removed leaves nothing in
/// git's worktrees, a prune lets go of a gone folder's entry and keeps a
/// locked one's, and no other ref or worktree moves.
#[test]
fn the_git_worktree_places_against_real_git() {
    let repo = Repo::new("places");
    let cand = rev(&repo.branch("cand", "main", &[("src/lib", Some("candidate\n"))]));
    repo.git(&["branch", "-D", "cand"]);
    repo.git(&["switch", "-q", "main"]);
    let at = Scratch::new("places-worktrees");
    let session = at.path().join("session");
    add_worktree(&repo, "unit/a", &session);
    std::fs::write(session.join("work"), "uncommitted\n").unwrap();
    let gone = at.path().join("gone");
    add_worktree(&repo, "unit/gone", &gone);
    std::fs::remove_dir_all(&gone).unwrap();
    let held = at.path().join("held");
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
    std::fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let others = || {
        format!(
            "{}\n{}",
            repo.git(&["for-each-ref", "--format=%(refname) %(objectname)"]),
            std::fs::read_to_string(session.join("work")).unwrap()
        )
    };
    let before = others();
    let w = GitWorktrees::new(&common);

    // Exactly the candidate, as git made it, with no hook run in it.
    let place = at.path().join("place");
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
}

/// A repository whose `bolt/x` is gated on one command, with the
/// settings, the state and a herdr of a folder of the test's own: the
/// host process its commands start is stopped as it ends, which ends its
/// runs (`a-leaked-child-fails-its-test@9a82a5147ba6`).
struct Gated {
    repo: Repo,
    home: Scratch,
}

impl Drop for Gated {
    fn drop(&mut self) {
        crate::support::guard::stop_host_processes(&self.home.path().join("state"));
    }
}

impl Gated {
    fn new(name: &str) -> Gated {
        let repo = Repo::new(name);
        repo.write(
            ".config/sluice.toml",
            "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
             [branches.\"bolt/*\"]\ntrust = [\"open\", \"sandbox\", \"container\"]\n",
        );
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "sluice's policy"]);
        repo.git(&["branch", "bolt/x", "main"]);
        let home = Scratch::short();
        std::fs::create_dir_all(home.path().join("config/sluice")).unwrap();
        std::fs::write(
            home.path().join("config/sluice/config.toml"),
            "[runs]\nmax = 2\n",
        )
        .unwrap();
        // First on the path of every command, so no round reaches the
        // host's own herdr.
        let herdr = home.path().join("bin/herdr");
        std::fs::create_dir_all(herdr.parent().unwrap()).unwrap();
        std::fs::write(&herdr, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&herdr, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        Gated { repo, home }
    }

    /// A session's worktree on `unit/<name>` off `bolt/x`, with one commit
    /// of `changes`.
    fn session(&self, name: &str, changes: &[(&str, &str)]) -> PathBuf {
        let dir = self.home.path().join(format!("s-{name}"));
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

    /// `program` in `dir`, as a session runs it: isolated, with the
    /// test's settings, state and herdr, and sluice's binaries on its path,
    /// its host process passing only when asked (135; design D14).
    fn command(&self, program: &str, dir: &Path) -> Command {
        let bin = Path::new(env!("CARGO_BIN_EXE_sluice")).parent().unwrap();
        let path = format!(
            "{}:{}:{}",
            self.home.path().join("bin").display(),
            bin.display(),
            std::env::var("PATH").unwrap()
        );
        let mut c = Command::new(program);
        crate::support::isolated(&mut c)
            .current_dir(dir)
            .env("PATH", path)
            .env("XDG_CONFIG_HOME", self.home.path().join("config"))
            .env("XDG_STATE_HOME", self.home.path().join("state"))
            .env("SLUICE_ROUND_SLEEP", "record")
            .env_remove("SLUICE_AGENT")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .stdin(Stdio::null());
        c
    }
}

/// `wt-submit`'s main path (1, 47, 50, S1; C.4, C.5 worktrunk): `wt
/// submit` runs `wt-submit`, which runs `sluice submit` from the session's
/// worktree; the head lands on the branch, the submit exits 0 saying so,
/// and the landed session's worktree is removed, as `wt merge` removes
/// it, with no place sluice made left behind.
#[test]
fn wt_submit_lands_a_session() {
    let g = Gated::new("wt-submit");
    let a = g.session("a", &[("a.txt", "a\n")]);
    let mut wt = g.command("wt", &a);
    wt.args(["submit", "bolt/x"]);
    let out = child::output(wt).unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(text(&out).contains("landed"), "{}", text(&out));
    assert_eq!(g.repo.git(&["show", "bolt/x:a.txt"]), "a");
    assert!(!a.exists(), "{}", text(&out));
    assert!(!g.repo.git(&["worktree", "list"]).contains("sluice/.places"));
}

/// The worktrunk driver's contract with real git (2, 3, 51; record 0099;
/// rule core.48): what git answers the driver in each kind of folder. A
/// worktree on a branch is its session at its head, its top level as its
/// path, every path git status holds beyond its commits; its own git
/// directory is the worktree with no path; a detached worktree is on no
/// branch and no one's; a bare clone and a git directory are the
/// worktree on the branch their `HEAD` names, with no path and nothing
/// held, a branch with no commit yet among them, and no one's while
/// `HEAD` is on no branch; the checkout on main holds what git status
/// gives.
#[test]
fn the_worktrunk_driver_against_real_git() {
    let repo = Repo::new("wt-driver");
    repo.git(&["switch", "-q", "main"]);
    let at = Scratch::new("wt-driver-worktrees");
    let driver = Worktrunk::new("h");
    let read = |f: &dyn Fn() -> anyhow::Result<()>| {
        sluice::caller::as_caller(Default::default(), f).unwrap();
    };

    // A session's worktree, holding work beyond its commits.
    let a = at.path().join("a");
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
    let d = at.path().join("d");
    add_worktree(&repo, "unit/d", &d);
    repo.git(&["-C", d.to_str().unwrap(), "switch", "-q", "--detach"]);
    read(&|| {
        assert!(driver.session(d.to_str().unwrap())?.detached);
        assert_eq!(driver.recipient(d.to_str().unwrap())?, None);
        Ok(())
    });

    // A bare clone and the repository's git directory.
    let bare = at.path().join("bare.git");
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
}
