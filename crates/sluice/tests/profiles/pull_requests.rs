//! Pull requests into a branch on GitHub (C.5 pull request, C.7
//! `pull_requests`), end to end through the real binaries: `sluice step`
//! and `wt submit` against a bare repository standing for GitHub's git
//! and a fake of GitHub's API answering from a file, on a port the system
//! picks. One test per scenario of the change's specs: intake, status and
//! submit. Needs git and wt, so it is in the check-tools tier.

#![cfg(feature = "tools")]

#[path = "../support/mod.rs"]
mod support;

#[path = "forge/github.rs"]
mod github;

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;
use sluice::profiles::github::forge::{Forge as _, Posting, Status};
use support::{Repo, Scratch};

const KEY: &[u8] = include_bytes!("forge/test-key.pem");

/// The check: fails while a file named `broken` exists, printing a
/// token-shaped line and a last line, and takes five seconds while one
/// named `slow` does. While one named `hang` names a file that does not
/// exist, it writes its process's id there and goes on until it is ended.
const CHECK: &str = "if test -e hang && ! test -e \"$(cat hang)\"; then \
                     echo $$ > \"$(cat hang)\"; exec sleep 300; fi\n\
                     if test -e slow; then sleep 5; fi\n\
                     if test -e broken; then echo GITHUB_TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123; \
                     echo it broke; fi\ntest ! -e broken\n";

/// `main` on GitHub, taking pull requests with `conditions`, the lines of
/// its `pull_requests` table.
struct OnGitHub {
    repo: Repo,
    bare: Scratch,
    config: Scratch,
    state: Scratch,
    gh: github::GitHub,
    _files: Scratch,
    /// The `[signing]` table of host `b`, whose signer the policy names
    /// beside this host's `a` (C.6; design D28).
    b_signing: String,
}

/// Its tests end while a run may go: its host process is stopped as it
/// ends, which ends the runs (`a-leaked-child-fails-its-test@9a82a5147ba6`).
impl Drop for OnGitHub {
    fn drop(&mut self) {
        support::guard::stop_host_processes(self.state.path());
    }
}

/// `policy` naming signers `a` and `b` by `keys`, and each branch's own
/// table trusting both, so every branch with a remote keeps its records
/// there (C.6; 78; design D28). A policy that names signers already is
/// left as it is.
fn signed(policy: &str, keys: &[ssh_key::PrivateKey; 2]) -> String {
    if policy.contains("[signers.") {
        return policy.to_string();
    }
    let line =
        |p: &str, k: &ssh_key::PrivateKey| format!("{p} {}", k.public_key().to_openssh().unwrap());
    let signers = format!(
        "[signers.a]\nssh = \"{}\"\n\n[signers.b]\nssh = \"{}\"\n\n",
        line("a", &keys[0]),
        line("b", &keys[1])
    );
    let lines: Vec<&str> = policy.lines().collect();
    let mut out = String::new();
    let mut named = false;
    for (i, l) in lines.iter().enumerate() {
        let table = l.starts_with("[branches.") && !l.ends_with(".pull_requests]");
        if l.starts_with("[branches.") && !named {
            out.push_str(&signers);
            named = true;
        }
        out.push_str(l);
        out.push('\n');
        if table {
            let own = lines[i + 1..]
                .iter()
                .take_while(|n| !n.starts_with('['))
                .any(|n| n.starts_with("trust"));
            if !own {
                out.push_str("trust = [\"a\", \"b\"]\n");
            }
        }
    }
    out
}

/// The `[signing]` table of signer `name`, its key `key` written to `dir`.
fn signing(name: &str, key: &ssh_key::PrivateKey, dir: &Path) -> String {
    let path = dir.join(format!("{name}.signing"));
    key.write_openssh_file(&path, ssh_key::LineEnding::LF)
        .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    format!(
        "[signing]\nsigner = \"{name}\"\nkey = {:?}\n",
        path.display().to_string()
    )
}

impl OnGitHub {
    fn new(name: &str, conditions: &str) -> OnGitHub {
        OnGitHub::checked(name, conditions, "1m", "")
    }

    /// `main` checked by `check.sh` with the time limit `timeout`, and
    /// `lines` in its table beside its remote and time limit.
    fn checked(name: &str, conditions: &str, timeout: &str, lines: &str) -> OnGitHub {
        OnGitHub::checked_policy(name, conditions, timeout, lines, "")
    }

    /// [`OnGitHub::checked`], with `extra` after its tables in the policy.
    fn checked_policy(
        name: &str,
        conditions: &str,
        timeout: &str,
        lines: &str,
        extra: &str,
    ) -> OnGitHub {
        OnGitHub::with(
            name,
            &format!(
                "[tests]\nrunner = \"command\"\ncommand = \"sh check.sh\"\n\n\
                 [branches.main]\nremote = \"origin\"\ntimeout = \"{timeout}\"\n{lines}\n\
                 [branches.main.pull_requests]\n{conditions}\n{extra}"
            ),
            &[("check.sh", CHECK)],
        )
    }

    /// `main` on GitHub under `policy`, its tree holding `files` beside it.
    /// The policy names signers `a` and `b`, with keys made for the
    /// fixture, and this host signs as `a`, so every branch with a remote
    /// keeps its records there and this host keeps `main` (C.6; 137;
    /// design D28).
    fn with(name: &str, policy: &str, files: &[(&str, &str)]) -> OnGitHub {
        OnGitHub::kept_as(name, policy, files, true)
    }

