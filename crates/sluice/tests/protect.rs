//! Branch protection with the hook installed by `sluice protect`, against
//! the git command: section 2's acceptance tests in
//! `docs/plans/phase-1-integrations.md`. Needs git, so it is in the
//! check-tools tier.

#![cfg(feature = "tools")]

mod support;

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sluice::host_process::client::Client;
use sluice::host_process::protocol::{Added, FollowKind};

use support::{Repo, Scratch};

const POLICY: &str = "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
[branches.\"bolt/*\"]\ntrust = [\"open\", \"sandbox\", \"container\"]\n";

fn sluice() -> &'static str {
    env!("CARGO_BIN_EXE_sluice")
}

/// A repository whose policy protects `bolt/*`, with `bolt/x`, a work
/// branch `unit/a` one commit ahead of it, a worktree on `bolt/x`, and
/// the hook installed.
fn protected(name: &str) -> (Repo, PathBuf) {
    protected_with(name, POLICY)
}

/// [`protected`], under `policy`.
fn protected_with(name: &str, policy: &str) -> (Repo, PathBuf) {
    let repo = Repo::new(name);
    repo.write(".config/sluice.toml", policy);
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "policy"]);
    repo.git(&["branch", "bolt/x", "main"]);
    repo.branch("unit/a", "main", &[("a.txt", Some("a\n"))]);
    let held = repo.dir().with_extension("bolt");
    let _ = std::fs::remove_dir_all(&held);
    let out = sl(&repo, &["protect"]);
    assert!(out.status.success(), "{}", text(&out));
    repo.git(&["worktree", "add", "-q", held.to_str().unwrap(), "bolt/x"]);
    (repo, held)
}

fn sl(repo: &Repo, args: &[&str]) -> Output {
    support::isolated(&mut Command::new(sluice()))
        .current_dir(repo.dir())
        .args(args)
        .env("XDG_CONFIG_HOME", repo.dir().join(".git/no-config"))
        // The test's own state folder, which its host process keeps.
        .env("XDG_STATE_HOME", repo.dir().join(".git/no-state"))
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// git in `dir`, as a session runs it.
fn git_in(repo: &Repo, dir: &Path, args: &[&str]) -> Output {
    let mut a = vec!["-C", dir.to_str().unwrap()];
    a.extend(args);
    repo.git_raw(&a)
}

/// The `protected` lines of `bolt/x`'s log: one for each cause, at its
/// first refusal (148).
fn protected_events(repo: &Repo) -> Vec<serde_json::Value> {
    let log = repo.dir().join(".git/sluice/bolt/x/log.jsonl");
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap())
        .filter(|v| v["event"] == "protected")
        .collect()
}

/// The causes of refused writes `bolt/x`'s state keeps standing, from its
/// `branch.json`, each with how many times it was refused (148).
fn causes(repo: &Repo) -> Vec<serde_json::Value> {
    let doc = repo.dir().join(".git/sluice/bolt/x/branch.json");
    std::fs::read(doc)
        .map(|b| serde_json::from_slice::<serde_json::Value>(&b).unwrap())
        .ok()
        .and_then(|v| v["refused_writes"].as_array().cloned())
        .unwrap_or_default()
}

/// 1, S1, rule core.4: every way a session's git moves a branch is
/// refused, the branch unmoved, and each refusal reported in its log:
/// each command is a cause of its own, logged once and counted once (148;
/// rule core.47).
fn every_way_git_moves_a_protected_branch_is_refused() {
    let (repo, held) = protected("protect-caught");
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
    for (n, (dir, args)) in attempts.iter().enumerate() {
        // git refuses to force a checked-out branch itself; these reach
        // the hook once no worktree holds it.
        if args[0] == "branch" {
            repo.git(&["worktree", "remove", "--force", held.to_str().unwrap()]);
        }
        let out = git_in(&repo, dir, args);
        assert_eq!(out.status.code(), Some(128), "git {args:?}: {}", text(&out));
        assert!(
            text(&out)
                .contains("bolt/x is protected by sluice; submit the change to sluice instead"),
            "git {args:?}: {}",
            text(&out)
        );
        assert_eq!(repo.rev("bolt/x"), tip, "git {args:?} moved it");
        // Bring the worktree level again, as the message says.
        if held.exists() {
            let _ = git_in(&repo, &held, &["merge", "--abort"]);
            let _ = git_in(&repo, &held, &["rebase", "--abort"]);
            let out = git_in(&repo, &held, &["reset", "-q", "--hard"]);
            assert!(out.status.success(), "{}", text(&out));
        }
        assert_eq!(protected_events(&repo).len(), n + 1, "git {args:?}");
    }
    let e = &protected_events(&repo)[0];
    assert_eq!(e["ref"], "refs/heads/bolt/x");
    assert_eq!(e["from"], tip.as_str());
    assert!(e["by"].as_str().unwrap().contains("git"), "{e}");
    let causes = causes(&repo);
    assert_eq!(causes.len(), attempts.len(), "{causes:?}");
    assert!(causes.iter().all(|c| c["times"] == 1), "{causes:?}");
}

