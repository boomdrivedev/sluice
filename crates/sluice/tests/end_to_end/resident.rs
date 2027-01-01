//! See the module's line in `main.rs`. Each test here runs the real
//! `sluice host` on repositories on disk with real git: one for each part
//! of the resident's life, its start, its hand-over, its end and its sweep
//! at start, one for the drive's store beside it, and the main paths of
//! `sluice status`, `sluice daemon`, `sluice step`, `sluice run` and
//! `sluice wait`. What the host process and its clients decide is proven
//! by the units of `src/host_process/`.
//!
//! Each test runs in the kit. A host that the test starts itself, as a
//! service manager starts one, is served through the kit; the kit holds the
//! stop command of each host that the test's commands start, and runs it at
//! its end, so that no host a test started outlives it. A test signals a
//! host only where what the host does on that signal is what it proves.
//!
//! No test here waits on a clock. A host process stopped is waited on by
//! its stop command, and one killed or ended for being idle by its lock,
//! which it holds while it lives; a socket or a record by the file
//! events of the kit's state folder, and by a look once a second where no
//! event comes (`support::Watched`); a landing by `sluice wait`; and a
//! check of a test says that it began, and waits for the test's word, on
//! FIFOs. The two tests whose names hold `speed` measure time, and run only
//! in the `speed` task, which no gate runs.

#![cfg(feature = "tools")]

use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use sluice::host_process::protocol::{
    Added, FollowKind, Named, SubscriptionAsk, SubscriptionLine, WorktreeLine,
};
use weir_resident::children::Call;
use weir_resident::kit::Kit;

use crate::support::{self, copied, packaged, OnDisk};

const POLICY: &str =
    "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n[branches.main]\ntimeout = \"1m\"\n";

fn text(out: &std::process::Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// `sluice` with `args` in `dir`, its host process passing at its own
/// tick.
fn sluice_in(d: &OnDisk, dir: &Path, args: &[&str]) -> std::process::Output {
    let mut c = d.command(dir);
    c.args(args);
    d.output(c)
}

/// The worktree `dir` submitted to `main` without waiting, the host
/// process it starts or reaches passing at its own tick: its number.
pub(crate) fn queued_live(d: &OnDisk, dir: &Path) -> u64 {
    submitted(sluice_in(
        d,
        dir,
        &["submit", "main", "--no-wait", "--json"],
    ))
}

/// A session of `d`'s on `unit/<name>`, submitted to `main` without waiting
/// under a host process that passes only when asked, as the tests' setting
/// has it: its number.
fn queued(d: &OnDisk, name: &str) -> u64 {
    let dir = d.session(name);
    let mut c = d.command(&dir);
    c.env("SLUICE_ROUND_SLEEP", "record")
        .args(["submit", "main", "--no-wait", "--json"]);
    submitted(d.output(c))
}

/// The number a submit that did not wait printed.
fn submitted(out: std::process::Output) -> u64 {
    assert!(out.status.success(), "{}", text(&out));
    let doc: serde_json::Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
    doc["id"].as_u64().expect("a number")
}

/// `sluice wait <id>` from `dir` until the submission lands: it follows
/// the host process, which moves it.
fn lands(d: &OnDisk, dir: &Path, id: u64) {
    let out = sluice_in(d, dir, &["wait", &id.to_string()]);
    assert!(
        out.status.success(),
        "#{id}: {}\n{}",
        text(&out),
        host_logs(d)
    );
    assert!(text(&out).contains("landed"), "#{id}: {}", text(&out));
}

/// `sluice wait <id>` from `d`'s repository, run through the kit's
/// children on a thread of its own while the test lets its check go: what
/// it printed, once it ended.
fn waiting(d: &OnDisk, id: u64) -> std::thread::JoinHandle<std::process::Output> {
    let mut wait = d.command(d.repo.dir());
    wait.args(["wait", &id.to_string()]);
    let programs = d.repo.programs().clone();
    std::thread::spawn(move || programs.output("sluice", wait).unwrap())
}

/// The host process that answers now, as it names itself.
fn named(d: &OnDisk) -> Option<Named> {
    d.client(d.repo.dir()).answering().unwrap().map(|c| c.named)
}

/// The host process that answers now: its pid.
pub(crate) fn answering(d: &OnDisk) -> Option<u32> {
    named(d).map(|n| n.pid)
}

/// Whether the process `pid` runs: it is there and has not ended, as an
/// ended child its parent has not reaped yet has.
pub(crate) fn alive(pid: u32) -> bool {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};
    let pid = Pid::from_u32(pid);
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing(),
    );
    system
        .process(pid)
        .is_some_and(|p| !matches!(p.status(), ProcessStatus::Zombie))
}

fn signal(pid: u32, signal: nix::sys::signal::Signal) {
    let _ = nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid as i32), signal);
}

/// Wait until no host process holds `d`'s host, as one that was killed
/// or that ends for being idle: the host's lock, which a host process
/// holds for as long as it lives, is taken once it has ended, and let go
/// at once.
fn ends(d: &OnDisk) {
    let lock = d.client(d.repo.dir()).paths().lock();
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&lock)
        .unwrap();
    file.lock().unwrap();
    file.unlock().unwrap();
}

/// Stop `d`'s host process, where one runs, with `sluice host --stop`,
/// which returns once the process has exited, having ended its children.
pub(crate) fn stopped(d: &OnDisk) {
    let out = d.sluice(&["host", "--stop"]);
    assert!(out.status.success(), "{}", text(&out));
}

/// What the host process said, in each log its folder keeps, the one
/// before the current one first.
fn host_logs(d: &OnDisk) -> String {
    let log = d.client(d.repo.dir()).paths().log();
    let name = log.file_name().unwrap().to_string_lossy().into_owned();
    let mut logs: Vec<PathBuf> = std::fs::read_dir(log.parent().unwrap())
        .map(|entries| {
            entries
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with(&name))
                })
                .collect()
        })
        .unwrap_or_default();
    logs.sort_by(|a, b| b.cmp(a));
    logs.iter()
        .map(|p| std::fs::read_to_string(p).unwrap_or_default())
        .collect()
}

/// `sluice overview --json` of `d`'s repository.
fn overview_of(d: &OnDisk) -> serde_json::Value {
    let out = sluice_in(d, d.repo.dir(), &["overview", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    serde_json::from_slice(&out.stdout).unwrap()
}

/// A subscription of `d`'s repository's main folder as `kind`, which holds
/// its host process while it lives.
fn subscribed(d: &OnDisk, kind: FollowKind) -> sluice::host_process::client::Connection {
    d.client(d.repo.dir())
        .subscribe(vec![Added {
            folder: std::fs::canonicalize(d.repo.dir()).unwrap(),
            kind,
        }])
        .expect("the host process")
}

/// The next document a subscription gets, waited for with no bound.
fn document(sub: &mut sluice::host_process::client::Connection) -> serde_json::Value {
    loop {
        match sub.line(None) {
            Ok(Some(SubscriptionLine::Document(d))) => return d.overview,
            Ok(_) => {}
            Err(e) => panic!("the subscription ended: {e:#}"),
        }
    }
}

/// How long a test waits for what a change of a file brings a subscription.
/// The system can lose its one report of the change, and `sluice host` then
/// makes up for it at the minute's look, so the wait outlasts that look.
const TOLD_WITHIN: Duration = Duration::from_secs(2 * sluice::host_process::IDLE_READ.as_secs());

/// The next worktree line a subscription gets that `holds` holds, within
/// [`TOLD_WITHIN`]: each line it got before is said where none came.
fn worktree_line(
    sub: &mut sluice::host_process::client::Connection,
    holds: impl Fn(&WorktreeLine) -> bool,
) -> WorktreeLine {
    let until = Instant::now() + TOLD_WITHIN;
    let mut got = Vec::new();
    while Instant::now() < until {
        match sub.line(Some(Duration::from_secs(1))) {
            Ok(Some(SubscriptionLine::Worktree(w))) if holds(&w) => return w,
            Ok(Some(line)) => got.push(format!("{line:?}")),
            Ok(None) => {}
            Err(e) => panic!("the subscription ended: {e:#}; it got {got:#?}"),
        }
    }
    panic!("no such worktree line came; the subscription got {got:#?}")
}

/// `sluice host` serves a worktree's follow
/// (`a-subscription-follows-a-worktrees-head-branch-commits-ahead-and-remotes`):
/// asked, it reads the worktree's line with gix and sends it, its
/// repository, top, branch, head and remotes, with the commits it is ahead
/// of and behind each branch the overview lists once that is read, counted
/// once as the follow starts; a folder in no
/// repository gets one line with no repository, and one in a repository
/// sluice does not serve one line with `set_up` false, which the host's
/// index does not list; the subscription serves on.
#[test]
fn a_followed_worktree_gets_its_line() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "worktree-line", POLICY);
        let origin = d.repo.bare_origin();
        // The overview lists `main` once it has records.
        d.land("b");
        let dir = d.session("a");
        // A subscription is a read, which starts no host process (the
        // change `a-read-changes-nothing`).
        let _daemon = d.daemon(d.repo.dir());
        let mut sub = d
            .client(d.repo.dir())
            .subscribe(Vec::new())
            .expect("the host process");
        sub.say(&SubscriptionAsk::Worktree {
            worktree: dir.clone(),
        })
        .unwrap();
        let line = worktree_line(&mut sub, |w| {
            w.folder == dir && w.ahead.contains_key("main")
        });
        let real = |p: &Path| std::fs::canonicalize(p).unwrap();
        assert_eq!(line.repository, Some(real(&d.repo.dir().join(".git"))));
        assert_eq!(line.top, Some(real(&dir)));
        assert_eq!(line.branch.as_deref(), Some("unit/a"));
        assert_eq!(line.head, Some(d.repo.rev("unit/a")));
        assert_eq!(line.ahead.get("main"), Some(&1), "{line:?}");
        assert_eq!(line.behind.get("main"), Some(&0), "{line:?}");
        assert!(line.set_up, "{line:?}");
        assert_eq!(
            line.remotes,
            [("origin".to_string(), origin.display().to_string())].into()
        );

        let nowhere = support::folder(&kit, "worktree-line-nowhere");
        std::fs::create_dir_all(&nowhere).unwrap();
        sub.say(&SubscriptionAsk::Worktree {
            worktree: nowhere.clone(),
        })
        .unwrap();
        let line = worktree_line(&mut sub, |w| w.folder == nowhere);
        assert_eq!(
            line,
            WorktreeLine {
                folder: nowhere,
                ..Default::default()
            }
        );
        let plain = support::Repo::new(&kit, "worktree-line-plain");
        sub.say(&SubscriptionAsk::Worktree {
            worktree: plain.dir().to_path_buf(),
        })
        .unwrap();
        let line = worktree_line(&mut sub, |w| w.folder == plain.dir());
        let common = real(&plain.dir().join(".git"));
        assert_eq!(line.repository.as_ref(), Some(&common), "{line:?}");
        assert!(!line.set_up, "{line:?}");
        let index = d.client(d.repo.dir()).paths().index();
        assert!(!index.list().unwrap().contains(&common));
        sub.say(&SubscriptionAsk::Worktree {
            worktree: dir.clone(),
        })
        .unwrap();
        assert_eq!(
            worktree_line(&mut sub, |w| w.folder == dir)
                .branch
                .as_deref(),
            Some("unit/a")
        );
    });
}

/// Each worktree line a subscription gets within `wait`.
fn worktree_lines(
    sub: &mut sluice::host_process::client::Connection,
    wait: Duration,
) -> Vec<WorktreeLine> {
    let until = Instant::now() + wait;
    let mut got = Vec::new();
    while Instant::now() < until {
        if let Ok(Some(SubscriptionLine::Worktree(w))) = sub.line(Some(Duration::from_millis(200)))
        {
            got.push(w);
        }
    }
    got
}

/// `sluice host` reads a followed worktree's line again at each change and
/// sends each change once
/// (`a-subscription-follows-a-worktrees-head-branch-commits-ahead-and-remotes`):
/// a commit in the worktree sends its new head and count ahead, with none
/// behind; a landing from another worktree that takes the worktree's
/// commits onto `main` sends its count ahead of `main`, none, and behind
/// it, the commits of `main` its head does not hold; an event that changes nothing of
/// the line, a branch made, sends nothing.
#[test]
fn a_followed_worktree_gets_each_change_once() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "worktree-changes", POLICY);
        d.land("b");
        let a = d.session("a");
        // A subscription is a read, which starts no host process (the
        // change `a-read-changes-nothing`).
        let _daemon = d.daemon(d.repo.dir());
        let mut sub = d
            .client(d.repo.dir())
            .subscribe(Vec::new())
            .expect("the host process");
        sub.say(&SubscriptionAsk::Worktree {
            worktree: a.clone(),
        })
        .unwrap();
        let first = worktree_line(&mut sub, |w| w.ahead.get("main") == Some(&1));
        assert!(worktree_lines(&mut sub, Duration::from_secs(2)).is_empty());

        // A commit in the worktree.
        let at = a.to_str().unwrap();
        std::fs::write(a.join("more.txt"), "more\n").unwrap();
        d.repo.git(&["-C", at, "add", "-A"]);
        d.repo.git(&["-C", at, "commit", "-q", "-m", "more"]);
        let head = d.repo.rev("unit/a");
        let committed = worktree_line(&mut sub, |w| w.head.as_deref() == Some(head.as_str()));
        assert_eq!(committed.ahead.get("main"), Some(&2), "{committed:?}");
        assert_eq!(committed.behind.get("main"), Some(&0), "{committed:?}");
        assert_ne!(committed, first);
        let again = worktree_lines(&mut sub, Duration::from_secs(2));
        assert!(again.is_empty(), "the commit's line came once: {again:#?}");

        // A landing from another worktree, built on this one's commits.
        let c = d.sessions.join("c");
        d.repo.git(&[
            "worktree",
            "add",
            "-q",
            "-b",
            "unit/c",
            c.to_str().unwrap(),
            "unit/a",
        ]);
        std::fs::write(c.join("c.txt"), "c\n").unwrap();
        d.repo.git(&["-C", c.to_str().unwrap(), "add", "-A"]);
        d.repo
            .git(&["-C", c.to_str().unwrap(), "commit", "-q", "-m", "c"]);
        let id = queued_live(&d, &c);
        lands(&d, &c, id);
        let landed = worktree_line(&mut sub, |w| w.ahead.get("main") == Some(&0));
        assert_eq!(landed.head.as_deref(), Some(head.as_str()));
        let behind: u64 = d
            .repo
            .git(&["rev-list", "--count", &format!("{head}..main")])
            .parse()
            .unwrap();
        assert_eq!(landed.behind.get("main"), Some(&behind), "{landed:?}");
        let again = worktree_lines(&mut sub, Duration::from_secs(2));
        assert!(again.is_empty(), "the landing's line came once: {again:#?}");

        // An event that changes nothing of the line.
        d.repo.git(&["branch", "nothing-changes", "main"]);
        let none = worktree_lines(&mut sub, Duration::from_secs(3));
        assert!(
            none.is_empty(),
            "a line that did not change came: {none:#?}"
        );
    });
}

/// The base check of the worktree `dir` in an overview's `sessions[]`.
fn base_check_in(doc: &serde_json::Value, dir: &Path) -> Option<serde_json::Value> {
    let real = std::fs::canonicalize(dir).unwrap();
    doc["sessions"]
        .as_array()?
        .iter()
        .find(|w| {
            w["worktree"]
                .as_str()
                .and_then(|p| std::fs::canonicalize(p).ok())
                .is_some_and(|p| p == real)
        })
        .and_then(|w| w.get("base_check").cloned())
}

/// Each document a subscription gets within `wait`.
fn documents_within(
    sub: &mut sluice::host_process::client::Connection,
    wait: Duration,
) -> Vec<serde_json::Value> {
    let until = Instant::now() + wait;
    let mut got = Vec::new();
    while Instant::now() < until {
        match sub.line(Some(Duration::from_millis(200))) {
            Ok(Some(SubscriptionLine::Document(d))) => got.push(d.overview),
            Ok(_) => {}
            Err(e) => panic!("the subscription ended: {e:#}"),
        }
    }
    got
}