    /// [`OnGitHub::with`], the policy naming signers where `signers` says.
    fn kept_as(name: &str, policy: &str, files: &[(&str, &str)], signers: bool) -> OnGitHub {
        use ssh_key::{Algorithm, PrivateKey};
        let keys = [
            PrivateKey::random(&mut rand_core::OsRng, Algorithm::Ed25519).unwrap(),
            PrivateKey::random(&mut rand_core::OsRng, Algorithm::Ed25519).unwrap(),
        ];
        let repo = Repo::new(name);
        let policy = match signers {
            true => signed(policy, &keys),
            false => policy.to_string(),
        };
        repo.write(".config/sluice.toml", &policy);
        for (path, content) in files {
            repo.write(path, content);
        }
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "sluice's policy"]);
        let bare = repo.bare_origin();
        repo.git(&["remote", "set-url", "origin", "https://github.com/o/r.git"]);
        repo.git(&[
            "config",
            &format!("url.{}.insteadOf", bare.path().display()),
            "https://github.com/o/r.git",
        ]);
        let config = Scratch::new(&format!("{name}-config"));
        let dir = config.path().join("sluice");
        std::fs::create_dir_all(&dir).unwrap();
        let key = dir.join("app.pem");
        std::fs::write(&key, KEY).unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        std::fs::write(
            dir.join("config.toml"),
            format!(
                "{}\n[runs]\nmax = 2\n\n[forge]\napp_id = {}\nkey = {:?}\n",
                signing("a", &keys[0], &dir),
                github::APP,
                key.display().to_string()
            ),
        )
        .unwrap();
        let b_signing = signing("b", &keys[1], &dir);
        let files = Scratch::new(&format!("{name}-github"));
        let gh = github::GitHub::start(&github::file(files.path()), Some(bare.path()));
        OnGitHub {
            repo,
            bare,
            config,
            state: Scratch::new(&format!("{name}-state")),
            gh,
            _files: files,
            b_signing,
        }
    }

    /// `program` in `dir`, this setup's host. The host process its
    /// commands start passes only when asked, so the rounds that run are
    /// the ones the test's commands ask for (design D14).
    fn command(&self, program: &str, dir: &Path) -> Command {
        let bin = Path::new(env!("CARGO_BIN_EXE_sluice")).parent().unwrap();
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
        let mut c = Command::new(program);
        support::isolated(&mut c)
            .current_dir(dir)
            .env("PATH", path)
            .env("SLUICE_ROUND_SLEEP", "record")
            .env("XDG_CONFIG_HOME", self.config.path())
            .env("XDG_STATE_HOME", self.state.path())
            .env("SLUICE_FORGE_API", self.gh.url())
            .env_remove("SLUICE_AGENT")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .stdin(Stdio::null());
        c
    }

    fn sluice(&self, args: &[&str]) -> Output {
        self.command(env!("CARGO_BIN_EXE_sluice"), self.repo.dir())
            .args(args)
            .output()
            .unwrap()
    }

    /// One round of `main`, its pull requests taken in first.
    fn step(&self) {
        let said = self.round();
        assert!(!said.contains("warning"), "{said}");
    }

    /// One round of `main`, its pull requests taken in first: what it
    /// said, warnings and all. The host's interval has passed since it
    /// last asked GitHub, as it has for a test that changes GitHub as a
    /// person would and then steps.
    fn round(&self) -> String {
        self.discovery_passes();
        let out = self.sluice(&["step", "main"]);
        assert!(out.status.success(), "{}", text(&out));
        text(&out)
    }

    /// The host's `[forge] discovery` has passed since it last asked
    /// GitHub for any branch's open pull requests (136): its next pass
    /// asks.
    fn discovery_passes(&self) {
        let dir = self.state.path().join("sluice/forge/requests/o/r");
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let mut v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            v["asked"] = Value::Null;
            std::fs::write(&path, v.to_string()).unwrap();
        }
    }

    /// `main`'s submissions.
    fn subs(&self) -> Vec<Value> {
        let out = self.sluice(&["status", "main", "--json", "--all"]);
        assert!(out.status.success(), "{}", text(&out));
        let v: Value = serde_json::from_slice(&out.stdout).unwrap();
        v["submissions"].as_array().cloned().unwrap_or_default()
    }

    /// The submissions from pull request `n`.
    fn of(&self, n: u64) -> Vec<Value> {
        let place = format!("pull/{n}");
        self.subs()
            .into_iter()
            .filter(|s| s["from"]["worktree"] == place.as_str())
            .collect()
    }

    /// A branch of the repository off `main` with one commit of `changes`,
    /// pushed to GitHub; returns its head.
    fn push_branch(&self, name: &str, changes: &[(&str, Option<&str>)]) -> String {
        let head = self.repo.branch(name, "main", changes);
        self.repo
            .git(&["push", "-q", "origin", &format!("{name}:refs/heads/{name}")]);
        head
    }

    /// A person opens a pull request into `main` from `name`, a branch of
    /// the repository with one commit of `changes`; returns its number and
    /// head.
    fn by_hand(&self, name: &str, changes: &[(&str, Option<&str>)], draft: bool) -> (u64, String) {
        let head = self.push_branch(name, changes);
        let n = self
            .gh
            .forge
            .open_by("person", "main", name, &head, draft, None)
            .unwrap();
        (n, head)
    }

    /// Step until `done` holds, at most a minute.
    fn step_until(&self, what: &str, done: impl Fn(&OnGitHub) -> bool) {
        let until = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(Instant::now() < until, "never {what}: {:?}", self.subs());
            self.step();
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// GitHub's `main`.
    fn main_on_github(&self) -> String {
        github::rev(self.bare.path(), "refs/heads/main").unwrap()
    }

    /// A session's worktree on `unit/<name>` off `main`, with one commit
    /// of `changes`.
    fn session(&self, name: &str, changes: &[(&str, &str)]) -> PathBuf {
        let dir = self.worktree(name);
        self.commit_in(&dir, changes);
        dir
    }

    /// A session's worktree on `unit/<name>` off `main`, with no commit.
    fn worktree(&self, name: &str) -> PathBuf {
        self.worktree_on(name, &format!("unit/{name}"))
    }

    /// A worktree named for `name` on the new branch `branch` off `main`,
    /// with no commit.
    fn worktree_on(&self, name: &str, branch: &str) -> PathBuf {
        let dir = self.repo.dir().with_extension(format!("s-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        self.repo.git(&[
            "worktree",
            "add",
            "-q",
            "-b",
            branch,
            dir.to_str().unwrap(),
            "main",
        ]);
        dir
    }

    fn commit_in(&self, dir: &Path, changes: &[(&str, &str)]) -> String {
        for (p, c) in changes {
            std::fs::write(dir.join(p), c).unwrap();
        }
        let git = |args: &[&str]| {
            let mut a = vec!["-C", dir.to_str().unwrap()];
            a.extend(args);
            self.repo.git(&a)
        };
        git(&["add", "-A"]);
        git(&["commit", "-q", "-m", &format!("Change {}", changes[0].0)]);
        git(&["rev-parse", "HEAD"])
    }

    fn wt_submit(&self, dir: &Path, args: &[&str]) -> Output {
        self.command("wt", dir)
            .args(["submit", "main"])
            .args(args)
            .output()
            .unwrap()
    }

    /// The pull request from `head_ref`, as GitHub holds it now.
    fn pull_from(&self, head_ref: &str) -> sluice::profiles::github::forge::Pull {
        self.gh
            .forge
            .by_ref(head_ref)
            .unwrap()
            .unwrap_or_else(|| panic!("no pull request from {head_ref}"))
    }
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

// ---------------------------------------------------------------------------
// pull-request-intake
// ---------------------------------------------------------------------------

impl OnGitHub {
    /// What sluice's host process said in this host's state: its log and
    /// the log of the process before it.
    fn host_log(&self) -> String {
        let host = self.state.path().join("sluice/host");
        ["log.1", "log"]
            .iter()
            .map(|f| std::fs::read_to_string(host.join(f)).unwrap_or_default())
            .collect()
    }
}

/// forge-identity, "The host process gets a repository's token once for
/// its hour": a host process started afresh, held open with nothing in
/// play, looks at the idle repository every few seconds, each look with a
/// binding of its own that fetches the records from GitHub as the app;
/// over four looks it buys one token for o/r (record 0108 as amended
/// 2026-11-19).
#[test]
fn the_host_process_buys_a_repositorys_token_once_across_its_looks() {
    use sluice::host_process::client::Client;
    let g = OnGitHub::new("pr-one-token", "");
    g.settle();
    support::kill_host_process(g.command(env!("CARGO_BIN_EXE_sluice"), g.repo.dir()));
    let doc: Value = serde_json::from_slice(&g.sluice(&["overview", "--json"]).stdout).unwrap();
    let repository = PathBuf::from(doc["repository"].as_str().unwrap());
    // The host process the overview started ends, so the client's own,
    // which counts its git, holds the repository.
    support::kill_host_process(g.command(env!("CARGO_BIN_EXE_sluice"), g.repo.dir()));
    let bought = || {
        g.gh.calls(
            "POST",
            &format!("/app/installations/{}/access_tokens", github::INSTALLATION),
        )
    };
    let before = bought();
    let git = support::CountingGit::new();
    let client = Client::new(
        Path::new(env!("CARGO_BIN_EXE_sluice")),
        support::env_of(git.on(&mut g.command(env!("CARGO_BIN_EXE_sluice"), g.repo.dir()))),
    )
    .unwrap();
    // A subscription of no folder holds it open, and reads nothing.
    let held = client
        .subscribe(Vec::new())
        .expect("the host process starts");
    // The host process looks at the repository as it starts, and at each
    // pass asked of it, each reading fetching every
    // branch's records from GitHub as the app once, and main's again.
    let looks = || {
        git.starts()
            .iter()
            .filter(|a| a.contains(" fetch ") && a.contains("+refs/sluice/hosts/*"))
            .count()
    };
    let until = Instant::now() + Duration::from_secs(30);
    while looks() < 4 {
        assert!(
            Instant::now() < until,
            "four looks: {:?}\n{}",
            git.starts(),
            g.host_log()
        );
        // A reading that asks the remote: a pass of the repository.
        client.pass(&repository, None).unwrap();
    }
    drop(held);
    assert_eq!(bought() - before, 1, "{:?}", git.starts());
}

// ---------------------------------------------------------------------------
// pull-request-status
// ---------------------------------------------------------------------------

/// forge-identity spec, "A landing and its records pushed as the app"
/// (record 0019 as amended 2026-11-18; rule core.43): a request landed on
/// `main`, which sluice pushes to GitHub as its app, is a landing commit
/// whose author and committer are the app's bot, and so is the commit of
/// `main`'s records on `refs/sluice/state/main`.
#[test]
fn a_landing_and_its_records_name_the_apps_bot() {
    let g = OnGitHub::new("pr-landed-by-bot", "");
    let (n, _) = g.by_hand("unit/bot", &[("b.txt", Some("b\n"))], false);
    g.step_until("landed", |g| {
        g.of(n).first().is_some_and(|s| s["state"] == "landed")
    });
    let bot = format!(
        "{}[bot] <{}+{}[bot]@users.noreply.github.com> ",
        github::SLUG,
        github::BOT,
        github::SLUG
    );
    for name in ["refs/heads/main", "refs/sluice/state/main"] {
        let out = support::git_command()
            .arg("--git-dir")
            .arg(g.bare.path())
            .args(["cat-file", "-p", name])
            .output()
            .unwrap();
        let raw = String::from_utf8_lossy(&out.stdout);
        assert!(raw.contains(&format!("\nauthor {bot}")), "{name}: {raw}");
        assert!(raw.contains(&format!("\ncommitter {bot}")), "{name}: {raw}");
    }
}

/// A check that goes on until the test ends it, the first time it runs:
/// `file` is the `hang` file's content, naming `pid`, where the check
/// writes its process. Dropped, it ends that process, passed or failed,
/// so no check a test started outlives it.
struct Hang {
    pid: PathBuf,
}

impl Hang {
    fn in_repo(g: &OnGitHub) -> Hang {
        Hang {
            pid: g.repo.dir().join(".git/hang.pid"),
        }
    }

    fn file(&self) -> String {
        format!("{}\n", self.pid.display())
    }
}

impl Drop for Hang {
    fn drop(&mut self) {
        if let Ok(process) = std::fs::read_to_string(&self.pid) {
            let _ = Command::new("kill").arg(process.trim()).status();
        }
    }
}

// ---------------------------------------------------------------------------
// pull-request-submit
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// group-submit, under pull requests (125)
// ---------------------------------------------------------------------------

impl OnGitHub {
    /// The open pull request from `unit/<name>`.
    fn pull_of(&self, name: &str) -> sluice::profiles::github::forge::Pull {
        self.gh
            .forge
            .by_ref(&format!("unit/{name}"))
            .unwrap()
            .unwrap_or_else(|| panic!("no pull request from unit/{name}"))
    }
}

/// group-submit, "Stopped while both are open": a waiting act of two pull
/// requests, every condition holding, one combination at a time, the
/// first's check going on until the test ends it. Stopped with Ctrl-C
/// before either is decided, it says each one still open with the wait
/// that follows it by its number, and exits 130 (record 0130 D4).
#[test]
fn a_group_act_stopped_names_each_open_pull_requests_wait() {
    let g = OnGitHub::checked("pr-group-stopped", "", "1m", "parallel = 1\n");
    let hang = Hang::in_repo(&g);
    let ws = [
        g.session("o1", &[("hang", hang.file().as_str())]),
        g.session("o2", &[("o2.txt", "x\n")]),
    ];
    let mut args = vec!["submit", "main"];
    for w in &ws {
        args.extend(["--worktree", w.to_str().unwrap()]);
    }
    let act = g
        .command(env!("CARGO_BIN_EXE_sluice"), g.repo.dir())
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    started(&hang.pid);
    nix::sys::signal::kill(
        nix::unistd::Pid::from_raw(act.id() as i32),
        nix::sys::signal::Signal::SIGINT,
    )
    .unwrap();
    let out = act.wait_with_output().unwrap();
    let said = text(&out);
    assert_eq!(out.status.code(), Some(sluice::STOPPED), "{said}");
    let lines: Vec<&str> = said.lines().collect();
    for name in ["o1", "o2"] {
        let n = g.pull_of(name).number;
        let still = format!("still open: #{n}; sluice wait main --pull-request {n}");
        assert!(lines.contains(&still.as_str()), "{still:?} in {said}");
    }
}

// ---------------------------------------------------------------------------
// pull-request-intake, a group's pull requests (125)
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// submit-by-name: a branch sluice lands on, named from no worktree, to a
// branch that takes pull requests (124, C.5; record 0090; rule core.50)
// ---------------------------------------------------------------------------

impl OnGitHub {}

/// Until `pid` exists: the check of the submission first taken in has
/// started. It waits on the file events of `pid`'s folder, and on no
/// clock: sluice names no time within which a check starts, since a run
/// waits for room under the host's bound, which other runs on the host may
/// hold (150, rule core.49). The run's own time limit ends a check that
/// never starts (66).
fn started(pid: &Path) {
    use notify_debouncer_full::notify::{recommended_watcher, RecursiveMode, Watcher};
    let (tx, rx) = std::sync::mpsc::channel();
    let mut watcher = recommended_watcher(tx).expect("a watch of the check's folder");
    watcher
        .watch(pid.parent().unwrap(), RecursiveMode::NonRecursive)
        .expect("a watch of the check's folder");
    while !pid.exists() {
        let _ = rx.recv().expect("the watch of the check's folder ended");
    }
}

// ---------------------------------------------------------------------------
// forge-allowance: a command waits the pause out within its own limit, a
// round passes the forge's part by (134 as amended 2026-10-28; ADR 0071)
// ---------------------------------------------------------------------------

/// GitHub's words in the pause the tests leave on the host.
const SPENT: &str = "API rate limit exceeded for installation ID 7.";

impl OnGitHub {
    /// The host's state says GitHub's REST allowance for the app's
    /// installation is spent for `minutes` more, as another process on the
    /// host found: until when. The pause is kept under the account the
    /// repository is on, which names the app's one installation there
    /// (134; record 0108).
    fn spent_for(&self, minutes: i64) -> chrono::DateTime<chrono::Utc> {
        let until = chrono::Utc::now() + chrono::TimeDelta::minutes(minutes);
        let dir = self.state.path().join("sluice/forge/pauses");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(format!(
                "{}-{}-core.json",
                github::APP,
                github::repo().owner
            )),
            serde_json::json!({ "until": until, "words": SPENT, "streak": 1 }).to_string(),
        )
        .unwrap();
        until
    }
}