/// 3: a hook already there still runs, with the same updates, and its
/// refusal still refuses.
#[test]
fn a_hook_already_there_still_runs() {
    let repo = Repo::new("protect-chain");
    repo.write(".config/sluice.toml", POLICY);
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "policy"]);
    let hooks = repo.dir().join(".git/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    let theirs = "#!/bin/sh\ninput=$(cat)\necho \"$input\" >> \"$(dirname \"$0\")/../theirs.log\"\n\
                  [ \"$1\" = prepared ] && echo \"$input\" | grep -q refs/heads/refused && exit 1\nexit 0\n";
    std::fs::write(hooks.join("reference-transaction"), theirs).unwrap();
    std::fs::set_permissions(
        hooks.join("reference-transaction"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    assert!(sl(&repo, &["protect"]).status.success());
    assert_eq!(
        std::fs::read_to_string(hooks.join("reference-transaction.pre-sluice")).unwrap(),
        theirs
    );
    repo.git(&["branch", "fine", "main"]);
    let log = std::fs::read_to_string(repo.dir().join(".git/theirs.log")).unwrap();
    assert!(log.contains("refs/heads/fine"), "{log}");
    let out = repo.git_raw(&["branch", "refused", "main"]);
    assert_eq!(out.status.code(), Some(128), "{}", text(&out));

    // Removing sluice's puts theirs back.
    let out = sl(&repo, &["protect", "--remove", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap(),
        serde_json::json!({"protection": "removed", "changed": true})
    );
    assert_eq!(
        std::fs::read_to_string(hooks.join("reference-transaction")).unwrap(),
        theirs
    );
}

/// Apple's git, which ignores hooks named in config, runs the file hook.
fn apples_git_is_refused_too() {
    if !Path::new("/usr/bin/git").exists() {
        return;
    }
    let (repo, _) = protected("protect-apple");
    let tip = repo.rev("bolt/x");
    let out = support::isolated(&mut Command::new("/usr/bin/git"))
        .args(["-c", "credential.helper="])
        .current_dir(repo.dir())
        .args(["update-ref", "refs/heads/bolt/x", "unit/a"])
        .env_remove("GIT_DIR")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(128), "{}", text(&out));
    assert_eq!(repo.rev("bolt/x"), tip);
}

/// Where the commands a test of refused writes runs keep the host's
/// state: the test's own, never the host's.
fn state_of(repo: &Repo) -> PathBuf {
    repo.dir().join(".git/no-state")
}

/// resident-changes, "sluice protect" (the change
/// `sluice-host-makes-each-change`, design D1): `sluice host` makes `sluice
/// protect`: started from a sluice at another path, it writes the hook
/// naming its own path, whatever binary the command runs, and the command
/// prints what it printed.
#[test]
fn sluice_protect_is_made_by_sluice_host() {
    let (repo, _) = protected("protect-by-host");
    let host = repo.dir().join(".git/host-sluice");
    copy_executable(Path::new(sluice()), &host);
    // A state folder no command has used yet, so the first command's
    // `sluice host` is the one that answers the rest.
    let run = |program: &Path, args: &[&str]| {
        run_copied(program, || {
            support::isolated(&mut Command::new(program))
                .current_dir(repo.dir())
                .args(args)
                .env("XDG_CONFIG_HOME", repo.dir().join(".git/no-config"))
                .env("XDG_STATE_HOME", repo.dir().join(".git/host-state"))
                .stdin(Stdio::null())
                .output()
        })
    };
    // `sluice host`, started by a command of the sluice at `host`.
    let out = run(&host, &["status", "main"]);
    assert!(out.status.success(), "{}", text(&out));
    let out = run(Path::new(sluice()), &["protect", "--remove"]);
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "branch protection removed\n"
    );
    let out = run(Path::new(sluice()), &["protect", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["protection"], "installed", "{doc}");
    assert_eq!(doc["changed"], true, "{doc}");
    assert_eq!(doc["held"][0]["branch"], "bolt/x", "{doc}");
    let hook =
        std::fs::read_to_string(repo.dir().join(".git/hooks/reference-transaction")).unwrap();
    let path = |p: &Path| std::fs::canonicalize(p).unwrap().display().to_string();
    assert!(hook.contains(&path(&host)), "{hook}");
    assert!(!hook.contains(&path(Path::new(sluice()))), "{hook}");
}

/// Copy `from` to `to` as an executable through a file of our own,
/// written, synced and closed before anything may run it: a copy still
/// open for writing cannot be executed (ETXTBSY).
fn copy_executable(from: &Path, to: &Path) {
    use std::os::unix::fs::OpenOptionsExt;
    let mut src = std::fs::File::open(from).unwrap();
    let mut dst = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o755)
        .open(to)
        .unwrap();
    std::io::copy(&mut src, &mut dst).unwrap();
    dst.sync_all().unwrap();
    drop(dst);
}

/// Run a freshly copied executable, again after a short sleep while the
/// system calls it busy: a child another test forks while the copy is
/// open inherits the descriptor until it execs, and holds the copy busy
/// that long.
fn run_copied(moved: &Path, mut run: impl FnMut() -> std::io::Result<Output>) -> Output {
    for _ in 0..20 {
        match run() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            other => return other.unwrap_or_else(|e| panic!("running {}: {e}", moved.display())),
        }
    }
    panic!("{} stayed busy", moved.display())
}

/// A hooks directory inside a worktree is tracked: sluice will not write
/// it, and says so.
#[test]
fn a_tracked_hooks_directory_is_not_written() {
    let repo = Repo::new("protect-tracked");
    std::fs::create_dir_all(repo.dir().join(".githooks")).unwrap();
    repo.git(&["config", "core.hooksPath", ".githooks"]);
    let out = sl(&repo, &["protect"]);
    assert!(!out.status.success());
    assert!(text(&out).contains("core.hooksPath"), "{}", text(&out));
    assert!(!repo.dir().join(".githooks/reference-transaction").exists());
    // 124: nor does a command that only re-installs, and it says nothing.
    let out = sl(&repo, &["status", "main"]);
    assert!(!text(&out).contains("protection"), "{}", text(&out));
    assert!(!repo.dir().join(".githooks/reference-transaction").exists());
}

/// ADR 0024: `sluice protect` names a worktree that has checked out a
/// branch it protects, and still succeeds.
#[test]
fn protect_names_a_worktree_holding_a_protected_branch() {
    let (repo, held) = protected("protect-held");
    let out = sl(&repo, &["protect"]);
    assert!(out.status.success(), "{}", text(&out));
    let held = std::fs::canonicalize(held).unwrap();
    assert!(
        text(&out).contains(&format!(
            "warning: {} has bolt/x checked out: sluice moves bolt/x under it",
            held.display()
        )),
        "{}",
        text(&out)
    );
}

/// 124: the hook reads the whole transaction git hands it before it
/// leaves, in a state it does not judge and where it cannot read the
/// repository, so whatever writes the transaction to it, the shim's
/// `printf` among them, never meets a closed pipe and says so on the
/// caller's terminal. The transaction is larger than a pipe holds, so a
/// hook that left without reading it would fail the write every time.
#[test]
fn the_hook_reads_its_whole_transaction_before_it_leaves() {
    let scratch = Scratch::new("protect-hook-drains");
    let zero = "0".repeat(40);
    let one = "1".repeat(40);
    let transaction: String = (0..4096)
        .map(|n| format!("{zero} {one} refs/heads/bolt/n{n}\n"))
        .collect();
    assert!(transaction.len() > 256 * 1024);
    for (state, git_dir) in [
        ("preparing", None),
        ("committed", None),
        ("aborted", None),
        ("prepared", Some(scratch.0.join("absent"))),
    ] {
        let mut c = Command::new(sluice());
        support::isolated(&mut c)
            .current_dir(&scratch.0)
            .args(["hook", "reference-transaction", state])
            .env("XDG_CONFIG_HOME", scratch.0.join("no-config"))
            .env("XDG_STATE_HOME", scratch.0.join("no-state"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        match &git_dir {
            Some(d) => c.env("GIT_DIR", d),
            None => c.env_remove("GIT_DIR"),
        };
        let mut child = c.spawn().unwrap();
        let wrote = {
            use std::io::Write as _;
            let mut stdin = child.stdin.take().unwrap();
            stdin.write_all(transaction.as_bytes())
        };
        let out = child.wait_with_output().unwrap();
        assert!(wrote.is_ok(), "{state}: {wrote:?}: {}", text(&out));
        assert_eq!(out.status.code(), Some(0), "{state}: {}", text(&out));
    }
}

/// The environment `sl` runs sluice under in `repo`.
fn sl_env(repo: &Repo) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    let mut c = Command::new(sluice());
    support::isolated(&mut c)
        .env("XDG_CONFIG_HOME", repo.dir().join(".git/no-config"))
        .env("XDG_STATE_HOME", state_of(repo));
    support::env_of(&c)
}

/// Once each `sluice host` of `repo`'s state folder that its logs say
/// started has exited, asking none of them anything: a connection would
/// keep one from ending for being idle, and one that ends takes its
/// socket's path with it as it exits.
fn no_host(repo: &Repo) {
    let until = Instant::now() + Duration::from_secs(30);
    let alive = |pid: &String| {
        pid.parse::<i32>().is_ok_and(|p| {
            !matches!(
                nix::sys::signal::kill(nix::unistd::Pid::from_raw(p), None),
                Err(nix::errno::Errno::ESRCH)
            )
        })
    };
    while host_starts(repo).iter().any(alive) {
        assert!(
            Instant::now() < until,
            "sluice host still runs after 30 seconds: {}",
            host_log(repo)
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// The pids of each `sluice host` of `repo`'s state folder that its logs
/// say started.
fn host_starts(repo: &Repo) -> Vec<String> {
    let host = state_of(repo).join("sluice/host");
    ["log.1", "log"]
        .iter()
        .flat_map(|f| {
            std::fs::read_to_string(host.join(f))
                .unwrap_or_default()
                .lines()
                .filter_map(|l| l.split_once(" started, pid ").map(|(_, p)| p.to_string()))
                .collect::<Vec<_>>()
        })
        .map(|p| {
            p.split(|c: char| !c.is_ascii_digit())
                .next()
                .unwrap_or("")
                .to_string()
        })
        .collect()
}

/// What `repo`'s `sluice host` has said in its log.
fn host_log(repo: &Repo) -> String {
    std::fs::read_to_string(state_of(repo).join("sluice/host/log")).unwrap_or_default()
}

/// A process that holds the socket of `sluice host` for the state folder
/// `state`, answers `hello` as `sluice host` of this version, and answers
/// each request with `answer`, or holds it unanswered: the requests it was
/// sent, one line each.
fn fake_host(state: &Path, answer: Option<String>) -> Arc<Mutex<Vec<String>>> {
    let mut c = Command::new(sluice());
    support::isolated(&mut c).env("XDG_STATE_HOME", state);
    let client = Client::new(Path::new(sluice()), support::env_of(&c)).expect("its paths");
    let socket = client.paths().socket.clone();
    let _ = std::fs::remove_file(&socket);
    let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let kept = asked.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { return };
            let kept = kept.clone();
            let answer = answer.clone();
            std::thread::spawn(move || {
                use std::io::{BufRead as _, Write as _};
                let mut writer = stream.try_clone().unwrap();
                let mut reader = std::io::BufReader::new(stream);
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    return;
                }
                let named = serde_json::json!({
                    "version": sluice::VERSION,
                    "pid": std::process::id(),
                    "since": "2026-11-24T00:00:00.000Z",
                });
                let _ = writeln!(writer, "{named}");
                line.clear();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    return;
                }
                kept.lock().unwrap().push(line.trim_end().to_string());
                match answer {
                    Some(a) => {
                        let _ = writeln!(writer, "{a}");
                    }
                    None => std::thread::sleep(Duration::from_secs(30)),
                }
            });
        }
    });
    asked
}