/// conflict-check's "A subscription is sent a new finding"
/// (`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`,
/// item 5): with the early check left on, a client that follows the
/// repository's folder on sluice host's socket is sent an overview whose
/// `sessions[]` entry for worktree `A` carries the finding that `A` no
/// longer merges with `main` as fetched from origin, its file and the
/// commit of `main` that changed it; the next check, which finds the
/// same, sends the client no overview. A change of the host's
/// `[conflicts] early_check_interval`, which the host process takes up in
/// place, starts each check at once.
#[test]
fn a_subscription_is_sent_each_places_new_finding() {
    support::in_kit(|kit| {
        let d = OnDisk::new(
            &kit,
            "subscribed-finding",
            "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
             [branches.main]\ntimeout = \"1m\"\nremote = \"origin\"\n",
        );
        d.repo.write("src/lib.rs", "1\n");
        d.repo.git(&["add", "-A"]);
        d.repo.git(&["commit", "-q", "-m", "src/lib.rs"]);
        let origin = d.repo.bare_origin();
        let host_file = d.config.join("sluice/config.toml");
        std::fs::create_dir_all(host_file.parent().unwrap()).unwrap();
        std::fs::write(&host_file, "").unwrap();
        let _daemon = d.daemon(d.repo.dir());
        let a = d.session_with("a", &[("src/lib.rs", "2\n")]);
        let out = sluice_in(&d, &a, &["exec", "main", "--", "true"]);
        assert!(out.status.success(), "{}", text(&out));
        let other = support::Repo::clone_of(&kit, &origin, "subscribed-finding-other");
        let theirs = other.push_change("src/lib.rs", "3\n");
        let mut sub = subscribed(&d, FollowKind::Watch);
        let first = document(&mut sub);
        assert_eq!(base_check_in(&first, &a), None, "{first}");

        std::fs::write(&host_file, "[conflicts]\nearly_check_interval = \"10m\"\n").unwrap();
        let until = Instant::now() + TOLD_WITHIN;
        let found = loop {
            assert!(Instant::now() < until, "no finding came");
            let doc = match sub.line(Some(Duration::from_secs(1))) {
                Ok(Some(SubscriptionLine::Document(d))) => d.overview,
                Ok(_) => continue,
                Err(e) => panic!("the subscription ended: {e:#}"),
            };
            if let Some(found) = base_check_in(&doc, &a).filter(|c| c["merges"] == false) {
                break found;
            }
        };
        assert_eq!(found["branch"], "main", "{found}");
        assert_eq!(found["onto"], theirs.as_str(), "{found}");
        assert_eq!(found["paths"], serde_json::json!(["src/lib.rs"]), "{found}");
        assert_eq!(
            found["commits"],
            serde_json::json!([{"revision": theirs, "subject": "src/lib.rs"}]),
            "{found}"
        );
        assert!(found.get("more_commits").is_none(), "{found}");

        // The next check, started at once by the next change the host
        // process takes up, finds the same.
        let log = d.client(d.repo.dir()).paths().log();
        let took_up = |text: &str| text.matches("took up the host's settings").count();
        let before = std::fs::read_to_string(&log).unwrap_or_default();
        let watched = support::Watched::new(&kit);
        std::fs::write(&host_file, "[conflicts]\nearly_check_interval = \"11m\"\n").unwrap();
        let mut now = before.clone();
        while took_up(&now) <= took_up(&before) {
            watched.until_other(&log, &now);
            now = std::fs::read_to_string(&log).unwrap_or_default();
        }
        let after = documents_within(&mut sub, Duration::from_secs(3));
        assert!(after.is_empty(), "the same finding sent again: {after:#?}");
    });
}

/// A worktree of `repo` on `unit/<name>` off `main` under `d`'s sessions,
/// with one commit of its own file: its directory.
fn session_of(d: &OnDisk, repo: &support::Repo, name: &str) -> PathBuf {
    let dir = d.sessions.join(name);
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        &format!("unit/{name}"),
        dir.to_str().unwrap(),
        "main",
    ]);
    std::fs::write(dir.join(format!("{name}.txt")), name).unwrap();
    let at = dir.to_str().unwrap();
    repo.git(&["-C", at, "add", "-A"]);
    repo.git(&["-C", at, "commit", "-q", "-m", name]);
    dir
}

/// A check whose run marks itself in `runs`, says on the FIFO `began` that
/// it began, and waits for the test's word on the FIFO `go`: it runs
/// until the test lets it end, or until the host process that owns it
/// ends it. Its marks are in the kit's folder `name`.
pub(crate) struct Held {
    marks: PathBuf,
}

impl Held {
    pub(crate) fn new(kit: &Kit, name: &str) -> Held {
        let marks = support::folder(kit, name);
        for fifo in ["began", "go"] {
            nix::unistd::mkfifo(
                &marks.join(fifo),
                nix::sys::stat::Mode::from_bits_truncate(0o600),
            )
            .unwrap();
        }
        Held { marks }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.marks.join(name)
    }

    /// The policy whose check is this one.
    pub(crate) fn policy(&self) -> String {
        format!(
            "[tests]\nrunner = \"command\"\n\
             command = \"echo run >> {runs}; echo began > {began}; read go < {go}\"\n\n\
             [branches.main]\ntimeout = \"10m\"\n",
            runs = self.path("runs").display(),
            began = self.path("began").display(),
            go = self.path("go").display(),
        )
    }

    /// Wait until a run's check begins.
    pub(crate) fn began(&self) {
        std::fs::read_to_string(self.path("began")).unwrap();
    }

    /// Let the check that runs end.
    pub(crate) fn go(&self) {
        std::fs::write(self.path("go"), "go\n").unwrap();
    }

    /// How many times the check ran.
    fn runs(&self) -> usize {
        std::fs::read_to_string(self.path("runs"))
            .unwrap_or_default()
            .lines()
            .count()
    }

    /// The pid of the check that runs: the shell whose command names these
    /// marks and that leads its process group, as the run's supervisor
    /// starts it; `None` where none runs.
    pub(crate) fn check(&self) -> Option<u32> {
        use sysinfo::{ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind};
        let go = self.path("go").display().to_string();
        let mut system = System::new();
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
        );
        system
            .processes()
            .iter()
            .filter(|(_, p)| !matches!(p.status(), ProcessStatus::Zombie))
            .filter(|(_, p)| {
                let line: Vec<String> = p
                    .cmd()
                    .iter()
                    .map(|c| c.to_string_lossy().into_owned())
                    .collect();
                line.join(" ").contains(&format!("read go < {go}"))
            })
            .map(|(pid, _)| pid.as_u32())
            .find(|&pid| group_of(pid) == Some(pid as i32))
    }
}

/// The process group of `pid`, where it runs.
fn group_of(pid: u32) -> Option<i32> {
    nix::unistd::getpgid(Some(nix::unistd::Pid::from_raw(pid as i32)))
        .ok()
        .map(|g| g.as_raw())
}

/// The children's folder of `d`'s host, where each of its children's
/// records is named by its group.
fn workers_dir(d: &OnDisk) -> PathBuf {
    d.state
        .join("sluice/host")
        .join(weir_resident::children::record::FOLDER)
}

/// The process groups that `d`'s host state names as its children, each
/// whose record reads.
fn recorded_groups(d: &OnDisk) -> Vec<i32> {
    let Ok(entries) = std::fs::read_dir(workers_dir(d)) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter(|e| weir_resident::children::record::read(&e.path()).is_ok())
        .filter_map(|e| e.file_name().to_str()?.parse().ok())
        .collect()
}

/// A `sluice host` or a `sluice daemon` the test started, as a machine
/// that keeps it running starts it, in a folder of `d`'s with `d`'s
/// environment, passing at its own tick: served through the kit, with
/// `sluice host --stop` as its stop command, which the kit runs at its end
/// where it still runs.
pub(crate) struct Resident {
    child: weir_resident::children::Child,
    /// What it says on stderr before it holds the host.
    err: PathBuf,
}

impl Resident {
    fn start(d: &OnDisk, dir: &Path, role: &str) -> Resident {
        Resident::start_with(d, dir, role, &[])
    }

    /// [`Resident::start`], with `env` in its environment.
    pub(crate) fn start_with(
        d: &OnDisk,
        dir: &Path,
        role: &str,
        env: &[(&str, &std::ffi::OsStr)],
    ) -> Resident {
        // A test may start one after another, each with its own stderr.
        static STARTED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = STARTED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let err = support::folder(d.kit(), &format!("{role}-err-{n}")).join("stderr");
        let mut c = d.command(dir);
        c.arg(role)
            .envs(env.iter().copied())
            .stdout(Stdio::null())
            .stderr(std::fs::File::create(&err).unwrap());
        let mut stop = d.command(dir);
        stop.args(["host", "--stop"]);
        let child = tokio::runtime::Handle::current()
            .block_on(d.kit().serve(
                Call::new("sluice", c, sluice::programs::LONGEST),
                Call::new("sluice", stop, sluice::programs::LONGEST),
            ))
            .expect("the resident starts");
        Resident { child, err }
    }

    fn pid(&self) -> u32 {
        self.child.pid()
    }

    /// What it said on stderr.
    fn said(&self) -> String {
        std::fs::read_to_string(&self.err).unwrap_or_default()
    }

    /// Signal it with `SIGTERM`, as a service manager stops it, and wait
    /// for its exit.
    pub(crate) fn stop(&mut self) -> std::process::ExitStatus {
        signal(self.pid(), nix::sys::signal::Signal::SIGTERM);
        support::ended(&mut self.child)
    }
}

/// The resident's start, against the real `sluice host`
/// (`nothing-detached@f807c7f5fcea`): a host process killed leaves its
/// socket and a submission queued. Ten submits at once, each keeping a
/// descriptor their caller left open, each get a number of their own and
/// start one host process, its log naming one start: it replaces the socket
/// at the same path, leads a session of its own, is no daemon, and keeps
/// none of the descriptors. A second `sluice host` while it lives ends at
/// once, saying another holds the host. A submission of a second repository
/// reaches the same process, which lands both repositories' submissions and
/// the one the killed process left, found in the host's index.
#[test]
fn the_host_process_starts() {
    support::in_kit(|kit| {
        use std::os::fd::AsRawFd;
        use std::os::unix::process::CommandExt;
        let d = OnDisk::new(&kit, "host-starts", POLICY);
        let b = d.another("host-starts-b", POLICY);
        let client = d.client(d.repo.dir());
        let left = queued(&d, "left");
        let killed = answering(&d).expect("the host process the submit started");
        signal(killed, nix::sys::signal::Signal::SIGKILL);
        ends(&d);
        assert!(client.paths().socket.exists(), "the socket it left");
        // The log from here is the next host process's alone.
        std::fs::remove_file(client.paths().log()).unwrap();

        let dirs: Vec<_> = (0..10).map(|n| d.session(&format!("s{n}"))).collect();
        // Closed on exec but in each submit, which keeps the write end at
        // its own number, so a child that another test of this process
        // starts meanwhile holds no end of it.
        let (read, write) = nix::unistd::pipe().unwrap();
        for end in [&read, &write] {
            nix::fcntl::fcntl(
                end,
                nix::fcntl::FcntlArg::F_SETFD(nix::fcntl::FdFlag::FD_CLOEXEC),
            )
            .unwrap();
        }
        let raw = write.as_raw_fd();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(10));
        let started: Vec<_> = dirs
            .iter()
            .map(|dir| {
                let mut c = d.command(dir);
                c.args(["submit", "main", "--no-wait", "--json"]);
                // SAFETY: fcntl is async-signal-safe. The write end is kept
                // open across the exec, as a caller's stray descriptor is. A
                // copy at a number of the test's choice would close what
                // the kit's children hold open there, as their folder, whose
                // record each child writes after this hook.
                unsafe {
                    c.pre_exec(move || {
                        if libc::fcntl(raw, libc::F_SETFD, 0) < 0 {
                            return Err(std::io::Error::last_os_error());
                        }
                        Ok(())
                    });
                }
                let (barrier, programs) = (barrier.clone(), d.repo.programs().clone());
                std::thread::spawn(move || {
                    barrier.wait();
                    programs.output("sluice", c).unwrap()
                })
            })
            .collect();
        let ids: BTreeSet<u64> = started
            .into_iter()
            .map(|t| submitted(t.join().unwrap()))
            .collect();
        assert_eq!(ids.len(), 10, "{ids:?}");
        drop(write);
        let host = named(&d).expect("a host process answers");
        assert_ne!(host.pid, killed);
        let log = std::fs::read_to_string(client.paths().log()).unwrap_or_default();
        assert_eq!(log.matches(" started, pid ").count(), 1, "{log}");
        assert!(!log.contains("another host process holds"), "{log}");
        let pid = nix::unistd::Pid::from_raw(host.pid as i32);
        assert_eq!(nix::unistd::getsid(Some(pid)).unwrap(), pid);
        assert_ne!(
            nix::unistd::getsid(None).unwrap(),
            pid,
            "the test's session"
        );
        nix::fcntl::fcntl(
            &read,
            nix::fcntl::FcntlArg::F_SETFL(nix::fcntl::OFlag::O_NONBLOCK),
        )
        .unwrap();
        let mut buf = [0u8; 8];
        assert!(
            matches!(nix::unistd::read(&read, &mut buf), Ok(0)),
            "the pipe reads its end while the host process runs"
        );
        let doc = overview_of(&d);
        assert_eq!(doc["host_process"]["pid"], host.pid, "{doc}");
        assert_eq!(doc["host_process"]["daemon"], false, "{doc}");

        let out = sluice_in(&d, d.repo.dir(), &["host"]);
        assert!(out.status.success(), "{}", text(&out));
        assert!(
            text(&out).contains("another host process holds"),
            "{}",
            text(&out)
        );
        let theirs = session_of(&d, &b, "theirs");
        let id_b = queued_live(&d, &theirs);
        assert_eq!(answering(&d), Some(host.pid), "the same process");

        for id in ids.iter().copied().chain([left]) {
            lands(&d, d.repo.dir(), id);
        }
        lands(&d, b.dir(), id_b);
        assert_eq!(answering(&d), Some(host.pid), "one host process throughout");
    });
}

/// `sluice hand-over` run by the sluice at `copy` in `d`'s repository.
fn hand_over_from(d: &OnDisk, copy: &Path) -> std::process::Output {
    let mut c = Command::new(copy);
    c.current_dir(d.repo.dir())
        .env_clear()
        .envs(support::env_of(&d.command(d.repo.dir())))
        .arg("hand-over");
    d.output(c)
}

