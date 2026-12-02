//! A branch whose shared copy lives on a remote, end to end through
//! `sluice submit`, `sluice step` and `sluice run` (C.4 pushed refs, C.7
//! `remote`). A bare repository on this host is the remote: git leases,
//! refuses and fetches against it as against a forge. A `receivepack`
//! wrapper on the remote times what happens around one push: another
//! clone's push, a stop after it, an unreachable remote. Needs git, so it
//! is in the check-tools tier.

#![cfg(feature = "tools")]

#[path = "support/mod.rs"]
mod support;

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use support::{Repo, Scratch};

fn policy(remote: &str) -> String {
    format!(
        "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
         [branches.main]\ntimeout = \"1m\"\nremote = \"{remote}\"\n\n\
         [branches.\"bolt/*\"]\ntimeout = \"1m\"\nremote = \"{remote}\"\n"
    )
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

struct Setup {
    repo: Repo,
    origin: Scratch,
    sessions: Scratch,
    config: Scratch,
    /// The host's state, the setup's own, so another agent's runs on this
    /// host never take the bound its rounds start under (71).
    state: Scratch,
    /// The git every command it runs starts, counting its starts (129).
    git: support::CountingGit,
}

impl Setup {
    /// A repository whose `main` lives on `origin`, a bare repository,
    /// under a policy naming `remote`.
    fn new(name: &str, remote: &str) -> Setup {
        Setup::with(name, &policy(remote))
    }

    /// As [`Setup::signed`], each branch of `trusting`, `main` or
    /// `bolt/*`, trusting the signer, so its results count (78).
    fn signing(name: &str, trusting: &[&str]) -> Setup {
        use ssh_key::{Algorithm, LineEnding, PrivateKey};
        let key = PrivateKey::random(&mut rand_core::OsRng, Algorithm::Ed25519).unwrap();
        let line = format!("a {}", key.public_key().to_openssh().unwrap());
        let mut policy = policy("origin").replace(
            "[branches.main]\n",
            &format!("[signers.a]\nssh = \"{line}\"\n\n[branches.main]\n"),
        );
        for b in trusting {
            let table = match b.contains('*') {
                true => format!("[branches.\"{b}\"]\n"),
                false => format!("[branches.{b}]\n"),
            };
            policy = policy.replace(&table, &format!("{table}trust = [\"a\"]\n"));
        }
        let s = Setup::with(name, &policy);
        let path = s.config.path().join("signing");
        key.write_openssh_file(&path, LineEnding::LF).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::fs::create_dir_all(s.config.path().join("sluice")).unwrap();
        std::fs::write(
            s.config.path().join("sluice/config.toml"),
            format!(
                "[signing]\nsigner = \"a\"\nkey = {:?}\n\n[peers]\nname = \"{name}\"\n",
                path.display().to_string()
            ),
        )
        .unwrap();
        s
    }

    fn with(name: &str, policy: &str) -> Setup {
        let repo = Repo::new(name);
        repo.write(".config/sluice.toml", policy);
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "sluice's policy"]);
        let origin = repo.bare_origin();
        Setup {
            repo,
            origin,
            sessions: Scratch::new(&format!("{name}-sessions")),
            config: Scratch::new(&format!("{name}-config")),
            state: Scratch::new(&format!("{name}-state")),
            git: support::CountingGit::new(),
        }
    }

    /// The binary in `dir`, this setup's host. The host process its
    /// commands start passes only when asked, so the rounds that run are
    /// the ones the test's commands ask for (design D14).
    fn command(&self, dir: &Path) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_sluice"));
        support::isolated(&mut c)
            .current_dir(dir)
            .env("SLUICE_ROUND_SLEEP", "record")
            .env("XDG_CONFIG_HOME", self.config.path())
            .env("XDG_STATE_HOME", self.state.path())
            .env_remove("SLUICE_AGENT")
            .env_remove("SLUICE_OTEL")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .stdin(Stdio::null());
        self.git.on(&mut c);
        c
    }

    fn sluice(&self, args: &[&str]) -> Output {
        self.command(self.repo.dir()).args(args).output().unwrap()
    }

    /// A session on `unit/<name>` off the local `main`, with one commit
    /// of its own file, submitted without waiting.
    fn submit(&self, name: &str) {
        let out = self.try_submit(name);
        assert!(out.status.success(), "{}", text(&out));
    }

    fn try_submit(&self, name: &str) -> Output {
        self.submit_to(name, "main", "main")
    }

    /// A session on `unit/<name>` cut from `base`, with one commit of its
    /// own file, submitted to `branch` without waiting.
    fn submit_to(&self, name: &str, base: &str, branch: &str) -> Output {
        self.submit_files(name, base, branch, &[])
    }

    /// As [`Setup::submit_to`], the commit also writing `files`.
    fn submit_files(&self, name: &str, base: &str, branch: &str, files: &[(&str, &str)]) -> Output {
        let dir: PathBuf = self.sessions.path().join(name);
        self.repo.git(&[
            "worktree",
            "add",
            "-q",
            "-b",
            &format!("unit/{name}"),
            dir.to_str().unwrap(),
            base,
        ]);
        std::fs::write(dir.join(format!("{name}.txt")), name).unwrap();
        for (path, content) in files {
            std::fs::write(dir.join(path), content).unwrap();
        }
        let git = |args: &[&str]| {
            let mut a = vec!["-C", dir.to_str().unwrap()];
            a.extend(args);
            self.repo.git(&a)
        };
        git(&["add", "-A"]);
        git(&["commit", "-q", "-m", name]);
        self.command(&dir)
            .args(["submit", branch, "--no-wait", "--json"])
            .output()
            .unwrap()
    }

    fn status(&self) -> serde_json::Value {
        let out = self.sluice(&["status", "main", "--json", "--all"]);
        assert!(out.status.success(), "{}", text(&out));
        serde_json::from_slice(&out.stdout).unwrap()
    }

    fn states(&self) -> Vec<String> {
        self.status()["submissions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["state"].as_str().unwrap().to_string())
            .collect()
    }

    /// Step `main` until every submission is out of the queue.
    fn step_until_out(&self) {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let out = self.sluice(&["step", "main"]);
            assert!(out.status.success(), "{}", text(&out));
            if self
                .states()
                .iter()
                .all(|s| ["landed", "failed", "withdrawn"].contains(&s.as_str()))
            {
                return;
            }
            assert!(Instant::now() < deadline, "{}", self.status());
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The remote's refs, name and revision, as another host sees them.
    fn remote_refs(&self) -> Vec<String> {
        let out = support::git_command()
            .arg("--git-dir")
            .arg(self.origin.path())
            .args(["for-each-ref", "--format=%(refname) %(objectname)"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(String::from)
            .collect()
    }

    fn remote_main(&self) -> String {
        let out = support::git_command()
            .arg("--git-dir")
            .arg(self.origin.path())
            .args(["rev-parse", "refs/heads/main"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }
}

/// C.4: three submissions land on the remote's `main` through `sluice
/// run`; the local `main` follows, and nothing else reaches the remote.
#[test]
fn submissions_land_on_the_remote_through_run() {
    let s = Setup::new("remote-run", "origin");
    let before: Vec<String> = s
        .remote_refs()
        .into_iter()
        .filter(|r| !r.starts_with("refs/heads/main "))
        .collect();
    for n in ["a", "b", "c"] {
        s.submit(n);
    }
    let out = s.sluice(&["run", "--rounds", "8"]);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(s.states(), ["landed"; 3], "{}", s.status());
    let main = s.remote_main();
    assert_eq!(s.repo.rev("main"), main);
    for n in ["a", "b", "c"] {
        s.repo.git(&["cat-file", "-e", &format!("{main}:{n}.txt")]);
    }
    let after: Vec<String> = s
        .remote_refs()
        .into_iter()
        .filter(|r| !r.starts_with("refs/heads/main "))
        .collect();
    assert_eq!(after, before);
}

/// A bolt whose policy names a remote that has no such branch is refused,
/// saying how to make it; sluice makes it there, a submission lands on it,
/// and once the bolt has landed on `main` sluice deletes it there and
/// its tracking ref here (branches-1 104, 105). What sluice says of a
/// bolt made twice or removed before it landed is `tests/cli.rs`'s
/// `a_bolt_is_made_landed_on_and_deleted`.
#[test]
fn a_bolt_is_made_landed_on_and_deleted_on_its_remote() {
    let s = Setup::new("remote-bolt-life", "origin");
    s.repo.git(&["branch", "bolt/x", "main"]);
    let out = s.submit_to("a", "bolt/x", "bolt/x");
    assert!(!out.status.success(), "{}", text(&out));
    assert!(
        text(&out).contains("bolt/x is not on origin; make it with sluice branch create bolt/x"),
        "{}",
        text(&out)
    );
    let out = s.sluice(&["branch", "create", "bolt/x", "--from", "main", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let made: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(made["created"], s.remote_main());
    assert_eq!(remote_rev(&s, "refs/heads/bolt/x"), s.remote_main());

    let out = s
        .command(&s.sessions.path().join("a"))
        .args(["submit", "bolt/x", "--no-wait", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let out = s.sluice(&["run", "--rounds", "8"]);
    assert!(out.status.success(), "{}", text(&out));
    let bolt = remote_rev(&s, "refs/heads/bolt/x");
    s.repo.git(&["cat-file", "-e", &format!("{bolt}:a.txt")]);

    // The bolt lands on main, submitted from a branch at its revision.
    let out = s.submit_to("land", "origin/bolt/x", "main");
    assert!(out.status.success(), "{}", text(&out));
    let out = s.sluice(&["run", "--rounds", "8"]);
    assert!(out.status.success(), "{}", text(&out));

    let out = s.sluice(&["branch", "delete", "bolt/x"]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(!s
        .remote_refs()
        .iter()
        .any(|r| r.starts_with("refs/heads/bolt/x ")));
    for gone in ["refs/heads/bolt/x", "refs/remotes/origin/bolt/x"] {
        let out = s.repo.git_raw(&["rev-parse", "--verify", "-q", gone]);
        assert!(!out.status.success(), "{gone} is still here");
    }
}

fn remote_rev(s: &Setup, name: &str) -> String {
    let out = support::git_command()
        .arg("--git-dir")
        .arg(s.origin.path())
        .args(["rev-parse", name])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A branch whose policy this sluice refuses is refused alone (26, S64).
mod refused_alone {
    use super::*;

    /// The id a `submit --no-wait --json` answered with.
    fn id(out: &Output) -> String {
        assert!(out.status.success(), "{}", text(out));
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        v["id"].to_string()
    }

    /// The host's own `branch` moved, past the protection, to a commit
    /// whose policy is `edit` of the one it holds. The commit is made in a
    /// worktree of its own, so the repository's HEAD still names its
    /// default branch.
    fn own_policy(s: &Setup, branch: &str, edit: impl Fn(&str) -> String) {
        let dir = s
            .sessions
            .path()
            .join(format!("refused-{}", branch.replace('/', "-")));
        let dir = dir.to_str().unwrap();
        s.repo
            .git(&["worktree", "add", "-q", "--detach", dir, branch]);
        let policy = Path::new(dir).join(".config/sluice.toml");
        let text = std::fs::read_to_string(&policy).unwrap();
        std::fs::write(&policy, edit(&text)).unwrap();
        s.repo
            .git(&["-C", dir, "commit", "-q", "-am", "a refused policy"]);
        let at = s.repo.git(&["-C", dir, "rev-parse", "HEAD"]);
        s.repo.git(&[
            "-c",
            "core.hooksPath=/dev/null",
            "update-ref",
            &format!("refs/heads/{branch}"),
            &at,
        ]);
    }

    /// The record a `sluice wait --json` ended with.
    fn waited(out: &Output) -> serde_json::Value {
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(out)))
    }

    /// 26: the host's own `main`, the default branch, holds a policy this
    /// sluice refuses where the routing reads it, `main`'s remote no
    /// remote's name (record 0069), while the state is on origin and this
    /// host has read it before. The branches are listed all the same:
    /// `sluice wait` on a submission to `bolt/a` follows it to its
    /// landing, and the overview shows `main` with its refusal and `bolt/a`
    /// whole.
    #[test]
    fn a_refused_main_hides_no_branch_this_host_has_read() {
        let s = Setup::signing("refused-alone-main", &["main", "bolt/*"]);
        s.submit("m");
        s.step_until_out();
        assert_eq!(s.states(), ["landed"]);
        s.repo.git(&["branch", "bolt/a", "main"]);
        s.repo
            .git(&["push", "-q", "origin", "bolt/a:refs/heads/bolt/a"]);
        s.repo.git(&["fetch", "-q", "origin"]);
        let on_bolt = id(&s.submit_to("a", "bolt/a", "bolt/a"));
        own_policy(&s, "main", |p| {
            p.replacen("remote = \"origin\"", "remote = 1", 1)
        });
        let out = s.sluice(&["status", "main"]);
        assert!(!out.status.success(), "main still reads: {}", text(&out));

        let out = s.sluice(&["wait", &on_bolt, "--json", "--timeout", "2m"]);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        let v = waited(&out);
        assert_eq!(v["id"].to_string(), on_bolt, "{v}");
        assert_eq!(v["state"], "landed", "{v}");

        let out = s.sluice(&["overview", "--json"]);
        assert!(out.status.success(), "{}", text(&out));
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let part = |name: &str| {
            v["branches"]
                .as_array()
                .unwrap()
                .iter()
                .find(|b| b["branch"] == name)
                .cloned()
                .unwrap_or_else(|| panic!("{name} in {v}"))
        };
        assert!(
            part("main")["unread"]
                .as_str()
                .is_some_and(|w| w.contains("remote must be the name of a git remote")),
            "{v}"
        );
        assert!(part("bolt/a").get("unread").is_none(), "{v}");
    }
}

/// resident-changes, "A branch made on its remote" (the change
/// `sluice-host-makes-each-change`, design D1): with `sluice host`
/// running, `sluice branch create bolt/x --from main`, where the policy
/// names `origin` for `bolt/x`, exits 0 and `origin` holds `bolt/x` at
/// `main`'s revision; the command ran no git but the upkeep of the branch
/// protection's hook.
#[test]
fn a_branch_made_on_its_remote_runs_no_git() {
    let s = Setup::new("remote-branch-no-git", "origin");
    // `sluice host`, started by a read.
    let out = s.sluice(&["status", "main"]);
    assert!(out.status.success(), "{}", text(&out));
    let before = s.git.parented().len();
    let child = s
        .command(s.repo.dir())
        .args(["branch", "create", "bolt/x", "--from", "main", "--json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let pid = child.id();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let made: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(made["created"], s.remote_main());
    assert_eq!(remote_rev(&s, "refs/heads/bolt/x"), s.remote_main());
    let own: Vec<String> = s.git.parented()[before..]
        .iter()
        .filter(|(p, args)| {
            *p == pid
                && !args.contains(" rev-parse --path-format=absolute ")
                && !args.contains(" worktree list --porcelain")
        })
        .map(|(_, a)| a.clone())
        .collect();
    assert!(own.is_empty(), "the command ran git: {own:?}");
}