/// `until` as the host's clock shows it.
fn hhmm(until: chrono::DateTime<chrono::Utc>) -> String {
    until
        .with_timezone(&chrono::Local)
        .format("%H:%M")
        .to_string()
}

/// The forge-allowance spec's "A waiting submit meets the pause": stderr
/// says once until when GitHub's allowance is spent, the submit calls
/// GitHub again once it has passed, and goes on to its outcome.
#[test]
fn a_waiting_submit_waits_out_the_pause() {
    let g = OnGitHub::new("pr-spent-submit", "");
    let w = g.session("paused", &[("p.txt", "p\n")]);
    let until = g.spent_for(20);
    let out = g
        .command(env!("CARGO_BIN_EXE_sluice"), &w)
        .args(["submit", "main"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(sluice::LANDED), "{}", text(&out));
    let stderr = String::from_utf8_lossy(&out.stderr);
    let said = format!(
        "sluice: GitHub's allowance of calls is spent until {}; waiting: {SPENT}",
        hhmm(until)
    );
    assert_eq!(stderr.matches(&said).count(), 1, "{stderr}");
    assert!(!String::from_utf8_lossy(&out.stdout).contains("allowance"));
    // 135 (design D9): the host process landed what the submit opened
    // once the pause was waited out; it asks GitHub nothing while the
    // pause stands, so the request reads merged at its next call.
    let n = g.pull_from("unit/paused").number;
    assert_eq!(g.of(n)[0]["state"], "landed", "{:?}", g.subs());
}

// ---------------------------------------------------------------------------
// forge-reads: the open pull requests asked for at the host's interval, a
// pull request read again only once it moved, and posted on only when what
// sluice says changed (136)
// ---------------------------------------------------------------------------

impl OnGitHub {
    /// Two rounds of `main`: the first writes the branch's records, which
    /// the second's asking reads as a move; after them nothing on the host
    /// moves.
    fn settle(&self) {
        self.step();
        self.step();
    }

    /// How many times pull request `n` itself was read.
    fn pull_reads(&self, n: u64) -> usize {
        let path = format!("/repos/o/r/pulls/{n}");
        self.gh
            .fake
            .requests()
            .iter()
            .filter(|r| r.method == "GET" && r.path == path)
            .count()
    }

    /// How many times sluice's own check runs on `head` were read back.
    fn posted_reads(&self, head: &str) -> usize {
        self.gh.calls(
            "GET",
            &format!("/repos/o/r/commits/{head}/check-runs?app_id"),
        )
    }
}

/// Another host over `main`'s remote and GitHub: its own clone, config and
/// state, its name among its peers given (137).
struct Other<'a> {
    g: &'a OnGitHub,
    repo: Repo,
    config: Scratch,
    state: Scratch,
}