/// The resident's hand-over, against the real `sluice host`, by `sluice
/// hand-over` (`sluices-runs-end-with-its-host-process@e814b716f3b1`): with
/// no host process, `sluice hand-over` from another sluice starts none and
/// says nothing. With one running a combination's check, it has the host
/// process start afresh in place as that sluice: the same pid, a later
/// `since`, that executable, on the socket it held, and no other process
/// takes the host's lock between the two images. The check goes on as its
/// child, and run again, `sluice hand-over` asks nothing and says nothing.
/// The check's result lands the combination with no check run again; the
/// run's supervisor, a child of the earlier image, is reaped by the new one
/// as it ends, its record gone.
#[test]
fn the_host_process_hands_over() {
    support::in_kit(|kit| {
        use std::os::unix::fs::MetadataExt;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        let held = Held::new(&kit, "host-hands-over-marks");
        let d = OnDisk::new(&kit, "host-hands-over", &held.policy());
        let bin = support::folder(&kit, "host-hands-over-bin");
        let copy = copied(&bin);
        let hand_over = || hand_over_from(&d, &copy);

        let none = hand_over();
        assert!(none.status.success(), "{}", text(&none));
        assert_eq!(text(&none), "");
        assert_eq!(answering(&d), None, "it started a host process");

        let dir = d.session("a");
        let id = queued_live(&d, &dir);
        held.began();
        let first = named(&d).expect("the host process answers");
        let check = held.check().expect("the check runs");
        let supervisor = sluice::protect::parent(check as i32).expect("its supervisor");
        let socket = d.client(d.repo.dir()).paths().socket.clone();
        let inode = std::fs::metadata(&socket).unwrap().ino();

        // Another process asks for the host's lock all through the hand-over,
        // on one descriptor opened once: an open in the host's folder is a
        // file event on Linux, and a taken lock makes none.
        let stop = Arc::new(AtomicBool::new(false));
        let asking = {
            let (stop, lock) = (stop.clone(), d.client(d.repo.dir()).paths().lock());
            std::thread::spawn(move || {
                let file = std::fs::OpenOptions::new().write(true).open(&lock).unwrap();
                let mut took = 0u32;
                while !stop.load(Ordering::SeqCst) {
                    if file.try_lock().is_ok() {
                        took += 1;
                        file.unlock().unwrap();
                    }
                }
                took
            })
        };
        let out = hand_over();
        stop.store(true, Ordering::SeqCst);
        assert_eq!(asking.join().unwrap(), 0, "another took the host's lock");
        assert!(out.status.success(), "{}", text(&out));
        assert!(
            text(&out).contains(&format!("started afresh as {}", copy.display())),
            "{}",
            text(&out)
        );
        let now = named(&d).expect("it answers");
        assert_eq!(now.pid, first.pid);
        assert_ne!(now.since, first.since);
        assert_eq!(now.program.as_deref(), Some(copy.as_path()));
        assert_eq!(
            std::fs::metadata(&socket).unwrap().ino(),
            inode,
            "the same socket"
        );
        assert!(alive(check), "the check goes on");
        assert_eq!(
            sluice::protect::parent(supervisor),
            Some(first.pid as i32),
            "its supervisor is the host process's child"
        );

        let again = hand_over();
        assert!(again.status.success(), "{}", text(&again));
        assert_eq!(text(&again), "", "it asked again");
        assert_eq!(named(&d).unwrap().since, now.since);

        held.go();
        lands(&d, d.repo.dir(), id);
        assert_eq!(held.runs(), 1, "no check ran again");
        support::until_path(&kit, &workers_dir(&d).join(supervisor.to_string()), false);
        assert!(
            nix::sys::signal::kill(nix::unistd::Pid::from_raw(supervisor), None).is_err(),
            "reaped, no zombie"
        );
    });
}

/// A hand-over passes a running `sluice exec` on
/// (`sluices-runs-end-with-its-host-process@8c04415934c9`): a session's
/// command that runs when another sluice has the host process start
/// afresh in place goes on as its child, counted in the new image's room;
/// its client reads what it writes before the hand-over and after it, and
/// takes its exit, with nothing said of the host process ending.
#[test]
fn a_hand_over_passes_a_running_exec_on() {
    support::in_kit(|kit| {
        let held = Held::new(&kit, "exec-handed-over-marks");
        let d = OnDisk::new(&kit, "exec-handed-over", POLICY);
        let bin = support::folder(&kit, "exec-handed-over-bin");
        let copy = copied(&bin);
        let dir = d.session("a");
        let script = held.path("command.sh");
        std::fs::write(
            &script,
            format!(
                "echo before\necho $$ > {pid}\necho began > {began}\nread go < {go}\n\
                 echo after\nexit 7\n",
                pid = held.path("pid").display(),
                began = held.path("began").display(),
                go = held.path("go").display(),
            ),
        )
        .unwrap();
        let (said, errors) = (held.path("stdout"), held.path("stderr"));
        let mut c = d.command(&dir);
        c.args(["exec", "main", "--", "sh", script.to_str().unwrap()])
            .stdout(std::fs::File::create(&said).unwrap())
            .stderr(std::fs::File::create(&errors).unwrap());
        let mut client = support::started(&kit, "sluice", c);
        held.began();
        let command: u32 = std::fs::read_to_string(held.path("pid"))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let first = named(&d).expect("the host process answers");

        let out = hand_over_from(&d, &copy);
        assert!(out.status.success(), "{}", text(&out));
        let now = named(&d).expect("it answers");
        assert_eq!(now.pid, first.pid);
        assert_ne!(now.since, first.since, "it started afresh");
        let doc = overview_of(&d);
        assert_eq!(
            doc["room"]["sessions"], 1,
            "the run counts in the new image's room: {doc}"
        );
        assert!(alive(command), "the command goes on: {}", host_logs(&d));

        held.go();
        let status = support::ended(&mut client);
        let said = std::fs::read_to_string(&said).unwrap();
        let errors = std::fs::read_to_string(&errors).unwrap();
        let all = format!("{said}{errors}\n{}", host_logs(&d));
        assert!(!errors.contains("ended before the command did"), "{all}");
        assert_eq!(status.code(), Some(7), "{all}");
        assert!(said.contains("before\n"), "{all}");
        assert!(said.contains("after\n"), "{all}");
    });
}

/// The sluice at `copy` run with `args` in `d`'s repository, with `d`'s
/// environment.
fn copy_in(d: &OnDisk, copy: &Path, args: &[&str]) -> std::process::Output {
    let mut c = Command::new(copy);
    c.current_dir(d.repo.dir())
        .env_clear()
        .envs(support::env_of(&d.command(d.repo.dir())))
        .args(args);
    d.output(c)
}

/// `sluice daemon` of the sluice at `copy`, started in `d`'s repository
/// as a service manager starts one and kept running until the kit ends,
/// once it answers. The kit stops it with the copy's own `sluice host
/// --stop`: a host process of a version ends only for a sluice as new as
/// it.
fn daemon_of(kit: &Kit, d: &OnDisk, copy: &Path) -> weir_resident::children::Child {
    let env = support::env_of(&d.command(d.repo.dir()));
    let mut c = Command::new(copy);
    c.current_dir(d.repo.dir())
        .env_clear()
        .envs(sluice::host_process::environment::kept(env.clone()))
        .arg("daemon")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut stop = Command::new(copy);
    stop.args(["host", "--stop"]).env_clear().envs(env);
    let child = tokio::runtime::Handle::current()
        .block_on(kit.serve(
            Call::new("sluice", c, sluice::programs::LONGEST),
            Call::new("sluice", stop, sluice::programs::LONGEST),
        ))
        .expect("the daemon starts");
    let paths = d.client(d.repo.dir()).paths().clone();
    support::Watched::new(kit).until_holds(&paths.version(), &format!("\"pid\":{}", child.pid()));
    support::until_path(kit, &paths.socket, true);
    child
}

/// `sluice overview --json` of `d`'s repository by the sluice at `copy`:
/// its `host_process`.
fn host_process_by(d: &OnDisk, copy: &Path) -> serde_json::Value {
    let out = copy_in(d, copy, &["overview", "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    serde_json::from_slice::<serde_json::Value>(&out.stdout).unwrap()["host_process"].clone()
}

/// The host process that the sluice at `copy` starts as `sluice daemon` in
/// `d`'s repository, as its overview gives it; then stopped by that sluice,
/// and `host/newest` removed, so the next starts afresh.
fn host_process_of(kit: &Kit, d: &OnDisk, copy: &Path) -> serde_json::Value {
    let _daemon = daemon_of(kit, d, copy);
    let process = host_process_by(d, copy);
    let stop = copy_in(d, copy, &["host", "--stop"]);
    assert!(stop.status.success(), "{}", text(&stop));
    std::fs::remove_file(d.client(d.repo.dir()).paths().newest()).unwrap();
    process
}

/// A sluice reads its version from `sluice.version` beside its executable,
/// resolved through every link
/// (`a-tool-reads-its-version-from-the-package-that-installed-it`): a copy
/// with `9.8.7` beside it, run directly and through a link in another
/// folder, starts a host process of 9.8.7; with no file beside it, or one
/// that holds `9.8`, it has no version, and the host process it starts
/// names none.
#[test]
fn a_sluice_reads_its_version_beside_its_executable() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "reads-its-version", POLICY);
        let versioned = packaged(&kit, "reads-its-version-bin", Some("9.8.7\n"));
        let link = support::folder(&kit, "reads-its-version-link").join("sluice");
        std::os::unix::fs::symlink(&versioned, &link).unwrap();
        let none = packaged(&kit, "reads-its-version-none", None);
        let short = packaged(&kit, "reads-its-version-short", Some("9.8\n"));
        for (copy, version) in [
            (&versioned, serde_json::json!("9.8.7")),
            (&link, serde_json::json!("9.8.7")),
            (&none, serde_json::Value::Null),
            (&short, serde_json::Value::Null),
        ] {
            let process = host_process_of(&kit, &d, copy);
            assert_eq!(process["version"], version, "{}: {process}", copy.display());
        }
    });
}

/// A command's hello names its version, its revision and its build, and
/// the host process it starts names them in the overview: the revision
/// and the build that the copy's `--version` prints.
#[test]
fn the_hello_names_the_version_the_revision_and_the_build() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "hello-names", POLICY);
        let copy = packaged(&kit, "hello-names-bin", Some("9.8.7\n"));
        let line = copy_in(&d, &copy, &["--version"]);
        assert!(line.status.success(), "{}", text(&line));
        let line = String::from_utf8(line.stdout).unwrap();
        let (revision, build) = line
            .trim_end()
            .strip_prefix("sluice revision ")
            .and_then(|rest| rest.split_once(", built by "))
            .unwrap_or_else(|| panic!("the revision line: {line:?}"));
        let process = host_process_of(&kit, &d, &copy);
        assert_eq!(process["version"], "9.8.7", "{process}");
        assert_eq!(process["revision"], revision, "{process}");
        assert_eq!(process["build"], build, "{process}");
        assert_eq!(revision, sluice::REVISION);
        assert_eq!(build, sluice::BUILD);
    });
}

/// A sluice of no version counts older than every version
/// (`a-tool-reads-its-version-from-the-package-that-installed-it`): a host
/// process of 9.0.0 answers it, and it asks for nothing and uses that
/// process as it is; its ask to end that process is refused, naming 9.0.0
/// and it; with `host/newest` at 9.0.0 and no host process, it starts none,
/// exits 3, and names its revision and the file to remove; with
/// `host/newest` absent, or naming no version, it starts one.
#[test]
fn a_sluice_of_no_version_uses_a_versioned_host_process_as_it_is() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "no-version", POLICY);
        let nine = packaged(&kit, "no-version-nine", Some("9.0.0\n"));
        let none = packaged(&kit, "no-version-none", None);
        let newest = d.client(d.repo.dir()).paths().newest();

        let daemon = daemon_of(&kit, &d, &nine);
        let started = host_process_by(&d, &nine);
        assert_eq!(started["version"], "9.0.0", "{started}");
        assert_eq!(started["pid"], daemon.pid(), "{started}");
        let used = host_process_by(&d, &none);
        assert_eq!(used, started, "the host process as it was");

        let ask = copy_in(&d, &none, &["host", "--stop"]);
        assert!(!ask.status.success(), "{}", text(&ask));
        for words in [
            format!("a sluice of no version (revision {})", sluice::REVISION),
            "this host process, sluice 9.0.0".to_string(),
        ] {
            assert!(text(&ask).contains(&words), "{words:?} in {}", text(&ask));
        }
        assert_eq!(host_process_by(&d, &nine), started, "it goes on as it was");

        let stop = copy_in(&d, &nine, &["host", "--stop"]);
        assert!(stop.status.success(), "{}", text(&stop));
        let refused = copy_in(&d, &none, &["host"]);
        assert_eq!(refused.status.code(), Some(3), "{}", text(&refused));
        for words in [
            format!(
                "a sluice of no version (revision {}) starts no host process",
                sluice::REVISION
            ),
            "sluice 9.0.0 has run as this host's process".to_string(),
            format!("remove {}", newest.display()),
        ] {
            assert!(
                text(&refused).contains(&words),
                "{words:?} in {}",
                text(&refused)
            );
        }
        assert_eq!(answering(&d), None, "it started a host process");

        std::fs::remove_file(&newest).unwrap();
        for record in ["absent", "naming no version"] {
            let ours = daemon_of(&kit, &d, &none);
            let process = host_process_by(&d, &none);
            assert_eq!(process["pid"], ours.pid(), "{record}: {process}");
            assert_eq!(process["version"], serde_json::Value::Null, "{process}");
            let stop = copy_in(&d, &none, &["host", "--stop"]);
            assert!(stop.status.success(), "{}", text(&stop));
        }
    });
}

/// An attached host process outlives its queue (the new version of
/// `an-idle-host-process-ends` that
/// `sluice-host-takes-a-previews-ask-from-its-drives-store` proposes): with
/// an account's `host.toml` naming `d1`, the host process that a command
/// started lands its one submission and still runs three ticks later,
/// nothing following it; once that `host.toml` is removed, it ends within
/// two ticks.
#[test]
fn an_attached_host_process_outlives_its_queue() {
    support::in_kit(|kit| {
        let held = Held::new(&kit, "attached-host-marks");
        let d = OnDisk::new(&kit, "attached-host", &held.policy());
        let file = d.config.join("flume/accounts/acct-1/host.toml");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        weir_attach::write_attachment(
            &file,
            &weir_attach::Attachment {
                host_id: "hst-21fe31dfa154a261626bf854046fd227".into(),
                account_id: "acct-1".into(),
                cloud_origin: weir_attach::Origin::of_address("http://127.0.0.1:9").unwrap(),
                drives: vec![weir_attach::Drive {
                    id: "d1".into(),
                    name: None,
                    stores: vec![sluice_store::drive::STORE.into()],
                }],
                tools: Default::default(),
            },
        )
        .unwrap();
        let mut text = std::fs::read_to_string(&file).unwrap();
        text.push_str("\n[registered_repositories]\nd1 = []\n");
        std::fs::write(&file, text).unwrap();
        let a = d.session("a");
        let id = queued_live(&d, &a);
        held.began();
        held.go();
        lands(&d, d.repo.dir(), id);
        let pid = answering(&d).expect("the host process runs");
        let tick = std::time::Duration::from_secs(3);
        std::thread::sleep(tick * 3);
        assert!(alive(pid), "{}", host_logs(&d));
        assert_eq!(answering(&d), Some(pid));

        std::fs::remove_file(&file).unwrap();
        let by = std::time::Instant::now() + tick * 2;
        while alive(pid) {
            assert!(
                std::time::Instant::now() < by,
                "it runs two ticks on: {}",
                host_logs(&d)
            );
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    });
}

/// The resident's end, against the real `sluice host`
/// (`sluices-runs-end-with-its-host-process@e814b716f3b1`): a host process
/// that a command started ends once its queues are empty and nothing
/// follows it, and its socket with it. A `sluice host` running a
/// combination's check, which another sluice had start afresh in place,
/// stops on `SIGTERM`: it exits 0, its socket is gone, its log says so, and
/// it has ended the run it took in the hand-over, whose group no record
/// names after it; the run has no outcome, and the host process that the
/// next command starts tests the combination again.
#[test]
fn the_host_process_ends() {
    support::in_kit(|kit| {
        let held = Held::new(&kit, "host-ends-marks");
        let d = OnDisk::new(&kit, "host-ends", &held.policy());
        let socket = d.client(d.repo.dir()).paths().socket.clone();
        let a = d.session("a");
        let id = queued_live(&d, &a);
        held.began();
        held.go();
        lands(&d, d.repo.dir(), id);
        ends(&d);
        assert!(!socket.exists(), "its socket went with it");

        // b is queued first, under a host process that passes only when
        // asked, which is then stopped: the host process the test starts finds
        // b in play as it starts, so it lives on to test it, however slowly it
        // starts, and no idle end comes first.
        let id = queued(&d, "b");
        assert!(
            answering(&d).is_some(),
            "the host process that passes when asked"
        );
        stopped(&d);
        assert!(!socket.exists(), "its socket went with it");
        let mut host = Resident::start(&d, d.repo.dir(), "host");
        support::until_path(&kit, &socket, true);
        assert_eq!(answering(&d), Some(host.pid()));
        held.began();
        let first = named(&d).unwrap();
        let bin = support::folder(&kit, "host-ends-bin");
        let out = hand_over_from(&d, &copied(&bin));
        assert!(out.status.success(), "{}{}", text(&out), host_logs(&d));
        let now = named(&d).expect("it answers");
        assert_eq!(now.pid, first.pid, "{}", host_logs(&d));
        assert_ne!(now.since, first.since);
        let check = held.check().expect("the check goes on");

        let status = host.stop();
        assert_eq!(status.code(), Some(0), "{}", host_logs(&d));
        assert!(!socket.exists());
        assert!(
            host_logs(&d).contains("sluice host: signalled to stop; it ends"),
            "{}",
            host_logs(&d)
        );
        assert!(!alive(check), "{}", host_logs(&d));
        assert_eq!(held.check(), None);
        assert!(recorded_groups(&d).is_empty(), "{:?}", recorded_groups(&d));

        let wait = waiting(&d, id);
        held.began();
        held.go();
        let out = wait.join().unwrap();
        assert!(out.status.success(), "{}", text(&out));
        assert!(text(&out).contains("landed"), "{}", text(&out));
        assert_eq!(held.runs(), 3, "tested again");
    });
}

/// The resident's sweep at start, against the real `sluice host`
/// (`workers-end-with-their-owner@292e869158d6`; `nothing-detached@f807c7f5fcea`):
/// a combination's check is a worker of `sluice host`, its parent chain
/// reaching it, in a process group of its own that the host's state
/// names. Killed with `SIGKILL`, the host process leaves the check
/// running; the next host process's children's sweep ends its group
/// before it starts a child, and the host tests the combination again,
/// which lands.
#[test]
fn the_host_process_owns_its_workers() {
    support::in_kit(|kit| {
        let held = Held::new(&kit, "host-workers-marks");
        let d = OnDisk::new(&kit, "host-workers", &held.policy());
        let dir = d.session("a");
        let id = queued_live(&d, &dir);
        held.began();
        let host = answering(&d).expect("the host process runs");
        let check = held.check().expect("the check runs");
        let supervisor = sluice::protect::parent(check as i32).expect("its parent");
        assert_eq!(
            sluice::protect::parent(supervisor),
            Some(host as i32),
            "the check's parent chain reaches sluice host"
        );
        assert_ne!(group_of(check), group_of(host));
        assert_ne!(group_of(supervisor as u32), group_of(host));
        let groups = recorded_groups(&d);
        assert!(groups.contains(&group_of(check).unwrap()), "{groups:?}");
        assert!(groups.contains(&supervisor), "{groups:?}");

        signal(host, nix::sys::signal::Signal::SIGKILL);
        ends(&d);
        assert!(alive(check), "the check outlives a killed host process");
        let wait = waiting(&d, id);
        held.began();
        assert!(!alive(check), "the next host process ended it");
        held.go();
        let out = wait.join().unwrap();
        assert!(out.status.success(), "{}", text(&out));
        assert_eq!(held.runs(), 2, "tested again");
    });
}

/// The mark of a preview or of a run, `SLUICE_PREVIEW` or `SLUICE_RUN_ID`, in
/// the environment that the process `pid` started with; `None` where it has
/// neither. The host shows sluice's own
/// processes' environments, so one that reads empty fails the test.
fn mark_of(pid: u32) -> Option<String> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let pid = Pid::from_u32(pid);
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_environ(UpdateKind::Always),
    );
    let environment = system.process(pid).expect("it runs").environ().to_vec();
    assert!(!environment.is_empty(), "its environment is hidden");
    let marks = ["SLUICE_PREVIEW=", "SLUICE_RUN_ID="];
    environment
        .iter()
        .filter_map(|e| e.to_str())
        .find(|e| marks.iter().any(|mark| e.starts_with(mark)))
        .map(Into::into)
}