/// Design D1 of the change `the-git-hook-asks-sluice-host`: the hook sends
/// the transaction, its folder, `GIT_DIR` and git's command line to `sluice
/// host`, says what it answers and exits with its code, reading no file of
/// the repository: here a `sluice host` that refuses a creation no policy
/// protects, in a folder that holds no repository at all.
fn the_hook_says_what_sluice_host_answers() {
    let scratch = Scratch::new("protect-hook-asks");
    let state = scratch.path().join("state");
    let answer = serde_json::json!({
        "output": {"stdout": "", "stderr": ["error: refused by the host"], "code": 1}
    });
    let asked = fake_host(&state, Some(answer.to_string()));
    let zero = "0".repeat(40);
    let one = "1".repeat(40);
    let lines = format!("{zero} {one} refs/heads/feature/y\n");
    let mut child = support::isolated(&mut Command::new(sluice()))
        .current_dir(scratch.path())
        .args(["hook", "reference-transaction", "prepared"])
        .env("GIT_DIR", "absent.git")
        .env("XDG_CONFIG_HOME", scratch.path().join("no-config"))
        .env("XDG_STATE_HOME", &state)
        .env_remove(sluice::protect::HOST_VAR)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        use std::io::Write as _;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(lines.as_bytes())
            .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", text(&out));
    assert_eq!(text(&out).trim(), "error: refused by the host");
    let asked = asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1, "{asked:?}");
    let request: serde_json::Value = serde_json::from_str(&asked[0]).unwrap();
    assert_eq!(request["ask"], "reference-transaction", "{request}");
    assert_eq!(
        request["folder"],
        scratch.path().display().to_string(),
        "{request}"
    );
    assert_eq!(request["git_dir"], "absent.git", "{request}");
    assert_eq!(request["lines"], lines.as_str(), "{request}");
    assert!(request["by"].is_string(), "{request}");
}