/// Another host's tests end while its run may go: its host process is
/// stopped as it ends, which ends the runs.
impl Drop for Other<'_> {
    fn drop(&mut self) {
        support::guard::stop_host_processes(self.state.path());
    }
}

impl OnGitHub {
    /// This host is called `name` among its peers, with `lines` more in
    /// its `[peers]` table, in place of a `[peers]` table it has.
    fn named(&self, name: &str, lines: &str) {
        let path = self.config.path().join("sluice/config.toml");
        let text = std::fs::read_to_string(&path).unwrap();
        let text = match text.find("[peers]\n") {
            Some(at) => {
                let rest = &text[at + "[peers]\n".len()..];
                let end = rest
                    .find("\n[")
                    .map_or(text.len(), |e| at + "[peers]\n".len() + e + 1);
                format!("{}{}", &text[..at], &text[end..])
            }
            None => text,
        };
        std::fs::write(
            &path,
            format!("[peers]\nname = \"{name}\"\n{lines}\n{text}"),
        )
        .unwrap();
    }

    /// Another host, called `name` among its peers with `lines` more in its
    /// `[peers]` table, and `config` first in its config, over the same
    /// remote and GitHub. Host `b` signs as the policy's signer `b` where
    /// `config` names no `[signing]` (design D28).
    fn other(&self, name: &str, lines: &str, config: &str) -> Other<'_> {
        let config = match (name, config.contains("[signing]")) {
            ("b", false) => format!("{}\n{config}", self.b_signing),
            _ => config.to_string(),
        };
        let config = config.as_str();
        let repo = Repo::clone_of(self.bare.path(), &format!("{name}-host"));
        repo.git(&["remote", "set-url", "origin", "https://github.com/o/r.git"]);
        repo.git(&[
            "config",
            &format!("url.{}.insteadOf", self.bare.path().display()),
            "https://github.com/o/r.git",
        ]);
        let theirs = Scratch::new(&format!("{name}-host-config"));
        let dir = theirs.path().join("sluice");
        std::fs::create_dir_all(&dir).unwrap();
        let ours = std::fs::read_to_string(self.config.path().join("sluice/config.toml")).unwrap();
        // This host's [forge] table, its key among them, and nothing of its
        // [peers] or [signing] tables.
        let forge = &ours[ours.find("[runs]").unwrap()..];
        std::fs::write(
            dir.join("config.toml"),
            format!("{config}\n[peers]\nname = \"{name}\"\n{lines}\n{forge}"),
        )
        .unwrap();
        Other {
            g: self,
            repo,
            config: theirs,
            state: Scratch::new(&format!("{name}-host-state")),
        }
    }
}