/// A preview's server, or a check, may start sluice's host process, by a command or a
/// git write that wakes it, or as `sluice daemon` itself.
/// Neither the host process nor the supervisor of a check that it starts
/// carries the mark of what started it, by which the release would end them.
#[test]
fn a_host_process_that_a_preview_starts_carries_no_mark_of_it() {
    support::in_kit(|kit| {
        let held = Held::new(&kit, "host-preview-marks");
        let d = OnDisk::new(&kit, "host-preview", &held.policy());
        let dir = d.session("a");
        let mut woke = d.command(&dir);
        woke.env("SLUICE_PREVIEW", "a-preview")
            .env("SLUICE_RUN_ID", "a-run")
            .args(["submit", "main", "--no-wait", "--json"]);
        let id = submitted(d.output(woke));
        held.began();
        let host = answering(&d).expect("the submit started a host process");
        let check = held.check().expect("the check runs");
        let supervisor = sluice::protect::parent(check as i32).expect("its parent");
        assert_eq!(mark_of(host), None);
        assert_eq!(mark_of(supervisor as u32), None);
        held.go();
        lands(&d, &dir, id);
        stopped(&d);

        let mark = std::ffi::OsStr::new("a-run");
        let mut daemon =
            Resident::start_with(&d, d.repo.dir(), "daemon", &[("SLUICE_RUN_ID", mark)]);
        support::until_path(&kit, &d.client(d.repo.dir()).paths().socket, true);
        assert_eq!(answering(&d), Some(daemon.pid()), "{}", daemon.said());
        assert_eq!(mark_of(daemon.pid()), None);
        daemon.stop();
    });
}

/// The events of the store of the drive `drive` of `d`'s host,
/// `host/stores/sluice_<drive>/`, opened as `sluice host` opens it, read
/// once no host process holds it.
pub(crate) fn drive_store_events(d: &OnDisk, drive: &str) -> Vec<(String, serde_json::Value)> {
    let folder = d.state.join(format!("sluice/host/stores/sluice_{drive}"));
    assert!(
        folder.join("eventlog.db").is_file(),
        "no store in {}: {}",
        folder.display(),
        host_logs(d)
    );
    let stores = sluice_store::drive::Stores::new(
        &d.state.join("sluice/host"),
        d.kit().tasks(),
        sluice_store::drive::SPOKEN,
        sluice::store_build(),
    );
    let events = stores
        .events(&sluice_store::drive::Drive::named(drive))
        .expect("the drive's store opens and its events read");
    tokio::runtime::Handle::current().block_on(stores.shut());
    events
}

/// The line of each check result that `sluice_local` holds, in the order
/// they were recorded, read as [`drive_store_events`] reads its events.
pub(crate) fn recorded_results(d: &OnDisk) -> Vec<serde_json::Value> {
    let stores = sluice_store::drive::Stores::new(
        &d.state.join("sluice/host"),
        d.kit().tasks(),
        sluice_store::drive::SPOKEN,
        sluice::store_build(),
    );
    let rows = stores
        .rows(
            &sluice_store::drive::Drive::local(),
            r#"select "line" from "check_results" order by "n", "place""#,
        )
        .expect("the drive's store opens and its results read");
    tokio::runtime::Handle::current().block_on(stores.shut());
    rows.iter()
        .map(|row| {
            let line = row["line"].as_str().expect("a result's line");
            serde_json::from_str(line).unwrap_or_else(|e| panic!("{line}: {e}"))
        })
        .collect()
}

/// The events that say a submission's life, in their order. None says that a
/// combination passed: the ends of its runs do.
const LIFE: [&str; 5] = [
    "v8.WorkSubmitted",
    "v8.CombinationFormed",
    "v8.RunFinished",
    "v8.LandingStarted",
    "v8.LandingCompleted",
];

/// The repository that the first submission among `events` is of.
fn submitted_repository(events: &[(String, serde_json::Value)]) -> String {
    events
        .iter()
        .find(|(name, _)| name == "v8.WorkSubmitted")
        .and_then(|(_, args)| args["repository"].as_str())
        .expect("a submission names its repository")
        .to_owned()
}

/// The submissions among `events`, by their numbers: the store's
/// order gives those, from the first number on.
fn numbered(events: &[(String, serde_json::Value)]) -> Vec<(u64, &serde_json::Value)> {
    let first = events
        .iter()
        .find(|(name, _)| name == "v8.SubmissionNumberingStarted")
        .and_then(|(_, args)| args["first_submission_number"].as_u64())
        .expect("the first number");
    let came = events.iter().filter(|(name, _)| name == "v8.WorkSubmitted");
    (first..).zip(came.map(|(_, args)| args)).collect()
}

/// The events of sluice's store of the host of `d`'s host,
/// `host/stores/sluice_host/`, which belongs to no drive, opened as
/// `sluice host` opens it, read once no host process holds it.
pub(crate) fn host_store_events(d: &OnDisk) -> Vec<(String, serde_json::Value)> {
    let folder = d.state.join("sluice/host/stores/sluice_host");
    assert!(
        folder.join("eventlog.db").is_file(),
        "no store in {}: {}",
        folder.display(),
        host_logs(d)
    );
    let stores = sluice_store::drive::Stores::new(
        &d.state.join("sluice/host"),
        d.kit().tasks(),
        sluice_store::drive::SPOKEN,
        sluice::store_build(),
    );
    let events = stores
        .host_store()
        .events()
        .expect("the store of the host opens and its events read");
    tokio::runtime::Handle::current().block_on(stores.shut());
    events
}

/// The drive's store beside the real `sluice host`
/// (`a-submissions-drive-is-the-one-its-caller-names`,
/// `a-store-of-a-drive-is-named-by-its-store-and-its-drive`): with no
/// account's `host.toml`, a submission that names the drive `d1` lands,
/// and then one that names none. While the first's check runs, a second
/// `sluice host` on the same state folder ends at once, and the first
/// holds the store. Once the host stops, `host/stores/sluice_d1/` holds
/// the delivery of the first's outcome and `host/stores/sluice_local/` the
/// second's, and neither holds the other's. The branch's own drive, `local`
/// for a repository that no drive registers, holds what was decided of
/// both, the first with the drive that it names.
#[test]
fn the_drives_store_beside_the_host_process() {
    support::in_kit(|kit| {
        let held = Held::new(&kit, "drive-store-marks");
        let d = OnDisk::new(&kit, "drive-store", &held.policy());
        let first = d.session("a");
        let second = d.session("b");
        let named_id = submitted(sluice_in(
            &d,
            &first,
            &["submit", "main", "--no-wait", "--json", "--drive", "d1"],
        ));
        held.began();
        let pid = answering(&d).expect("the host process runs");
        let out = sluice_in(&d, d.repo.dir(), &["host"]);
        assert!(out.status.success(), "{}", text(&out));
        assert!(
            text(&out).contains("another host process holds"),
            "{}",
            text(&out)
        );
        assert_eq!(answering(&d), Some(pid), "the first holds the store");
        held.go();
        lands(&d, d.repo.dir(), named_id);
        let unnamed = queued_live(&d, &second);
        held.began();
        held.go();
        lands(&d, d.repo.dir(), unnamed);
        stopped(&d);
        let local = drive_store_events(&d, "local");
        let named = drive_store_events(&d, "d1");
        let repository = submitted_repository(&local);
        for (events, drive, id) in [(&named, "d1", named_id), (&local, "local", unnamed)] {
            let keys: Vec<&str> = events
                .iter()
                .filter(|(name, _)| name == "v4.Delivery")
                .filter_map(|(_, args)| args["key"].as_str())
                .collect();
            let landed = format!("{repository}:main:{id}:landed");
            assert_eq!(keys, [landed.as_str()], "{drive}: {events:?}");
        }
        assert!(
            !named.iter().any(|(name, _)| name.starts_with("v8.")),
            "d1 decides nothing: {named:?}"
        );
        let said: Vec<&(String, serde_json::Value)> = local
            .iter()
            .filter(|(name, _)| LIFE.contains(&name.as_str()))
            .collect();
        let names: Vec<&str> = said.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, [LIFE, LIFE].concat(), "{said:?}");
        let numbered = numbered(&local);
        for (of, id, drive) in [
            (&said[..5], named_id, serde_json::json!("d1")),
            (&said[5..], unnamed, serde_json::Value::Null),
        ] {
            let [submitted, formed, finished, landing, landed] = [0, 1, 2, 3, 4].map(|n| &of[n].1);
            assert!(numbered.contains(&(id, submitted)), "{of:?}");
            assert_eq!(submitted["drive_id"], drive, "{of:?}");
            let submission = &submitted["submission_id"];
            assert_eq!(
                formed["submission_ids"],
                serde_json::json!([submission]),
                "{of:?}"
            );
            let run = local.iter().find(|(name, args)| {
                name == "v8.RunPlanned" && args["run_id"] == finished["run_id"]
            });
            let (_, run) = run.expect("the run was planned");
            assert_eq!(run["combination_id"], formed["combination_id"], "{of:?}");
            let commits = landing["commits"].as_array().unwrap();
            assert_eq!(commits.len(), 1, "{of:?}");
            assert_eq!(commits[0]["submission_id"], *submission, "{of:?}");
            assert_eq!(landed["landing_id"], landing["landing_id"], "{of:?}");
        }
    });
}

/// A `sluice daemon` of `d`, once it listens: a read starts no host, and a
/// `sluice host` ends a moment after its last work, so a test that reads
/// after a landing keeps one running.
fn kept(kit: &Kit, d: &OnDisk) -> Resident {
    let socket = d.client(d.repo.dir()).paths().socket.clone();
    let daemon = Resident::start(d, d.repo.dir(), "daemon");
    support::until_path(kit, &socket, true);
    daemon
}

/// Submission `id`'s delivery number, as its status in `dir` gives it.
fn delivery_number(d: &OnDisk, dir: &Path, id: u64) -> u64 {
    let out = sluice_in(d, dir, &["status", &id.to_string(), "--json"]);
    assert!(out.status.success(), "{}", text(&out));
    let doc: serde_json::Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
    doc["delivery"]["number"]
        .as_u64()
        .unwrap_or_else(|| panic!("#{id} gives no delivery number: {doc}"))
}

/// `sluices-outcomes-are-events-of-its-store@585ed9de9fae`, through the
/// real `sluice host`: a landing from a worktree that names no drive is one
/// `v4.Delivery` in `sluice_local`, under `<repository>:main:<id>:landed`;
/// `sluice status <id> --json` gives its number, the same once the host
/// process stops and starts again.
#[test]
fn a_landing_is_a_delivery_in_its_drives_store() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "delivery-store", POLICY);
        let mut daemon = kept(&kit, &d);
        let dir = d.session("a");
        let id = queued_live(&d, &dir);
        lands(&d, d.repo.dir(), id);
        let before = delivery_number(&d, &dir, id);
        daemon.stop();
        let mut daemon = kept(&kit, &d);
        let again = delivery_number(&d, &dir, id);
        assert_eq!(again, before, "the number stands across a restart");
        daemon.stop();
        ends(&d);
        let events = drive_store_events(&d, "local");
        let repository = submitted_repository(&events);
        let key = format!("{repository}:main:{id}:landed");
        let deliveries: Vec<_> = events
            .iter()
            .filter(|(name, args)| name == "v4.Delivery" && args["key"] == key.as_str())
            .collect();
        assert_eq!(deliveries.len(), 1, "one delivery under {key}: {events:?}");
    });
}

/// `sluices-outcomes-are-events-of-its-store@585ed9de9fae`, through the
/// real `sluice host`: a landing submitted naming the drive `d1`, which no
/// account's `host.toml` names, is read from that drive's store once the
/// host process stops and starts again, before anything commits to it:
/// `sluice inbox --json` in its worktree hands it over.
#[test]
fn a_drives_deliveries_are_read_after_the_host_starts_again() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "delivery-restart", POLICY);
        let dir = d.session("a");
        let id = submitted(sluice_in(
            &d,
            &dir,
            &["submit", "main", "--no-wait", "--json", "--drive", "d1"],
        ));
        lands(&d, d.repo.dir(), id);
        stopped(&d);
        let mut daemon = kept(&kit, &d);
        let out = sluice_in(&d, &dir, &["inbox", "--json"]);
        assert!(out.status.success(), "{}\n{}", text(&out), host_logs(&d));
        let doc: serde_json::Value =
            serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
        let ids: Vec<u64> = doc["outcomes"]
            .as_array()
            .expect("outcomes")
            .iter()
            .filter_map(|o| o["id"].as_u64())
            .collect();
        assert_eq!(ids, [id], "{doc}");
        assert_eq!(
            doc["outcomes"][0]["delivery"]["key"],
            format!("{id}:landed").as_str()
        );
        daemon.stop();
    });
}