/// Design D1 and D2 of the change `the-git-hook-asks-sluice-host`: where
/// no sluice process runs for the state folder, a person's write to a
/// protected branch starts a `sluice host`, and is refused as one with a
/// `sluice host` running.
fn a_hook_with_no_sluice_host_running_starts_it() {
    let (repo, _) = protected("protect-starts-host");
    no_host(&repo);
    let started = host_starts(&repo);
    let tip = repo.rev("bolt/x");
    let head = repo.rev("unit/a");
    let out = repo.git_raw(&["update-ref", "refs/heads/bolt/x", &head, &tip]);
    let t = text(&out);
    assert_eq!(out.status.code(), Some(128), "{t}");
    assert!(t.contains("bolt/x is protected by sluice"), "{t}");
    assert_eq!(repo.rev("bolt/x"), tip);
    // The hook started a `sluice host`, which judged the write; it ends
    // once idle.
    let log = host_log(&repo);
    let now = host_starts(&repo);
    assert!(now.iter().any(|p| !started.contains(p)), "{log}");
    assert!(
        log.lines()
            .any(|l| l.contains("update-ref refs/heads/bolt/x") && l.contains(": refused in ")),
        "{log}"
    );
}

/// Design D2 of the change `the-git-hook-asks-sluice-host`: where a process
/// holds the socket of `sluice host`, answers `hello` and does not answer
/// the hook's request, a person's `git update-ref refs/heads/feature/y
/// <revision>` fails after ten seconds, saying that sluice's host process
/// did not answer and naming `sluice protect --remove`.
#[test]
fn a_hook_whose_sluice_host_does_not_answer_refuses() {
    let (repo, _) = protected("protect-no-answer");
    no_host(&repo);
    let asked = fake_host(&state_of(&repo), None);
    let head = repo.rev("unit/a");
    let began = Instant::now();
    let out = repo.git_raw(&["update-ref", "refs/heads/feature/y", &head]);
    let took = began.elapsed();
    let t = text(&out);
    assert_eq!(out.status.code(), Some(128), "{t}");
    assert!(took >= sluice::protect::ASK_FOR, "refused in {took:?}");
    assert!(took < Duration::from_secs(20), "refused in {took:?}");
    assert!(
        t.contains("sluice's host process did not answer within 10 seconds"),
        "{t}"
    );
    assert!(t.contains("sluice protect --remove"), "{t}");
    assert!(!repo
        .git_raw(&["rev-parse", "--verify", "-q", "refs/heads/feature/y"])
        .status
        .success());
    assert_eq!(asked.lock().unwrap().len(), 1);
}