impl Other<'_> {
    /// As [`OnGitHub::command`], on this host.
    fn command(&self, program: &str, dir: &Path) -> Command {
        let bin = Path::new(env!("CARGO_BIN_EXE_sluice")).parent().unwrap();
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
        let mut c = Command::new(program);
        support::isolated(&mut c)
            .current_dir(dir)
            .env("PATH", path)
            .env("SLUICE_ROUND_SLEEP", "record")
            .env("XDG_CONFIG_HOME", self.config.path())
            .env("XDG_STATE_HOME", self.state.path())
            .env("SLUICE_FORGE_API", self.g.gh.url())
            .env_remove("SLUICE_AGENT")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .stdin(Stdio::null());
        c
    }

    /// `sluice <args>` in `dir`, its pauses skipped and its clock moved on
    /// by each.
    fn skipping(&self, dir: &Path, args: &[&str]) -> Output {
        self.command(env!("CARGO_BIN_EXE_sluice"), dir)
            .env("SLUICE_ROUND_SLEEP", "record")
            .args(args)
            .output()
            .unwrap()
    }

    /// `sluice run` of `rounds` passes, its HEAD on `main` so it serves the
    /// branches the policy turns pull requests on for.
    fn run(&self, rounds: &str) -> String {
        self.repo.git(&["symbolic-ref", "HEAD", "refs/heads/main"]);
        let out = self.skipping(self.repo.dir(), &["run", "--rounds", rounds]);
        assert!(out.status.success(), "{}", text(&out));
        text(&out)
    }
}