/// `sluice-outcomes-reads-every-delivery-after-a-position@835d1815bb15`,
/// through the real `sluice host`
/// (`logic-is-tested-as-units-and-few-tests-run-the-binary@0846785784c9`):
/// a landing from a worktree that names no drive is given by `sluice
/// outcomes --json` in the repository, with its delivery's key and a
/// position at the number a status gives, and a read past that position
/// gives no outcome and the same position. `sluice inbox --json` in the
/// worktree hands it over and `sluice confirm <id>:landed` there confirms
/// it; the inbox then gives no outcome, a status gives the delivery done,
/// and `sluice outcomes --json` still gives the landing, since the read
/// holds no position for its reader. Once the host stops, `sluice_local`
/// holds, under the landing's key, one `v4.Delivery`, a `v4.Handover` by
/// `inbox` and one `v4.Confirmation` by the worktree's reader: the real
/// store takes each event those commands commit.
#[test]
fn a_landing_is_read_handed_over_and_confirmed_through_the_host() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "delivery-read", POLICY);
        let mut daemon = kept(&kit, &d);
        let dir = d.session("a");
        let id = queued_live(&d, &dir);
        lands(&d, d.repo.dir(), id);
        let key = format!("{id}:landed");
        let read = |at: &Path, args: &[&str]| -> serde_json::Value {
            let out = sluice_in(&d, at, args);
            assert!(out.status.success(), "{}\n{}", text(&out), host_logs(&d));
            serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)))
        };
        let ids = |doc: &serde_json::Value| -> Vec<u64> {
            doc["outcomes"]
                .as_array()
                .unwrap_or_else(|| panic!("outcomes: {doc}"))
                .iter()
                .filter_map(|o| o["id"].as_u64())
                .collect()
        };

        let number = delivery_number(&d, &dir, id);
        let first = read(d.repo.dir(), &["outcomes", "--json"]);
        assert_eq!(ids(&first), [id], "{first}");
        assert_eq!(
            first["outcomes"][0]["delivery"]["key"],
            key.as_str(),
            "{first}"
        );
        assert_eq!(first["position"], number, "{first}");
        let position = number.to_string();
        let past = read(d.repo.dir(), &["outcomes", "--after", &position, "--json"]);
        assert_eq!(past["outcomes"], serde_json::json!([]), "{past}");
        assert_eq!(past["position"], number, "{past}");

        let inbox = read(&dir, &["inbox", "--json"]);
        assert_eq!(ids(&inbox), [id], "{inbox}");
        assert_eq!(
            inbox["outcomes"][0]["delivery"]["key"],
            key.as_str(),
            "{inbox}"
        );
        let out = sluice_in(&d, &dir, &["confirm", &key]);
        assert!(out.status.success(), "{}\n{}", text(&out), host_logs(&d));
        let said = text(&out);
        for word in [key.as_str(), &format!("#{id}"), "main", "landed"] {
            assert!(said.contains(word), "{word} not in {said}");
        }
        let after = read(&dir, &["inbox", "--json"]);
        assert_eq!(after["outcomes"], serde_json::json!([]), "{after}");
        let status = read(&dir, &["status", &id.to_string(), "--json"]);
        assert_eq!(status["delivery"]["state"], "done", "{status}");
        let again = read(d.repo.dir(), &["outcomes", "--json"]);
        assert_eq!(ids(&again), [id], "{again}");
        assert_eq!(
            again["outcomes"][0]["delivery"]["key"],
            key.as_str(),
            "{again}"
        );

        daemon.stop();
        let events = drive_store_events(&d, "local");
        let repository = submitted_repository(&events);
        let full = format!("{repository}:main:{key}");
        let reader = format!("{repository}:unit/a");
        let under: Vec<_> = events
            .iter()
            .filter(|(_, args)| args["key"] == full.as_str())
            .collect();
        let named = |name: &str| -> Vec<&serde_json::Value> {
            under
                .iter()
                .filter(|(n, _)| n == name)
                .map(|(_, args)| args)
                .collect()
        };
        assert_eq!(named("v4.Delivery").len(), 1, "{under:?}");
        assert!(
            named("v4.Handover")
                .iter()
                .any(|args| args["by"] == "inbox"),
            "a hand-over by inbox under {full}: {under:?}"
        );
        let confirmations = named("v4.Confirmation");
        assert_eq!(confirmations.len(), 1, "{under:?}");
        assert_eq!(confirmations[0]["reader"], reader.as_str(), "{under:?}");
    });
}

/// The main path of `sluice status`, through the real `sluice host`: with no
/// host process running, a submission landed on origin's `main`, and on origin
/// a branch that another host pushed, which this host has never fetched,
/// `sluice status <id> --json` starts no host process, says that none runs and
/// exits 3 (`a-read-of-sluice-changes-nothing`). Once a wait holds the host
/// process and its first reading settled, `sluice refresh` makes the one call
/// to origin, which brings the other host's branch, and the status shows the
/// submission from the store; neither the wait nor the status asks origin
/// anything
/// (`sluice-host-alone-fetches-and-only-when-an-act-asks@5d623c27eb02`). A
/// client of another tool that speaks the protocol, starting no sluice command,
/// gets on the socket what `sluice status main` prints
/// (`flume-has-a-resident@49876bc5c73c`). In a folder in no repository, a
/// status says so and exits 3.
#[test]
fn a_status_is_read_from_the_host_process() {
    support::in_kit(|kit| {
        let (origin, d) = on_origin(&kit, "status-first-reading");
        // Landed, and a round after it that clears what it left on origin, so
        // the next host process has nothing of its own to push.
        let id = queued(&d, "ours");
        let number = id.to_string();
        for args in [["wait", number.as_str()], ["step", "main"]] {
            let out = d.sluice(&args);
            assert!(out.status.success(), "{}", text(&out));
        }
        stopped(&d);
        // The floor of the round's own fetch, which a restart keeps, has
        // passed.
        std::fs::remove_dir_all(d.repo.dir().join(".git/sluice-fetched")).unwrap();
        let other = support::Repo::clone_of(&kit, &origin, "status-first-reading-other");
        let theirs = other.branch("side", "main", &[("side.txt", Some("side\n"))]);
        other.git(&["push", "-q", "origin", "side"]);
        // `side` on origin as this host last fetched it.
        let side = || {
            let name = "refs/remotes/origin/side";
            let out = d
                .repo
                .git_raw(&["for-each-ref", "--format=%(objectname)", name]);
            String::from_utf8(out.stdout).unwrap().trim().to_string()
        };
        assert_eq!(answering(&d), None, "this host's host process runs");
        let out = sluice_in(&d, d.repo.dir(), &["status", &id.to_string(), "--json"]);
        assert_eq!(out.status.code(), Some(3), "{}", text(&out));
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("no sluice host runs"),
            "{}",
            text(&out)
        );
        assert_eq!(answering(&d), None, "a read started a host process");

        // The host process held, its first reading settled, while the
        // refresh, the status and the client ask.
        let before = d.git.count();
        let mut held = subscribed(&d, FollowKind::Wait);
        document(&mut held);
        let waited = d.git.count();
        assert_eq!(side(), "", "fetched before the refresh");
        let out = sluice_in(&d, d.repo.dir(), &["refresh"]);
        assert!(out.status.success(), "{}", text(&out));
        let refreshed = d.git.count();
        assert_eq!(side(), theirs, "the refresh's call brought it");
        let mut c = d.command(d.repo.dir());
        c.args(["status", &id.to_string(), "--json"]);
        let (status, out) = support::run(&kit, "sluice", c);
        assert!(out.status.success(), "{}", text(&out));
        let doc: serde_json::Value =
            serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
        assert_eq!(doc["id"].as_u64(), Some(id), "{doc}");
        assert_eq!(doc["state"], "landed", "{doc}");
        let all = d.git.parented();
        let starts = &all[refreshed..];
        // The one git the status runs is the branch protection's look
        // at its hook.
        let own: Vec<&String> = starts
            .iter()
            .filter(|(pid, args)| {
                *pid == status && !args.contains(" rev-parse ") && !args.contains(" worktree list")
            })
            .map(|(_, args)| args)
            .collect();
        assert!(own.is_empty(), "the status ran git: {own:?}");
        let asked = |starts: &[(u32, String)]| {
            starts
                .iter()
                .filter(|(_, args)| asks_a_remote(args))
                .count()
        };
        let (wait, refresh) = (&all[before..waited], &all[waited..refreshed]);
        assert_eq!(asked(wait), 0, "the wait asked origin: {wait:?}");
        assert_eq!(asked(refresh), 1, "the refresh's one call: {refresh:?}");
        assert_eq!(asked(starts), 0, "the status asked origin: {starts:?}");

        let socket = d.client(d.repo.dir()).paths().socket.clone();
        let stream = UnixStream::connect(&socket).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut writer = stream;
        writeln!(writer, "{{\"hello\":\"flume 0.1.0\"}}").unwrap();
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert!(line.contains("\"version\""), "{line}");
        let folder = std::fs::canonicalize(d.repo.dir()).unwrap();
        writeln!(
            writer,
            "{}",
            serde_json::json!({"ask": "status", "folder": folder, "target": "main"})
        )
        .unwrap();
        let mut answer = String::new();
        reader.read_line(&mut answer).unwrap();
        let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
        let out = sluice_in(&d, d.repo.dir(), &["status", "main"]);
        assert_eq!(answer["output"]["code"], 0, "{answer}");
        assert_eq!(
            answer["output"]["stdout"].as_str().unwrap(),
            String::from_utf8_lossy(&out.stdout),
            "{answer}"
        );

        let nowhere = support::folder(&kit, "status-nowhere");
        let folder = std::fs::canonicalize(&nowhere).unwrap();
        let out = sluice_in(&d, &folder, &["status", "main"]);
        assert_eq!(out.status.code(), Some(3), "{}", text(&out));
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(&format!(
                "sluice: opening the repository at {}",
                folder.display()
            )),
            "{}",
            text(&out)
        );
    });
}

/// A repository whose `main` is on a bare origin, its runs signed by `a`, whose key
/// `d`'s host holds: the remote, and the host.
fn on_origin(kit: &Kit, name: &str) -> (PathBuf, OnDisk) {
    use ssh_key::{Algorithm, PrivateKey};
    let k = PrivateKey::random(&mut rand_core::OsRng, Algorithm::Ed25519).unwrap();
    let policy = format!(
        "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
         [signers.a]\nssh = \"a {}\"\n\n\
         [branches.main]\ntimeout = \"1m\"\nremote = \"origin\"\ntrust = [\"a\"]\n",
        k.public_key().to_openssh().unwrap(),
    );
    let d = OnDisk::new(kit, name, &policy);
    let origin = d.repo.bare_origin();
    let path = d.config.join("signing");
    k.write_openssh_file(&path, ssh_key::LineEnding::LF)
        .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::fs::create_dir_all(d.config.join("sluice")).unwrap();
    std::fs::write(
        d.config.join("sluice/config.toml"),
        format!(
            "[signing]\nsigner = \"a\"\nkey = {:?}\n",
            path.display().to_string()
        ),
    )
    .unwrap();
    (origin, d)
}

/// A submit that sluice host makes more slowly than its client waits for
/// a line, as a push of its head to origin is on a loaded host, is
/// answered: a client of another tool that waits 15 seconds at most for
/// each line, as flume waits 60, reads a `stderr` line within each 15
/// seconds, then the `submitted` answer with the submission's number
/// (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change`).
/// Asked again from the worktree at the same head, the submit gives that
/// submission back, says the head was submitted already, and `main` holds
/// it alone (`a-submit-at-its-live-entrys-head-gives-that-entry-back`).
#[test]
fn a_submit_slower_than_its_clients_wait_for_a_line_is_answered() {
    support::in_kit(|kit| {
        let (_origin, d) = on_origin(&kit, "slow-submit");
        let w = std::fs::canonicalize(d.session("slow")).unwrap();
        drop(d.client(d.repo.dir()).reach().expect("the host process"));
        let socket = d.client(d.repo.dir()).paths().socket.clone();
        let stream = UnixStream::connect(&socket).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(15)))
            .unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut writer = stream;
        let mut line = String::new();
        writeln!(writer, "{{\"hello\":\"flume/0.51.1\"}}").unwrap();
        reader.read_line(&mut line).unwrap();
        assert!(line.contains("\"version\""), "{line}");

        d.git.slow_heads(Some(20));
        let asked = Instant::now();
        let ask = serde_json::json!({
            "ask": "submit", "folder": w, "branch": "main", "no_wait": true, "json": true,
        });
        writeln!(writer, "{ask}").unwrap();
        let mut said = Vec::new();
        let answer = loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(n) if n > 0 => {}
                read => panic!(
                    "no line within 15 seconds, {:?} after the ask: {read:?}; said {said:?}\n{}",
                    asked.elapsed(),
                    host_logs(&d)
                ),
            }
            let line: serde_json::Value = serde_json::from_str(&line).unwrap();
            match line.get("stderr") {
                Some(words) => said.push(words.as_str().unwrap().to_string()),
                None => break line,
            }
        };
        d.git.slow_heads(None);
        assert!(
            asked.elapsed() >= Duration::from_secs(20),
            "the push waited"
        );
        assert!(!said.is_empty(), "lines while the submit was made");
        assert!(
            said.iter().all(|l| l.starts_with("waiting: sluice host ")),
            "{said:?}"
        );
        let output = &answer["submitted"]["output"];
        assert_eq!(output["code"], 0, "{answer}");
        let doc: serde_json::Value =
            serde_json::from_str(output["stdout"].as_str().unwrap()).unwrap();
        let id = doc["id"].as_u64().expect("its number");
        assert!(doc.get("already_submitted").is_none(), "{doc}");

        let out = sluice_in(&d, &w, &["submit", "main", "--no-wait", "--json"]);
        assert!(out.status.success(), "{}", text(&out));
        let again: serde_json::Value =
            serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
        assert_eq!(again["id"].as_u64(), Some(id), "{again}");
        assert_eq!(again["already_submitted"], true, "{again}");
        let out = sluice_in(&d, d.repo.dir(), &["status", "main", "--all", "--json"]);
        assert!(out.status.success(), "{}", text(&out));
        let status: serde_json::Value =
            serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
        let ids: Vec<u64> = status["submissions"]
            .as_array()
            .unwrap_or_else(|| panic!("{status}"))
            .iter()
            .filter_map(|s| s["id"].as_u64())
            .collect();
        assert_eq!(ids, [id], "{status}");
    });
}

/// A pass held by the release of one checkout: a submission under test in
/// a repository whose `[tests] release` runs a script that waits 25 seconds
/// while a file of the test's stands, and notes its start and its end;
/// withdrawn, so the pass after it releases its checkout.
struct HeldPass {
    d: OnDisk,
    check: Held,
    /// The withdrawn submission, and the worktree it was submitted from.
    id: u64,
    from: PathBuf,
    /// Stands while a release waits.
    holds: PathBuf,
    /// `started` and `ended`, a line each, as each release runs.
    releases: PathBuf,
}

impl HeldPass {
    /// The pass under way, its release's script started.
    fn begin(kit: &Kit, name: &str) -> HeldPass {
        let marks = support::folder(kit, &format!("{name}-release"));
        let (holds, releases) = (marks.join("holds"), marks.join("releases"));
        let script = marks.join("release.sh");
        std::fs::write(
            &script,
            format!(
                "echo started >> '{releases}'\nn=0\n\
                 while [ -e '{holds}' ] && [ $n -lt 25 ]; do sleep 1; n=$((n + 1)); done\n\
                 echo ended >> '{releases}'\n",
                releases = releases.display(),
                holds = holds.display(),
            ),
        )
        .unwrap();
        let check = Held::new(kit, &format!("{name}-check"));
        let d = OnDisk::new(
            kit,
            name,
            &check.policy().replace(
                "[tests]\n",
                &format!("[tests]\nrelease = [\"sh\", \"{}\"]\n", script.display()),
            ),
        );
        let from = d.session("held");
        let id = queued_live(&d, &from);
        check.began();
        std::fs::write(&holds, "").unwrap();
        let watched = support::Watched::new(kit);
        let out = sluice_in(&d, &from, &["withdraw", &id.to_string()]);
        assert!(out.status.success(), "{}", text(&out));
        watched.until_holds(&releases, "started");
        HeldPass {
            d,
            check,
            id,
            from,
            holds,
            releases,
        }
    }

    /// Whether the release that holds the pass has ended.
    fn ended(&self) -> bool {
        std::fs::read_to_string(&self.releases)
            .unwrap()
            .contains("ended")
    }