/// Design D1 of the change `the-git-hook-asks-sluice-host`: while `sluice
/// host` holds a round of `bolt/x` whose git waits a minute, an agent's
/// commit on its own branch, which the hook sends to `sluice host`, ends at
/// once: the connection's task judges it from the state the host keeps,
/// running no git and waiting for no round.
#[test]
fn a_commit_during_a_long_round_ends_at_once() {
    let repo = Repo::new("protect-long-round");
    repo.write(".config/sluice.toml", POLICY);
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "policy"]);
    repo.git(&["branch", "bolt/x", "main"]);
    // `sluice host`'s git, which waits while the flag names its parent.
    let bin = Scratch::new("protect-long-round-git");
    let flag = bin.path().join("flag");
    let waited = bin.path().join("waited");
    let real = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|p| p.join("git"))
        .find(|p| p.is_file())
        .expect("git on the path");
    let script = bin.path().join("git");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nif [ -f '{flag}' ] && [ \"$PPID\" = \"$(cat '{flag}')\" ]; then \
             echo \"$*\" >> '{waited}'; i=0; \
             while [ -f '{flag}' ] && [ $i -lt 600 ]; do sleep 0.1; i=$((i+1)); done; fi\n\
             exec '{real}' \"$@\"\n",
            flag = flag.display(),
            waited = waited.display(),
            real = real.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let mut env = sl_env(&repo);
    let mut slowed = false;
    for (k, v) in env.iter_mut() {
        if k == "PATH" {
            let mut path = vec![bin.path().to_path_buf()];
            path.extend(std::env::split_paths(v));
            *v = std::env::join_paths(path).unwrap();
            slowed = true;
        }
    }
    assert!(slowed, "a PATH to slow");
    env.push(("SLUICE_ROUND_SLEEP".into(), "record".into()));
    let host = Client::new(Path::new(sluice()), env).expect("its paths");
    let held = host
        .subscribe(vec![Added {
            folder: repo.dir().to_path_buf(),
            kind: FollowKind::Wait,
        }])
        .expect("sluice host");
    let pid = held.named.pid;
    let out = sl(&repo, &["protect"]);
    assert!(out.status.success(), "{} {}", text(&out), host_log(&repo));
    let session = repo.dir().with_extension("session");
    let _ = std::fs::remove_dir_all(&session);
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "unit/s",
        session.to_str().unwrap(),
        "bolt/x",
    ]);
    std::fs::write(session.join("s.txt"), "s\n").unwrap();
    git_in(&repo, &session, &["add", "-A"]);
    git_in(&repo, &session, &["commit", "-q", "-m", "s"]);
    let out = support::isolated(&mut Command::new(sluice()))
        .current_dir(&session)
        .args(["submit", "bolt/x", "--no-wait"])
        .env("SLUICE_ROUND_SLEEP", "record")
        .env("XDG_CONFIG_HOME", repo.dir().join(".git/no-config"))
        .env("XDG_STATE_HOME", state_of(&repo))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));

    // From now on, each git `sluice host` starts waits: its round of
    // `bolt/x` holds.
    std::fs::write(&flag, pid.to_string()).unwrap();
    let (asking, repository) = (host.clone(), repo.dir().to_path_buf());
    let round = std::thread::spawn(move || {
        let _ = asking.pass(&repository, None);
    });
    let until = Instant::now() + Duration::from_secs(30);
    while std::fs::read_to_string(&waited)
        .unwrap_or_default()
        .is_empty()
    {
        assert!(Instant::now() < until, "the round started no git");
        std::thread::sleep(Duration::from_millis(50));
    }

    std::fs::write(session.join("t.txt"), "t\n").unwrap();
    git_in(&repo, &session, &["add", "-A"]);
    let began = Instant::now();
    let out = git_in(&repo, &session, &["commit", "-q", "-m", "t"]);
    let took = began.elapsed();
    assert!(out.status.success(), "{}", text(&out));
    assert!(took < Duration::from_secs(5), "the commit took {took:?}");
    let log = host_log(&repo);
    assert!(
        log.lines()
            .any(|l| l.contains("reference transaction") && l.contains("commit -q -m t")),
        "{log}"
    );

    // The round goes on, and ends.
    let _ = std::fs::remove_file(&flag);
    round.join().unwrap();
    drop(held);
}

/// The branch protection's contract with real git: every way git moves a
/// protected branch runs the reference-transaction hook, which refuses it
/// with sluice's words, and the system's own git does so too.
#[test]
fn the_branch_protection_against_real_git() {
    every_way_git_moves_a_protected_branch_is_refused();
    apples_git_is_refused_too();
}

/// `sluice hook`'s main path: it asks `sluice host` and says what it
/// answers, starting one where none runs.
#[test]
fn the_hook_against_sluice_host() {
    the_hook_says_what_sluice_host_answers();
    a_hook_with_no_sluice_host_running_starts_it();
}