/// request-intake-host, "An older mark": a mark an older sluice left on
/// the remote names host C, and the host that keeps main takes `#12` in
/// all the same, reading nothing of the mark and fetching it nowhere
/// (design D23).
#[test]
fn an_older_mark_is_read_by_nothing() {
    let g = OnGitHub::new("intake-older-mark", "");
    g.named("a", "");
    let tree = g
        .repo
        .git(&["hash-object", "-t", "tree", "-w", "/dev/null"]);
    let said = "{\"host\":\"c\",\"holder\":\"driver\",\"sluice\":\"0.90.0\"}";
    let commit = g.repo.git(&["commit-tree", &tree, "-m", said]);
    g.repo.git(&[
        "push",
        "-q",
        "origin",
        &format!("{commit}:refs/sluice/intake/main"),
    ]);
    let (n, _) = g.by_hand("unit/older", &[("o.txt", Some("o\n"))], false);
    g.step();
    assert_eq!(g.lead().as_deref(), Some("a"));
    assert_eq!(g.of(n).len(), 1, "taken in");
    assert_eq!(g.of(n)[0]["from"]["worktree"], format!("pull/{n}"));
    let fetched = g
        .repo
        .git(&["for-each-ref", "refs/sluice-fetched/origin/intake/"]);
    assert_eq!(fetched, "", "the mark is fetched nowhere");
    assert_eq!(
        github::rev(g.bare.path(), "refs/sluice/intake/main").as_deref(),
        Some(commit.as_str()),
        "nor deleted"
    );
}

impl OnGitHub {
    /// The host main's records on the remote name as keeping it (72, 137;
    /// design D25); `None` where none does.
    fn lead(&self) -> Option<String> {
        let out = Command::new("git")
            .args(["--git-dir", self.bare.path().to_str().unwrap()])
            .args(["show", "refs/sluice/state/main:branch.json"])
            .output()
            .unwrap();
        let doc: Value = serde_json::from_slice(&out.stdout).ok()?;
        doc["lead"].as_str().map(str::to_string)
    }
}

impl OnGitHub {
    /// This host's next follow of pull request `n` into `main` reads it
    /// from GitHub, as if no process of the host had read it within a
    /// quarter of `discovery` (D4).
    fn follow_due(&self, n: u64) {
        let path = self.state.path().join("sluice/forge/follows/o/r/main.json");
        let mut v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        v["requests"][n.to_string()]["read_at"] = Value::Null;
        std::fs::write(&path, v.to_string()).unwrap();
    }