    /// Let the release end now.
    fn let_go(&self) {
        std::fs::remove_file(&self.holds).unwrap();
    }

    /// The read `args` in `dir`, answered while the pass is held, with no
    /// word of when the repository was last read.
    fn read(&self, dir: &Path, args: &[&str]) -> std::process::Output {
        let out = sluice_in(&self.d, dir, args);
        assert!(!self.ended(), "{args:?} waited for the pass");
        assert!(out.status.success(), "{args:?}: {}", text(&out));
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!said.contains("last read it at"), "{args:?}: {said}");
        out
    }
}

/// `a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`:
/// a submission under test is withdrawn, and the pass after it is held by
/// its checkout's release. A status, an overview, a forecast and an inbox
/// asked then are each answered before the release ends, as current, and
/// the status and the overview show the submission withdrawn.
#[test]
fn reads_during_a_held_pass_hold_the_change_before_them() {
    support::in_kit(|kit| {
        let held = HeldPass::begin(&kit, "reads-in-a-held-pass");
        let main = held.d.repo.dir();
        let json = |out: std::process::Output| -> serde_json::Value {
            serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)))
        };
        let status = json(held.read(main, &["status", "main", "--json"]));
        let one = json(held.read(main, &["status", &held.id.to_string(), "--json"]));
        let overview = json(held.read(main, &["overview", "--json"]));
        held.read(&held.from, &["submit", "main", "--check"]);
        held.read(&held.from, &["inbox"]);
        held.let_go();

        // Withdrawn, it is out of the branch's queue and says so by its
        // number.
        assert_eq!(status["depth"], 0, "{status}");
        assert_eq!(status["testing"], 0, "{status}");
        assert_eq!(status["submissions"], serde_json::json!([]), "{status}");
        assert_eq!(one["state"], "withdrawn", "{one}");
        let branch = overview["branches"]
            .as_array()
            .unwrap_or_else(|| panic!("{overview}"))
            .iter()
            .find(|b| b["branch"] == "main")
            .unwrap_or_else(|| panic!("{overview}"));
        assert_eq!(branch["depth"], 0, "{branch}");
        assert_eq!(branch["submissions"], serde_json::json!([]), "{branch}");
    });
}

/// `sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change@82eea48f0777`:
/// on the same held pass, a submit asked on the socket gets a line within
/// 15 seconds that says it waits for the pass in flight, a status asked
/// after it is answered before it is, and the submit is answered with its
/// number once the release ends.
#[test]
fn a_change_waits_with_lines_while_a_read_beside_it_is_answered() {
    support::in_kit(|kit| {
        let held = HeldPass::begin(&kit, "a-change-in-a-held-pass");
        let d = &held.d;
        let w = std::fs::canonicalize(d.session("beside")).unwrap();
        let socket = d.client(d.repo.dir()).paths().socket.clone();
        let stream = UnixStream::connect(&socket).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(15)))
            .unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut writer = stream;
        let mut line = String::new();
        writeln!(writer, "{{\"hello\":\"flume/0.51.1\"}}").unwrap();
        reader.read_line(&mut line).unwrap();
        assert!(line.contains("\"version\""), "{line}");
        let ask = serde_json::json!({
            "ask": "submit", "folder": w, "branch": "main", "no_wait": true, "json": true,
        });
        writeln!(writer, "{ask}").unwrap();
        let mut next = || -> serde_json::Value {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(n) if n > 0 => serde_json::from_str(&line).unwrap(),
                read => panic!("no line within 15 seconds: {read:?}\n{}", host_logs(d)),
            }
        };
        let first = next();
        let said = first["stderr"]
            .as_str()
            .unwrap_or_else(|| panic!("{first}"));
        assert!(
            said.starts_with("waiting: sluice host makes the submit once the pass in flight"),
            "{said}"
        );
        // Answered with the release still under way, which the submit waits
        // out.
        held.read(d.repo.dir(), &["status", "main", "--json"]);
        held.let_go();
        let answer = loop {
            let line = next();
            if line.get("stderr").is_none() {
                break line;
            }
        };
        assert!(held.ended(), "the submit was made during the pass");
        let output = &answer["submitted"]["output"];
        assert_eq!(output["code"], 0, "{answer}");
        let doc: serde_json::Value =
            serde_json::from_str(output["stdout"].as_str().unwrap()).unwrap();
        let id = doc["id"].as_u64().expect("its number");
        assert_ne!(id, held.id, "{doc}");
        held.check.began();
        held.check.go();
        lands(d, d.repo.dir(), id);
    });
}

/// Whether `start`, a git command's arguments, asks a remote.
fn asks_a_remote(start: &str) -> bool {
    [" fetch ", " ls-remote ", " push "]
        .iter()
        .any(|a| format!(" {start} ").contains(a))
}

/// The main path of `sluice daemon`: with a submission queued in a
/// repository that no host process holds and the host's index does not
/// list, `sluice daemon` started there holds the host, its `host/version`
/// naming its pid as a daemon, and notes the repository in the index, so
/// its own first look finds the work and lands it, with no command run
/// after it starts. Its `hello` and `sluice overview --json` say it is a
/// daemon and give its pid, and its log names one start. A submit that does
/// not wait reaches it and it lands the submission. Sent `SIGTERM`, it
/// exits 0 and its socket is gone.
#[test]
fn a_daemon_keeps_running_and_lands_what_it_is_given() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "daemon-life", POLICY);
        let paths = d.client(d.repo.dir()).paths().clone();
        let index = paths.index();
        // Queued under a host process that passes only when asked, which is
        // then killed; the index that its submit wrote is gone with it.
        let first = queued(&d, "a");
        signal(
            answering(&d).expect("the host process the submit started"),
            nix::sys::signal::Signal::SIGKILL,
        );
        ends(&d);
        std::fs::remove_file(paths.dir.join("repositories")).unwrap();
        // The log from here is the daemon's alone.
        std::fs::remove_file(paths.log()).unwrap();
        assert_eq!(index.list().unwrap(), Vec::<PathBuf>::new());
        let repository = std::fs::canonicalize(d.repo.dir().join(".git")).unwrap();
        let main = d.repo.dir().join(".git/refs/heads/main");
        let before = std::fs::read_to_string(&main).unwrap();

        let watched = support::Watched::new(&kit);
        let mut daemon = Resident::start(&d, d.repo.dir(), "daemon");
        watched.until_other(&main, &before);
        assert_eq!(index.list().unwrap(), vec![repository]);
        let version = paths.named().expect("host/version");
        assert!(version.daemon, "{version:?}");
        assert_eq!(version.pid, daemon.pid(), "{}", daemon.said());
        // The branch moves before the store holds the landing's end.
        lands(&d, d.repo.dir(), first);
        let out = d.sluice(&["status", &first.to_string(), "--json"]);
        let status: serde_json::Value =
            serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
        assert_eq!(status["state"], "landed", "{status}");
        let hello = named(&d).expect("it answers");
        assert_eq!(hello.pid, daemon.pid());
        assert!(hello.daemon, "{hello:?}");
        let doc = overview_of(&d);
        assert_eq!(doc["host_process"]["daemon"], true, "{doc}");
        assert_eq!(doc["host_process"]["pid"], daemon.pid(), "{doc}");

        let dir = d.session("b");
        let id = queued_live(&d, &dir);
        lands(&d, d.repo.dir(), id);
        let log = std::fs::read_to_string(paths.log()).unwrap();
        let starts: Vec<&str> = log
            .lines()
            .filter(|l| l.contains(" started") || l.contains("another host process holds"))
            .collect();
        assert_eq!(starts.len(), 1, "one host process started: {starts:#?}");
        assert!(
            starts[0].contains(&format!(
                "sluice daemon of no version (revision {}) started",
                sluice::REVISION
            )),
            "{starts:#?}"
        );
        assert!(alive(daemon.pid()), "{}", daemon.said());
        assert_eq!(answering(&d), Some(daemon.pid()));

        let status = daemon.stop();
        assert!(status.success(), "{status:?}: {}", host_logs(&d));
        assert!(!paths.socket.exists());
    });
}

/// A machine set aside for checks, where no command of sluice's runs
/// (`one-sluice-serves-every-repository-on-a-host@c122dfd48228`): `sluice
/// daemon`, started in no repository, with `[clones] root`, takes up a
/// `host.toml` written while it runs that registers a repository cloned
/// under the root, runs the checks of what that drive's store holds
/// submitted to it, and lands it. The submission was made under a host
/// process that passed only when asked and has ended, while the drive
/// registered the repository, so the checks and the landing are the
/// daemon's. The index does not list the clone, so the daemon finds the work
/// by the registered one alone, and does nothing with it before. It is one
/// process throughout, and its index lists no repository at the end.
#[test]
fn a_daemon_takes_the_checks_of_a_repository_its_drive_registers() {
    support::in_kit(|kit| {
        let origin = OnDisk::new(&kit, "registered-origin", POLICY)
            .repo
            .bare_origin();
        let root = support::folder(&kit, "registered-box-clones");
        let clone = root.join("acme/atlas/atlas.git");
        let atlas = support::Repo::bare_clone_of(&kit, &origin, &clone);
        atlas.git(&["branch", "-q", "--no-track", "main", "origin/main"]);
        let gate = OnDisk::with_repo(&kit, "registered-box", atlas);
        std::fs::create_dir_all(gate.config.join("sluice")).unwrap();
        std::fs::write(
            gate.config.join("sluice/config.toml"),
            format!("[clones]\nroot = {:?}\n", root.display().to_string()),
        )
        .unwrap();

        // Written whole beside its place, then moved there.
        let file = gate.config.join("flume/accounts/acct-1/host.toml");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let written = support::folder(&kit, "registered-box-written").join("host.toml");
        let registers = || {
            weir_attach::write_attachment(
                &written,
                &weir_attach::Attachment {
                    host_id: "hst-21fe31dfa154a261626bf854046fd227".into(),
                    account_id: "acct-1".into(),
                    cloud_origin: weir_attach::Origin::of_address("http://127.0.0.1:9").unwrap(),
                    drives: vec![weir_attach::Drive {
                        id: "d1".into(),
                        name: None,
                        stores: vec![sluice_store::drive::STORE.into()],
                    }],
                    tools: Default::default(),
                },
            )
            .unwrap();
            let mut text = std::fs::read_to_string(&written).unwrap();
            text.push_str("\n[registered_repositories]\nd1 = [\"acme/atlas\"]\n");
            std::fs::write(&written, text).unwrap();
            std::fs::rename(&written, &file).unwrap();
        };
        registers();
        queued(&gate, "a");
        stopped(&gate);
        std::fs::remove_file(&file).unwrap();

        let nowhere = support::folder(&kit, "registered-box-nowhere");
        let paths = gate.client(&nowhere).paths().clone();
        // The daemon's log is its own, and its index starts empty.
        std::fs::remove_file(paths.dir.join("repositories")).unwrap();
        std::fs::remove_file(paths.log()).unwrap();
        let main = clone.join("refs/heads/main");
        let before = std::fs::read_to_string(&main).unwrap();
        let watched = support::Watched::new(&kit);
        let daemon = Resident::start(&gate, &nowhere, "daemon");
        watched.until(&paths.socket, true);
        assert_eq!(answering(&gate), Some(daemon.pid()), "{}", daemon.said());
        assert_eq!(
            std::fs::read_to_string(&main).unwrap(),
            before,
            "landed before a drive registered it"
        );

        registers();
        watched.until_other(&main, &before);
        let landed = gate.repo.git(&["ls-tree", "--name-only", "main"]);
        assert!(landed.lines().any(|f| f == "a.txt"), "{landed}");
        assert!(alive(daemon.pid()), "{}", daemon.said());
        assert_eq!(answering(&gate), Some(daemon.pid()));
        let log = std::fs::read_to_string(paths.log()).unwrap();
        assert_eq!(log.matches(" started, pid ").count(), 1, "{log}");
        assert_eq!(paths.index().list().unwrap(), Vec::<PathBuf>::new());
    });
}

/// A `sluice` left running, what it prints on both its outputs read from
/// one pipe as it comes: a file that it keeps open tells the system's file
/// events nothing on macOS.
struct Left {
    child: weir_resident::children::Child,
    output: BufReader<std::io::PipeReader>,
    said: String,
}

impl Left {
    /// `sluice` with `args`, started in `dir`.
    fn start(d: &OnDisk, dir: &Path, args: &[&str]) -> Left {
        let (output, given) = std::io::pipe().unwrap();
        let mut c = d.command(dir);
        c.args(args)
            .stdout(given.try_clone().unwrap())
            .stderr(given);
        Left {
            child: support::started(d.kit(), "sluice", c),
            output: BufReader::new(output),
            said: String::new(),
        }
    }

    /// Wait until a line it prints from here holds `words`.
    fn says(&mut self, words: &str) {
        loop {
            let mut line = String::new();
            let read = self.output.read_line(&mut line).unwrap();
            self.said.push_str(&line);
            assert!(read > 0, "it never said {words:?}: {}", self.said);
            if line.contains(words) {
                return;
            }
        }
    }

    /// Its exit code and all that it printed, once it ended.
    fn ends(&mut self) -> (Option<i32>, String) {
        self.output.read_to_string(&mut self.said).unwrap();
        let status = support::ended(&mut self.child);
        (status.code(), self.said.clone())
    }
}

/// The case of 2026-12-20, against the real `sluice daemon` under a service
/// manager (`a-drained-host-starts-no-run-and-cuts-none@f8d464d8bf22`): a
/// submission's check runs, and `sluice drain` names it and waits. A second
/// submission and a `sluice exec` made meanwhile start nothing. The check
/// goes to its pass; the drain says that none is left; and the service is
/// stopped and started. The check ran once and its submission landed; on
/// the next host process the second lands, and the `sluice exec`, which
/// waited all through, exits 0.
#[test]
fn a_drain_before_the_services_restart_cuts_no_check() {
    support::in_kit(|kit| {
        let held = Held::new(&kit, "drained-restart-marks");
        let d = OnDisk::new(&kit, "drained-restart", &held.policy());
        let settings = d.config.join("sluice");
        std::fs::create_dir_all(&settings).unwrap();
        std::fs::write(
            settings.join("config.toml"),
            "[runs]\nmax = 4\ncores = 4\n\n[daemon]\nmanaged = true\n",
        )
        .unwrap();
        let paths = d.client(d.repo.dir()).paths().clone();
        let mut daemon = Resident::start(&d, d.repo.dir(), "daemon");
        support::until_path(&kit, &paths.socket, true);

        let first = queued_live(&d, &d.session("a"));
        held.began();
        let mut drain = Left::start(&d, d.repo.dir(), &["drain"]);
        drain.says("sluice/try/main/");
        let said = &drain.said;
        assert!(said.contains("waiting for 1 check:"), "{said}");
        assert!(said.contains("a combination's checks"), "{said}");

        let second = queued_live(&d, &d.session("b"));
        let c = d.session("c");
        let mark = held.path("exec-ran");
        let touch = format!("echo ran > {}", mark.display());
        let mut exec = Left::start(&d, &c, &["exec", "main", "--", "sh", "-c", &touch]);
        exec.says("waiting: the host is drained");
        assert!(overview_of(&d)["room"]["drained"].is_string());

        held.go();
        lands(&d, d.repo.dir(), first);
        let (code, said) = drain.ends();
        assert_eq!(code, Some(0), "{said}{}", host_logs(&d));
        assert!(said.contains("no check is left on this host"), "{said}");
        assert_eq!(held.runs(), 1, "the drained host started no check");
        assert!(!mark.exists(), "the drained host started the exec");

        let status = daemon.stop();
        assert!(status.success(), "{status:?}: {}", host_logs(&d));
        exec.says("this check waits for the next one");
        let _next = d.daemon(d.repo.dir());
        held.began();
        assert!(overview_of(&d)["room"].get("drained").is_none());
        held.go();
        lands(&d, d.repo.dir(), second);
        let (code, said) = exec.ends();
        assert_eq!(code, Some(0), "{said}{}", host_logs(&d));
        assert!(mark.exists(), "{said}");
        assert_eq!(held.runs(), 2, "each check ran once");
    });
}