    /// sluice's check on `head` as another host's sluice left it, on
    /// GitHub alone: `status`, `title` and `summary`. Host A's next follow
    /// of pull request `n` reads it.
    fn posted_elsewhere(&self, n: u64, head: &str, status: Status, title: &str, summary: &str) {
        let posting = Posting {
            status,
            title: title.into(),
            summary: summary.into(),
            text: None,
        };
        self.gh
            .forge
            .post_named(&github::repo(), head, "sluice", None, &posting)
            .unwrap();
        self.follow_due(n);
    }
}

// ---------------------------------------------------------------------------
// submission-wait: a wait across hosts names where its pull request stands
// (137, design D2 and D5)
// ---------------------------------------------------------------------------

impl OnGitHub {
    /// Host B keeps main, its pass having run first, and this host, called
    /// `a`, opened a pull request from its session `name` by `wt submit
    /// --no-wait`: the session's worktree, and the pull request.
    fn opened_here_held_by_b(
        &self,
        name: &str,
    ) -> (PathBuf, sluice::profiles::github::forge::Pull) {
        self.named("a", "");
        self.other("b", "", "").run("1");
        let file = format!("{name}.txt");
        let w = self.session(name, &[(file.as_str(), "x\n")]);
        let out = self.wt_submit(&w, &["--no-wait"]);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        (w, self.pull_from(&format!("unit/{name}")))
    }
}

/// sluice's check on a pull request's head as host B posts it while B
/// holds the request as `submission`, next on main.
fn queued_on_b(submission: u64) -> Posting {
    let block = serde_json::json!({
        "host": "b", "taken_in": true, "submission": submission, "state": "queued",
        "ahead": [], "waits_for": [],
    });
    Posting {
        status: Status::Queued,
        title: "queued: next on main".into(),
        summary: format!(
            "Submission {submission} on b.\n\n\
             In main's queue; it lands once its combination passes.\n\n\
             <!-- sluice:queue {block} -->"
        ),
        text: None,
    }
}

impl OnGitHub {
    /// sluice's check on `head`, pull request `n`'s, as host B posts it
    /// while B holds the request as `submission`; host A's next follow of
    /// it reads it.
    fn held_there(&self, n: u64, head: &str, submission: u64) {
        let p = queued_on_b(submission);
        self.posted_elsewhere(n, head, p.status, &p.title, &p.summary);
    }
}

// ---------------------------------------------------------------------------
// request-intake-host: status shows each followed request as the taking
// host's (137, design D2 and D5)
// ---------------------------------------------------------------------------

impl OnGitHub {
    /// `sluice status main --json` on this host, which succeeds: its
    /// document.
    fn status_document(&self) -> Value {
        let out = self.sluice(&["status", "main", "--json"]);
        assert!(out.status.success(), "{}", text(&out));
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", text(&out)))
    }
}

/// The one `pull_requests` row of a status document, pull request `n`'s.
fn row_of(doc: &Value, n: u64) -> &Value {
    let rows = doc["pull_requests"]
        .as_array()
        .unwrap_or_else(|| panic!("{doc}"));
    assert_eq!(rows.len(), 1, "{doc}");
    assert_eq!(rows[0]["pull_request"], n, "{doc}");
    &rows[0]
}

// ---------------------------------------------------------------------------
// overview: a branch lists the pull requests another host takes in that
// this host follows (137, design D5)
// ---------------------------------------------------------------------------