/// A hand-over keeps a drained host drained
/// (`a-newer-command-replaces-an-older-host-process@5e573174d214`): another
/// sluice hands over while a check runs on a drained host and `sluice
/// drain` waits. The pid stays and the check runs on; the drain goes on
/// with the new image, and says that none is left once the check passed;
/// and a `sluice exec` asked after the hand-over waits until `sluice
/// undrain`.
#[test]
fn a_hand_over_keeps_a_drained_host_drained() {
    support::in_kit(|kit| {
        let held = Held::new(&kit, "drained-over-marks");
        let d = OnDisk::new(&kit, "drained-over", &held.policy());
        let copy = copied(&support::folder(&kit, "drained-over-bin"));
        let id = queued_live(&d, &d.session("a"));
        held.began();
        let check = held.check().expect("the check runs");
        let mut drain = Left::start(&d, d.repo.dir(), &["drain"]);
        drain.says("sluice/try/main/");

        let first = named(&d).expect("the host process answers");
        let out = hand_over_from(&d, &copy);
        assert!(out.status.success(), "{}", text(&out));
        let now = named(&d).expect("it answers");
        assert_eq!(now.pid, first.pid);
        assert_ne!(now.since, first.since, "it started afresh");
        assert!(alive(check), "the check runs on");

        let mark = held.path("exec-ran");
        let touch = format!("echo ran > {}", mark.display());
        let mut exec = Left::start(
            &d,
            &d.session("b"),
            &["exec", "main", "--", "sh", "-c", &touch],
        );
        exec.says("waiting: the host is drained");

        held.go();
        lands(&d, d.repo.dir(), id);
        let (code, said) = drain.ends();
        assert_eq!(code, Some(0), "{said}{}", host_logs(&d));
        assert!(said.contains("no check is left on this host"), "{said}");
        assert_eq!(held.runs(), 1, "the check ran once");
        assert!(!mark.exists(), "the drained host started the exec");

        let out = d.sluice(&["undrain"]);
        assert!(out.status.success(), "{}", text(&out));
        assert!(text(&out).contains("takes checks again"), "{}", text(&out));
        let (code, said) = exec.ends();
        assert_eq!(code, Some(0), "{said}{}", host_logs(&d));
        assert!(mark.exists(), "{said}");
    });
}

/// What a round of a combination's runs git for: its checkout, its
/// landing's commit and the branch's move.
fn a_rounds(args: &str) -> bool {
    ["worktree add", "commit-tree", "update-ref", "merge-tree"]
        .iter()
        .any(|r| args.contains(r))
}

/// The main path of `sluice step`: it asks the host process for one round
/// of the branch, which runs there, and prints its document; the step runs
/// none of the round's git.
#[test]
fn a_step_is_the_host_processs_round() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "host-step", POLICY);
        let id = queued(&d, "a");
        let host = answering(&d).expect("the host process the submit started");
        let mut c = d.command(d.repo.dir());
        c.env("SLUICE_ROUND_SLEEP", "record")
            .args(["step", "main", "--json"]);
        let (step, out) = support::run(&kit, "sluice", c);
        assert!(out.status.success(), "{}", text(&out));
        let lines: Vec<&str> = std::str::from_utf8(&out.stdout).unwrap().lines().collect();
        assert_eq!(lines.len(), 1, "one document: {lines:?}");
        let doc: serde_json::Value = serde_json::from_str(lines[0]).unwrap();
        assert_eq!(doc["outcome"], "stepped", "{doc}");
        assert_eq!(doc["branch"], "main", "{doc}");
        let out = d.sluice(&["status", &id.to_string(), "--json"]);
        let status: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(status["state"], "testing", "{}", text(&out));
        let starts = d.git.parented();
        assert!(
            starts
                .iter()
                .any(|(p, a)| *p == host && a.contains("worktree add")),
            "the round ran in the host process: {starts:?}"
        );
        assert!(
            !starts.iter().any(|(p, a)| *p == step && a_rounds(a)),
            "the step ran none of it: {starts:?}"
        );
    });
}

/// The main path of `sluice run`, which prints the passes of its
/// subscription: with `main` holding one submission queued and a live
/// `sluice host`, `sluice run --rounds 1` with no git on its path ends
/// after the pass its subscription reported, and exits 0: it binds nothing
/// and reads no record.
#[test]
fn sluice_run_prints_the_passes_of_its_subscription() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "host-run", POLICY);
        let dir = d.session("a");
        let mut sub = subscribed(&d, FollowKind::Wait);
        document(&mut sub);
        queued_live(&d, &dir);
        let empty = support::folder(&kit, "host-run-path");
        let mut c = d.command(d.repo.dir());
        c.env("PATH", &empty).args(["run", "--rounds", "1"]);
        let out = d.output(c);
        assert!(out.status.success(), "{}", text(&out));
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!err.contains("could not be reached"), "{err}");
    });
}

/// The main path of `sluice wait`: the wait follows the host process, which
/// runs the rounds, and says the landing; the wait runs none of them.
#[test]
fn a_wait_follows_the_host_process_and_runs_no_round() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "host-wait", POLICY);
        let id = queued(&d, "a");
        let host = answering(&d).expect("the host process the submit started");
        let mut c = d.command(d.repo.dir());
        c.env("SLUICE_ROUND_SLEEP", "record")
            .args(["wait", &id.to_string()]);
        let (wait, out) = support::run(&kit, "sluice", c);
        assert!(out.status.success(), "{}", text(&out));
        assert!(text(&out).contains("passed · landed as "), "{}", text(&out));
        let starts = d.git.parented();
        let own: Vec<&String> = starts
            .iter()
            .filter(|(p, args)| *p == wait && a_rounds(args))
            .map(|(_, a)| a)
            .collect();
        assert!(own.is_empty(), "the wait ran a round: {own:?}");
        assert!(
            starts.iter().any(|(p, args)| *p == host && a_rounds(args)),
            "the host process ran them: {starts:?}"
        );
    });
}

/// The FIFO at `path` opened for writing, once a process holds it open for
/// reading. A process's open tells of no file event, so the test tries its
/// own open, which the system refuses while no process reads the FIFO.
fn read_by_another(path: &Path) -> std::fs::File {
    use std::os::unix::fs::OpenOptionsExt;
    loop {
        match std::fs::OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(path)
        {
            Ok(writer) => return writer,
            Err(e) if e.raw_os_error() == Some(libc::ENXIO) => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => panic!("opening {}: {e}", path.display()),
        }
    }
}

/// The host process answers each client while its upkeep waits
/// (`a-residents-core-stays-synchronous-behind-a-tokio-edge@914dd32ed8dd`):
/// with a daemon's index made a FIFO that no process writes, the scan that
/// the index's change starts waits in its read, as a start afresh of a
/// stream of file events waits on the system. Meanwhile the daemon answers
/// a hello within a command's own wait, and a read of its repository. Once
/// the index is written, the scan ends, and the daemon answers on.
#[test]
fn the_host_process_answers_while_its_upkeep_waits() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "host-upkeep-waits", POLICY);
        let paths = d.client(d.repo.dir()).paths().clone();
        let said = support::Watched::new(&kit);
        let _daemon = Resident::start(&d, d.repo.dir(), "daemon");
        said.until_holds(&paths.version(), "\"daemon\":true");
        let client = d.client(d.repo.dir());
        client.reach().expect("the daemon answers");
        // The index as the daemon noted it, and a FIFO moved over it: the
        // folder's event has the daemon scan its index, and the scan's read
        // waits for a writer.
        let index = paths.dir.join("repositories");
        let listed = std::fs::read(&index).expect("the daemon's index");
        let fifo = paths.dir.join("index.fifo");
        nix::unistd::mkfifo(&fifo, nix::sys::stat::Mode::from_bits_truncate(0o600)).unwrap();
        std::fs::rename(&fifo, &index).unwrap();
        let mut writer = read_by_another(&index);
        // The index's words in a file in the FIFO's place: each later read
        // reads them, and a scan that held the daemon ends as a failed test
        // unwinds, so its stop command reaches it.
        let file = paths.dir.join("index.json");
        std::fs::write(&file, &listed).unwrap();
        std::fs::rename(&file, &index).unwrap();
        // The scan waits on the writer the test holds.
        assert!(
            client.answering().unwrap().is_some(),
            "the daemon answered no hello within {} seconds while its scan waited",
            sluice::host_process::client::START_WAIT.as_secs()
        );
        let doc = overview_of(&d);
        assert_eq!(
            doc["host_process"]["daemon"], true,
            "a read is answered while the scan waits: {doc}"
        );
        writer.write_all(&listed).expect("the scan reads the index");
        drop(writer);
        assert!(
            client.answering().unwrap().is_some(),
            "the daemon answers on"
        );
    });
}

/// A connection to an idle host process: an idle daemon answers each
/// `hello` as the connection comes, not at a poll's next turn: half of
/// thirty-one hellos, each after a pause that leaves it idle, are answered
/// within 4 ms, where a poll of 10 ms would answer half of them after 5 ms.
/// A bound on speed, which a host running other work cannot hold: the
/// `speed` task runs it on a quiet host, and no gate does.
#[test]
fn a_connection_is_answered_with_no_poll_at_speed() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "host-no-poll", POLICY);
        let paths = d.client(d.repo.dir()).paths().clone();
        // The daemon names itself in the host's `version`, a file it
        // writes by a rename, which the folder's events tell, while it
        // holds the start lock; a command's reach waits on that lock, which
        // it lets go once its socket answers.
        let said = support::Watched::new(&kit);
        let _daemon = Resident::start(&d, d.repo.dir(), "daemon");
        said.until_holds(&paths.version(), "\"daemon\":true");
        let client = d.client(d.repo.dir());
        client.reach().expect("the daemon answers");
        let mut times: Vec<Duration> = (0..31)
            .map(|_| {
                std::thread::sleep(Duration::from_millis(37));
                let began = Instant::now();
                client.answering().unwrap().expect("it answers");
                began.elapsed()
            })
            .collect();
        times.sort();
        assert!(times[15] < Duration::from_millis(4), "{times:?}");
    });
}

/// Another process moves a branch, and its bound on speed: with a watch
/// following a host process and nothing in play, a move of `main` that
/// another process makes, with no command and no hook telling this host
/// process, reaches the watch within two seconds of the file events'
/// debounce. Where no document comes within two minutes, the test fails and
/// names this computer's reports as the cause: the host process reads a
/// repository that its watch sees at that repository's events alone. A host
/// running other work cannot hold the bound: the `speed` task runs it on a
/// quiet host, and no gate does.
#[test]
fn a_moved_ref_reaches_a_watch_by_its_file_event_at_speed() {
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "host-ref-speed", POLICY);
        d.land("a");
        // The commit that `main` moves to, made before the watch is quiet.
        d.session("b");
        let to = d.repo.rev("unit/b");
        ends(&d);
        // A watch is a read, which starts no host process
        // (`a-read-of-sluice-changes-nothing`).
        let _daemon = d.daemon(d.repo.dir());
        let mut watch = subscribed(&d, FollowKind::Watch);
        document(&mut watch);
        // Idle: the watch goes quiet, no new document in three seconds.
        while let Some(more) = watch.line(Some(Duration::from_secs(3))).unwrap() {
            assert!(
                !matches!(more, SubscriptionLine::Error(_)),
                "an idle repository: {more:?}"
            );
        }
        // git runs no hook, which would ask the host process.
        let unhooked = ["-c", "core.hooksPath=/dev/null"];
        d.repo.git(
            &[
                &unhooked[..],
                &["update-ref", "refs/heads/main", to.as_str()],
            ]
            .concat(),
        );
        let written = Instant::now();
        let lost_after = Duration::from_secs(120);
        let told = loop {
            let left = lost_after.saturating_sub(written.elapsed());
            assert!(
                !left.is_zero(),
                "this computer lost its reports of changed files, so this is no fault of the \
                 change: no document of a moved ref came within {lost_after:?}: {}",
                host_logs(&d)
            );
            match watch.line(Some(left)) {
                Ok(Some(SubscriptionLine::Document(d))) => break d.overview,
                Ok(_) => {}
                Err(e) => panic!("the subscription ended: {e:#}"),
            }
        };
        let took = written.elapsed();
        assert_eq!(told["branches"][0]["revision"], to.as_str(), "{told}");
        assert!(
            took < sluice::host_process::watch::DEBOUNCE + Duration::from_secs(2),
            "{took:?}"
        );
    });
}

/// A submitter's claim through the real `sluice host`
/// (`a-worktree-names-its-one-submitter@e3f949d727a0`), one test for what
/// only the binary shows
/// (`logic-is-tested-as-units-and-few-tests-run-the-binary@0846785784c9`):
/// the real store takes each claim event, the real host reads the claim
/// back on each check, across a restart, and the real kernel's reports pass
/// the submitter and refuse a command. The test serves a socket `S` and
/// claims the worktree `W` on `change/x` for it, and the claim is taken;
/// nothing under `W` and no setting of its git names `S`. A submit in `W`
/// exits `7`, naming `W`, `change/x` and `S`; a `--check` there is answered
/// with no conflict; and `sluice protect --list --json` there names the
/// submitter. Once the host stops and a command starts it again, a submit
/// in `W` exits `7` again, and so does one that names its commit. The test's
/// own submit of `W`, as the process serving `S`, names the commit and is
/// queued at it, and `main` holds the session's submission and
/// that one alone. Its release is taken, and once the host stops, sluice's
/// store of the host, `sluice_host`, holds one `v5.WorktreeClaimed` and one
/// `v5.WorktreeReleased` naming `released`, with nothing else but the
/// submitters it keeps, and `sluice_local`, which holds
/// the session's submission, holds no event of a claim
/// (`a-claim-is-an-event-of-sluices-store-of-the-host@f0ccd8ebd752`).
#[test]
fn a_claimed_worktree_takes_only_its_submitters_submission() {
    use sluice::host_process::protocol::{Answer, Request, SubmitAsk};
    support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "claims", POLICY);
        let w = kit.state().join("change--x");
        let at = w.to_str().unwrap();
        d.repo
            .git(&["worktree", "add", "-q", "-b", "change/x", at, "main"]);
        std::fs::write(w.join("x.txt"), "x").unwrap();
        d.repo.git(&["-C", at, "add", "-A"]);
        d.repo.git(&["-C", at, "commit", "-q", "-m", "x"]);
        let w = std::fs::canonicalize(&w).unwrap();
        let session = queued_live(&d, &d.session("a"));

        let sockets = kit.state().join("sockets");
        std::fs::create_dir_all(&sockets).unwrap();
        let s = std::fs::canonicalize(&sockets).unwrap().join("s.sock");
        let _served = std::os::unix::net::UnixListener::bind(&s).unwrap();
        let connected = || {
            d.client(d.repo.dir())
                .answering()
                .unwrap()
                .expect("the host process")
        };
        let answer = connected()
            .ask(&Request::Claim {
                worktree: w.clone(),
                branch: "change/x".into(),
                socket: s.clone(),
            })
            .unwrap();
        assert_eq!(answer, Answer::Ok, "the claim is taken");

        let named = s.to_string_lossy().into_owned();
        let mut folders = vec![w.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let text = String::from_utf8_lossy(&std::fs::read(&path).unwrap()).into_owned();
                    assert!(!text.contains(&named), "{} names {named}", path.display());
                }
            }
        }
        let config = d.repo.git(&["-C", at, "config", "--list"]);
        assert!(!config.contains(&named), "{config}");

        let refused = |out: std::process::Output| {
            let said = text(&out);
            assert_eq!(out.status.code(), Some(7), "{said}");
            for words in [
                w.to_str().unwrap(),
                "change/x",
                &named,
                "nothing was submitted",
            ] {
                assert!(said.contains(words), "names {words}: {said}");
            }
        };
        refused(sluice_in(&d, &w, &["submit", "main", "--no-wait"]));

        let out = sluice_in(&d, &w, &["submit", "main", "--check", "--json"]);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out));
        let forecast: serde_json::Value =
            serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
        assert!(forecast["conflict"].is_null(), "{forecast}");

        let out = sluice_in(&d, &w, &["protect", "--list", "--json"]);
        assert!(out.status.success(), "{}", text(&out));
        let protected: serde_json::Value =
            serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
        assert_eq!(
            protected["submitter"],
            serde_json::json!({"socket": named, "branch": "change/x"}),
            "{protected}"
        );

        stopped(&d);
        refused(sluice_in(&d, &w, &["submit", "main", "--no-wait"]));
        let head = d.repo.git(&["-C", at, "rev-parse", "HEAD"]);
        let head = head.trim().to_string();
        let at_head = ["submit", "main", "--no-wait", "--match-head-commit", &head];
        refused(sluice_in(&d, &w, &at_head));

        let own = connected()
            .submitted(
                &Request::submitting(
                    w.clone(),
                    Default::default(),
                    SubmitAsk {
                        branch: "main".into(),
                        match_head_commit: vec![head.clone()],
                        no_wait: true,
                        json: true,
                        ..SubmitAsk::default()
                    },
                ),
                &mut std::io::sink(),
            )
            .unwrap();
        assert_eq!(own.output.code, 0, "{:?}", own.output);
        let doc: serde_json::Value =
            serde_json::from_str(&own.output.stdout).unwrap_or_else(|_| panic!("{:?}", own.output));
        let submitters = doc["id"].as_u64().expect("the submitter's is queued");
        assert_eq!(doc["head_revision"], head.as_str(), "{doc}");

        let out = sluice_in(&d, d.repo.dir(), &["status", "main", "--all", "--json"]);
        assert!(out.status.success(), "{}", text(&out));
        let status: serde_json::Value =
            serde_json::from_slice(&out.stdout).unwrap_or_else(|_| panic!("{}", text(&out)));
        let ids: BTreeSet<u64> = status["submissions"]
            .as_array()
            .expect("submissions")
            .iter()
            .filter_map(|sub| sub["id"].as_u64())
            .collect();
        assert_eq!(ids, BTreeSet::from([session, submitters]), "{status}");

        let answer = connected()
            .ask(&Request::ReleaseClaim {
                worktree: w.clone(),
                socket: s.clone(),
            })
            .unwrap();
        assert_eq!(answer, Answer::Ok, "the release is taken");

        stopped(&d);
        let (claims, others): (Vec<_>, Vec<_>) = host_store_events(&d)
            .into_iter()
            .partition(|(name, _)| name.starts_with("v5."));
        assert!(
            others.iter().all(|(name, _)| name.starts_with("v1.")),
            "{others:?}"
        );
        let names: Vec<&str> = claims.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            ["v5.WorktreeClaimed", "v5.WorktreeReleased"],
            "{claims:?}"
        );
        let (claimed, released) = (&claims[0].1, &claims[1].1);
        assert_eq!(claimed["worktree"], w.to_str().unwrap(), "{claimed}");
        assert_eq!(claimed["socket"], named.as_str(), "{claimed}");
        assert_eq!(claimed["branch"], "change/x", "{claimed}");
        assert_eq!(released["worktree"], w.to_str().unwrap(), "{released}");
        assert_eq!(released["socket"], named.as_str(), "{released}");
        assert_eq!(released["why"], "released", "{released}");
        let local = drive_store_events(&d, "local");
        assert!(
            numbered(&local).iter().any(|(id, _)| *id == session),
            "sluice_local holds the session's submission: {local:?}"
        );
        assert!(
            !local.iter().any(|(name, _)| name.starts_with("v5.")),
            "sluice_local holds no event of a claim: {local:?}"
        );
    });
}

/// A transient user unit of the user's systemd manager that runs `sluice
/// daemon` as the NixOS module's unit does, stopped when dropped.
#[cfg(target_os = "linux")]
struct Unit {
    name: String,
    programs: sluice::programs::Programs,
}

#[cfg(target_os = "linux")]
impl Unit {
    /// `sluice daemon` in `d`'s repository with the environment a command
    /// of `d`'s gives the host process it starts, run by the user's
    /// manager in a unit of the module's settings: its memory kills stop
    /// nothing, and its cgroup, with the memory controller, is delegated
    /// to it, the daemon in its `host` subgroup (`nix/modules/nixos.nix`).
    fn start(d: &OnDisk, name: &str) -> Unit {
        let env =
            sluice::host_process::environment::kept(support::env_of(&d.command(d.repo.dir())));
        let mut c = Command::new("systemd-run");
        c.args(["--user", "--collect", "--quiet"])
            .arg(format!("--unit={name}"))
            .arg(format!("--working-directory={}", d.repo.dir().display()));
        for property in [
            "KillMode=control-group",
            "OOMPolicy=continue",
            "Delegate=memory",
            "DelegateSubgroup=host",
        ] {
            c.args(["-p", property]);
        }
        for (k, v) in &env {
            let mut set = std::ffi::OsString::from("--setenv=");
            set.push(k);
            set.push("=");
            set.push(v);
            c.arg(set);
        }
        c.args([env!("CARGO_BIN_EXE_sluice"), "daemon"]);
        let programs = d.repo.programs().clone();
        let out = programs.output("systemd-run", c).expect("systemd-run runs");
        assert!(
            out.status.success(),
            "this test needs the user's systemd manager, with cgroup v2 and the memory \
             controller delegated to it: {}",
            text(&out)
        );
        let unit = Unit {
            name: format!("{name}.service"),
            programs,
        };
        let client = d.client(d.repo.dir());
        support::Watched::new(d.kit()).until_holds(&client.paths().version(), "\"daemon\":true");
        unit
    }

    /// Whether the user's manager says the unit is active.
    fn active(&self) -> bool {
        let mut c = Command::new("systemctl");
        c.args(["--user", "is-active", "--quiet", &self.name]);
        self.programs
            .output("systemctl", c)
            .is_ok_and(|o| o.status.success())
    }
}

#[cfg(target_os = "linux")]
impl Drop for Unit {
    fn drop(&mut self) {
        let mut c = Command::new("systemctl");
        c.args(["--user", "stop", &self.name]);
        let _ = self.programs.output("systemctl", c);
    }
}

/// host-requirements' "A memory kill ends that run alone", on Linux with
/// the user's systemd manager running `sluice daemon` in a unit of the
/// NixOS module's settings: the daemon is in its unit's `host` subgroup;
/// of two runs at once under `main`'s stated memory of 64M, the one that
/// allocates past it ends with its check unjudged, naming the kill at that
/// limit, and the one that sleeps passes; the daemon still answers, with
/// the same pid, and the unit is still active
/// (`a-run-is-recorded-with-what-its-executor-enforced@7fb45d1de721`). The
/// check-tools tier runs it on a Linux host alone, which macOS has no
/// cgroups for.
#[cfg(target_os = "linux")]
#[test]
fn a_memory_kill_in_a_runs_cgroup_ends_that_run_alone() {
    support::in_kit(|kit| {
        let d = OnDisk::new(
            &kit,
            "memory-kill",
            "[tests]\nrunner = \"command\"\ncommand = \"true\"\n\n\
             [executor]\nmemory = \"64M\"\n\n[branches.main]\ntimeout = \"2m\"\n",
        );
        let name = format!("sluice-memory-kill-{}", std::process::id());
        let unit = Unit::start(&d, &name);
        let pid = answering(&d).expect("the daemon answers");
        let cgroup = std::fs::read_to_string(format!("/proc/{pid}/cgroup")).unwrap();
        assert!(
            cgroup
                .trim_end()
                .ends_with(&format!("/{name}.service/host")),
            "the daemon is not in its unit's host subgroup: {cgroup}"
        );

        let exec = |session: &str, command: &str| {
            let dir = d.session(session);
            let mut c = d.command(&dir);
            c.args(["exec", "main", "--json", "--", "sh", "-c", command]);
            let programs = d.repo.programs().clone();
            std::thread::spawn(move || programs.output("sluice", c).unwrap())
        };
        // The shell holds what the command substitution reads, 512M of it,
        // in its memory.
        let allocates = exec(
            "allocates",
            "v=$(head -c 536870912 /dev/zero | tr '\\0' x); echo ${#v}",
        );
        let sleeps = exec("sleeps", "sleep 5");
        let (allocated, slept) = (allocates.join().unwrap(), sleeps.join().unwrap());

        assert!(!allocated.status.success(), "{}", text(&allocated));
        let doc: serde_json::Value = serde_json::from_slice(&allocated.stdout)
            .unwrap_or_else(|_| panic!("{}", text(&allocated)));
        assert_eq!(
            doc["not_run"][0]["reason"],
            "the kernel's memory killer ended the run at its [executor] memory of 67108864 bytes",
            "{doc}"
        );
        assert_eq!(doc["timed_out"], false, "{doc}");
        assert!(slept.status.success(), "{}", text(&slept));
        // Each run's record names the memory its executor held it to.
        let runs = d.repo.dir().join(".git/sluice/.runs");
        let mut held = Vec::new();
        for place in std::fs::read_dir(&runs).unwrap() {
            for run in std::fs::read_dir(place.unwrap().path()).unwrap() {
                let request = run.unwrap().path().join("request.json");
                if let Ok(bytes) = std::fs::read(&request) {
                    let r: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                    held.push(r["meta"]["executor"]["memory"].clone());
                }
            }
        }
        assert_eq!(
            held,
            [serde_json::json!(67108864), serde_json::json!(67108864)],
            "{}",
            runs.display()
        );

        assert_eq!(answering(&d), Some(pid), "the daemon still answers");
        assert!(unit.active(), "the unit stopped");
        stopped(&d);
    });
}

/// satisfies: `sluice-runs-named-checks-at-a-landed-revision-when-asked`:
/// `sluice check` at the branch's revision starts sluice host, which reads
/// the ask, writes it and runs the check there; the command that waits is
/// answered with its pass, a second ask from the record, and one that the
/// branch cannot hold is refused.
#[test]
fn sluice_check_runs_a_check_at_a_landed_revision() {
    crate::support::in_kit(|kit| {
        let d = OnDisk::new(&kit, "resident-check", POLICY);
        let tip = d.repo.git(&["rev-parse", "HEAD"]);
        let dir = d.repo.dir().to_path_buf();
        let doc = |out: &std::process::Output| -> serde_json::Value {
            serde_json::from_slice(&out.stdout)
                .unwrap_or_else(|_| panic!("{}\n{}", text(out), host_logs(&d)))
        };
        let asked = ["check", &tip[..10], "--check", "true", "--json"];
        let out = sluice_in(&d, &dir, &[&asked[..], &["--wait"]].concat());
        let first = doc(&out);
        assert!(out.status.success(), "{}\n{}", text(&out), host_logs(&d));
        assert_eq!(first["branch"], "main", "{first}");
        assert_eq!(first["revision"], tip.as_str(), "{first}");
        assert_eq!(first["checks"][0]["state"], "passed", "{first}");
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(said.contains("true is passed"), "{said}");

        let out = sluice_in(&d, &dir, &asked);
        assert!(out.status.success(), "{}", text(&out));
        assert_eq!(doc(&out), first, "answered from the record");

        let head = d.session("w").join(".");
        let out = sluice_in(&d, &head, &["check", "unit/w", "--check", "true"]);
        assert_eq!(out.status.code(), Some(2), "{}", text(&out));
        assert!(text(&out).starts_with("refused: "), "{}", text(&out));
    });
}

/// A gate that requires a tag, with real moon, in a queue that tests its
/// submissions together. `alpha:test`, one of the two tasks under the tag,
/// fails with one submission: that one does not land, its submitter is told
/// the check and the file with what it printed, and the good work beside it lands. The
/// same work, mended, passes and lands.
#[test]
fn a_failing_check_under_a_tag_does_not_land() {
    support::in_kit(|kit| {
        let repo = support::moon_workspace(&kit, "resident-tag");
        repo.write(
            ".config/sluice.toml",
            "[tests]\nrunner = \"moon\"\n\n[branches.main]\n\
             require = [\"#check-fast\"]\nbatch = true\ntimeout = \"2m\"\n",
        );
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "policy"]);
        let d = OnDisk::with_repo(&kit, "resident-tag", repo);
        let main = |path: &str| d.repo.git(&["show", &format!("main:{path}")]);
        let before = d.repo.git(&["rev-parse", "main"]);
        // What the check printed, in the file that its submitter is told.
        let printed = |said: &str| {
            let log = said
                .lines()
                .find_map(|l| l.trim().strip_prefix("log of alpha:test: "));
            std::fs::read_to_string(log.unwrap_or_else(|| panic!("no log: {said}"))).unwrap()
        };

        // Alone, it fails and the branch does not move.
        let bad = d.session_with("bad", &[("alpha/value.txt", "broken\n")]);
        let out = sluice_in(&d, &bad, &["submit", "main"]);
        let said = text(&out);
        assert!(!out.status.success(), "{said}\n{}", host_logs(&d));
        assert!(
            said.contains("failed: alpha:test"),
            "{said}\n{}",
            host_logs(&d)
        );
        assert!(printed(&said).contains("alpha: broken"), "{said}");
        assert_eq!(d.repo.git(&["rev-parse", "main"]), before, "{said}");

        // Beside work that passes, it is sent back alone.
        let worse = d.session_with("worse", &[("alpha/value.txt", "worse\n")]);
        let good = d.session_with("good", &[("beta/notes.md", "more\n")]);
        let worse_id = queued_live(&d, &worse);
        let good_id = queued_live(&d, &good);
        lands(&d, &good, good_id);
        let out = sluice_in(&d, &worse, &["wait", &worse_id.to_string()]);
        let said = text(&out);
        assert!(!out.status.success(), "{said}\n{}", host_logs(&d));
        assert!(said.contains("failed: alpha:test"), "{said}");
        assert!(printed(&said).contains("alpha: worse"), "{said}");
        assert_eq!(main("alpha/value.txt"), "ok");
        assert_eq!(main("beta/notes.md"), "more");

        // Mended, it passes under the tag and lands.
        std::fs::write(bad.join("alpha/value.txt"), "ok\n").unwrap();
        d.repo
            .git(&["-C", bad.to_str().unwrap(), "commit", "-qam", "mended"]);
        let id = queued_live(&d, &bad);
        lands(&d, &bad, id);
        assert_eq!(main("bad.txt"), "bad");
    });
}

/// Two submissions are under test together, on a branch that a verdict covers.
/// The first adds the tag `#check-tools` to the gate, with a task that reads
/// more than it says it does. The second makes that task fail, which only a
/// run of every check finds: it does not land.
#[test]
fn a_tag_that_a_landing_adds_is_run_whole_for_the_work_behind_it() {
    support::in_kit(|kit| {
        let repo = support::moon_workspace(&kit, "resident-added-tag");
        let policy = |require: &str| {
            format!(
                "[tests]\nrunner = \"moon\"\n\n[branches.main]\n\
                 require = [{require}]\nparallel = 2\ntimeout = \"2m\"\n"
            )
        };
        repo.write(".config/sluice.toml", &policy("\"#check-fast\""));
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "policy"]);
        let d = OnDisk::with_repo(&kit, "resident-added-tag", repo);
        let first = d.session_with("first", &[("alpha/notes.md", "first\n")]);
        let id = queued_live(&d, &first);
        lands(&d, &first, id);

        // Its check of alpha lasts until both are under test.
        let slow = "sleep 8\ngrep -qx ok value.txt\n";
        let adds = d.session_with(
            "adds",
            &[
                (
                    ".config/sluice.toml",
                    &policy("\"#check-fast\", \"#check-tools\""),
                ),
                ("alpha/test.sh", slow),
                ("gamma/test.sh", "! grep -q broken ../beta/notes.md\n"),
                (
                    "gamma/moon.yml",
                    "tasks:\n  test:\n    command: 'sh test.sh'\n    \
                     inputs: ['test.sh', 'value.txt']\n    tags: [check-tools]\n",
                ),
            ],
        );
        // Its own check of beta lasts until the first has landed.
        let behind = d.session_with(
            "behind",
            &[("beta/notes.md", "broken\n"), ("beta/test.sh", slow)],
        );
        let adds_id = queued_live(&d, &adds);
        let behind_id = queued_live(&d, &behind);
        lands(&d, &adds, adds_id);
        let out = sluice_in(&d, &behind, &["wait", &behind_id.to_string()]);
        let said = text(&out);
        assert!(!out.status.success(), "{said}\n{}", host_logs(&d));
        assert!(said.contains("failed: gamma:test"), "{said}");
        let notes = d.repo.git(&["show", "main:beta/notes.md"]);
        assert_eq!(notes, "notes");
    });
}