/// overview, "A watch reads none of them itself": `sluice overview --json
/// --watch` is host A's reader while A follows its pull request, which
/// host B holds, and nothing else on A runs. Its documents carry the
/// request's row as A last kept it, and carry it again once what A keeps
/// of it moves; the watch reads nothing from GitHub itself, and the host
/// process's reading reads the row that fell due at the host's one pace,
/// no more than four times a minute (core.31; design D25).
#[test]
fn a_watch_reads_no_followed_request_itself() {
    let g = OnGitHub::new("overview-watch-there", "");
    let (_w, pull) = g.opened_here_held_by_b("watched");
    let n = pull.number;
    g.held_there(n, &pull.head, 1406);
    // A status reads it from GitHub, so A keeps its check; then the row is
    // due again, so a process that asked GitHub would ask at once.
    assert_eq!(row_of(&g.status_document(), n)["queue"]["submission"], 1406);
    g.follow_due(n);
    let (pulls, checks) = (g.pull_reads(n), g.posted_reads(&pull.head));
    let mut watch = g
        .command(env!("CARGO_BIN_EXE_sluice"), g.repo.dir())
        .args(["overview", "--json", "--watch"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = std::io::BufReader::new(watch.stdout.take().unwrap());
    let (send, lines) = std::sync::mpsc::channel::<Value>();
    std::thread::spawn(move || {
        use std::io::BufRead as _;
        for line in stdout.lines().map_while(Result::ok) {
            let Ok(doc) = serde_json::from_str(&line) else {
                continue;
            };
            if send.send(doc).is_err() {
                break;
            }
        }
    });
    // The first document whose row for the request `holds` says so.
    let row_until = |holds: &dyn Fn(&Value) -> bool| -> Value {
        let until = Instant::now() + Duration::from_secs(30);
        let mut seen = Vec::new();
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            let Ok(doc) = lines.recv_timeout(left) else {
                break;
            };
            let row = doc["branches"]
                .as_array()
                .and_then(|b| b.iter().find(|b| b["branch"] == "main"))
                .and_then(|m| m["pull_requests"].as_array())
                .and_then(|rows| rows.iter().find(|r| r["pull_request"] == n))
                .cloned();
            match row {
                Some(row) if holds(&row) => return row,
                _ => seen.push(doc),
            }
        }
        panic!("no such row: {seen:?}");
    };
    let row = row_until(&|r| r["queue"]["submission"] == 1406);
    assert_eq!(row["state"], "queued: next on main", "{row}");
    // What A keeps of it moves, as another process's read would move it:
    // the next document carries it.
    let path = g.state.path().join("sluice/forge/follows/o/r/main.json");
    let mut kept: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    kept["requests"][n.to_string()]["title"] = "Renamed while watched".into();
    std::fs::write(&path, kept.to_string()).unwrap();
    row_until(&|r| r["title"] == "Renamed while watched");
    // A few ticks more, the row still due.
    std::thread::sleep(Duration::from_secs(3));
    let _ = watch.kill();
    let out = watch.wait_with_output().unwrap();
    assert!(g.pull_reads(n) - pulls <= 4, "{}", text(&out));
    assert!(g.posted_reads(&pull.head) - checks <= 4, "{}", text(&out));
    assert!(g.of(n).is_empty(), "A took nothing in");
}

// ---------------------------------------------------------------------------
// forge-reads: one query reads a branch's open pull requests whole, and a
// refused one falls back to the reads per pull request (136; rule core.32)
// ---------------------------------------------------------------------------

/// An address that refuses each call: a command run with it as
/// `SLUICE_FORGE_API` that read the forge itself would fail.
const REFUSING: &str = "http://127.0.0.1:9";

/// resident-changes, "A submit to a branch that takes pull requests" (the
/// change `sluice-host-makes-each-change`, design D2): with `sluice host`
/// running on the test's forge, `sluice submit main --no-wait` run with
/// `SLUICE_FORGE_API` naming an address that refuses each call exits 0 as
/// it did, and the forge holds an open request from the worktree's branch,
/// marked ready, the remote the worktree's head on that branch.
fn a_submit_to_a_branch_that_takes_pull_requests_reads_no_forge() {
    let g = OnGitHub::new("pr-submit-no-forge", "");
    let w = g.session("nf", &[("nf.txt", "nf\n")]);
    // `sluice host`, started on the test's forge and kept running by a
    // watch's connection, so the submit meets it and starts none of its
    // own on the refusing address however long the submit takes to come.
    let mut watch = g
        .command(env!("CARGO_BIN_EXE_sluice"), g.repo.dir())
        .args(["overview", "--json", "--watch"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut first = String::new();
    std::io::BufRead::read_line(
        &mut std::io::BufReader::new(watch.stdout.as_mut().unwrap()),
        &mut first,
    )
    .unwrap();
    assert!(!first.is_empty(), "the watch saw no host process");
    let out = g
        .command(env!("CARGO_BIN_EXE_sluice"), &w)
        .env("SLUICE_FORGE_API", REFUSING)
        .args(["submit", "main", "--no-wait", "--json"])
        .output()
        .unwrap();
    let _ = watch.kill();
    let _ = watch.wait();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let doc: Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", text(&out)));
    let pull = g.pull_from("unit/nf");
    assert_eq!(doc["pull_request"], pull.number, "{doc}");
    assert!(pull.open, "{pull:?}");
    assert!(!pull.draft, "{pull:?}");
    let head = g
        .repo
        .git(&["-C", w.to_str().unwrap(), "rev-parse", "HEAD"]);
    assert_eq!(pull.head, head);
    assert_eq!(
        github::rev(g.bare.path(), "refs/heads/unit/nf").as_deref(),
        Some(head.as_str())
    );
}

/// resident-changes, "A wait on a request that lands" (design D2): with
/// request `#n` open into `main`, `sluice wait main --pull-request <n>` run
/// with `SLUICE_FORGE_API` naming an address that refuses each call prints
/// the landing, as a wait printed it, once `sluice host` lands the request,
/// and exits 0.
fn a_wait_on_a_request_that_lands_reads_no_forge() {
    let g = OnGitHub::new("pr-wait-no-forge", "");
    let w = g.session("wl", &[("wl.txt", "wl\n")]);
    let out = g
        .command(env!("CARGO_BIN_EXE_sluice"), &w)
        .args(["submit", "main", "--no-wait"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    let n = g.pull_from("unit/wl").number.to_string();
    let out = g
        .command(env!("CARGO_BIN_EXE_sluice"), g.repo.dir())
        .env("SLUICE_FORGE_API", REFUSING)
        .args(["wait", "main", "--pull-request", &n, "--timeout", "2m"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(sluice::LANDED), "{}", text(&out));
    let landed = g.main_on_github();
    assert!(
        text(&out).contains(&format!("landed as {}", &landed[..7])),
        "{}",
        text(&out)
    );
}

/// A branch that takes pull requests, through the real `sluice host`: a
/// submit to it and a wait on a request that lands each read no forge of
/// their own.
#[test]
fn a_pull_requests_branch_through_sluice_host() {
    a_submit_to_a_branch_that_takes_pull_requests_reads_no_forge();
    a_wait_on_a_request_that_lands_reads_no_forge();
}
