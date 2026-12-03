//! The kit of sluice's tests, and the repositories, the fakes' host and
//! the fake servers that they run on.
//!
//! Each test that makes a folder, opens a store, reads the time or runs a
//! program runs in the resident's kit, with [`setup`]: its folders are
//! under the kit's state folder, each program that it runs goes through
//! the kit's children, and each `sluice host` that it starts, by itself or
//! through a command, has its stop command given to the kit, which runs
//! it at its end (the change `sluice-runs-on-the-residents-skeleton`,
//! design "Each test takes the kit"; spec test-children).

#![allow(dead_code)]

pub mod aws;
pub mod http;
pub mod roomed;

use sluice::Locked as _;
use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Arc;

use sluice::programs::Programs;
use weir_resident::children::{Call, Child};
use weir_resident::kit::Kit;

/// The environment of a `sluice` a test starts in the kit: this
/// process's, with its state folder, its settings folder, its temporary
/// folder and its user's short folder under the kit's state folder, so it
/// reaches no host but its own and leaves nothing behind the kit.
pub fn host_env(kit: &Kit) -> Vec<(OsString, OsString)> {
    let at = |name: &str| {
        let folder = kit.state().join(name);
        std::fs::create_dir_all(&folder).expect("a folder of the kit's");
        folder.into_os_string()
    };
    let mut env: Vec<_> = std::env::vars_os()
        .filter(|(k, _)| {
            !["XDG_STATE_HOME", "XDG_CONFIG_HOME", "TMPDIR"]
                .iter()
                .any(|v| k == v)
                && k != sluice::profiles::places::USER_SCRATCH_VAR
        })
        .collect();
    env.extend([
        ("XDG_STATE_HOME".into(), at("state")),
        ("XDG_CONFIG_HOME".into(), settings(kit).into_os_string()),
        ("TMPDIR".into(), at("tmp")),
        // Made by sluice, as a folder closed to everyone else.
        (
            sluice::profiles::places::USER_SCRATCH_VAR.into(),
            user_scratch(kit).into_os_string(),
        ),
    ]);
    env
}

/// sluice at a path in the kit's state folder: a script that runs the
/// binary with the state folder and the user's scratch folder of
/// [`host_env`]. A run's supervisor takes the environment of the process
/// that starts it, so a test's runs started with this as their sluice
/// keep their state in the kit, and the test changes nothing of its own
/// process's environment, which the other tests of the process share.
pub fn kit_sluice(kit: &Kit) -> PathBuf {
    let env = host_env(kit);
    let var = |name: &str| {
        let (_, value) = env.iter().find(|(k, _)| k == name).expect("set");
        value.to_string_lossy().into_owned()
    };
    let path = kit.state().join("bin/sluice");
    if !path.exists() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            format!(
                "#!/bin/sh\nXDG_STATE_HOME='{}' {}='{}' exec '{}' \"$@\"\n",
                var("XDG_STATE_HOME"),
                sluice::profiles::places::USER_SCRATCH_VAR,
                var(sluice::profiles::places::USER_SCRATCH_VAR),
                env!("CARGO_BIN_EXE_sluice"),
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

/// `sluice` with `args`, in `env`, as a call of the kit's children.
pub fn sluice_call(env: &[(OsString, OsString)], args: &[&str]) -> Call {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sluice"));
    command.args(args).env_clear().envs(env.iter().cloned());
    Call::new("sluice", command)
}

/// `sluice host` in `env`, served through the kit with `sluice host
/// --stop` as its stop command, which the kit runs at its end, so the
/// host and its children end before the kit's end kills what is left.
pub async fn serve_host(kit: &Kit, env: &[(OsString, OsString)]) -> weir_resident::children::Child {
    kit.serve(
        sluice_call(env, &["host"]),
        sluice_call(env, &["host", "--stop"]),
    )
    .await
    .expect("sluice host started")
}

/// Gives the kit `sluice host --stop` in `env`: the stop command of each
/// `sluice host` that a command of the test starts there, in a session of
/// its own, which the kit runs at its end (spec test-children, "A test
/// gives the kit the stop command of each sluice host it starts"). The
/// kit keeps a stop command beside the server it starts, and the host is
/// the command's to start, so the server given is `true`, which ends at
/// once. Called from a body on the kit's pool for blocking work.
pub fn stops_host(kit: &Kit, env: &[(OsString, OsString)]) {
    let handle = tokio::runtime::Handle::current();
    let mut none = handle
        .block_on(kit.serve(
            Call::new("true", Command::new("true")),
            sluice_call(env, &["host", "--stop"]),
        ))
        .expect("the kit keeps the host's stop command");
    handle.block_on(none.wait()).expect("true ends");
}

/// The setup of sluice's tests: the kit's, its pool for blocking work
/// bounded as `sluice host` bounds its own (the change
/// `sluice-runs-on-the-residents-skeleton`).
pub fn setup() -> weir_resident::kit::Setup {
    weir_resident::kit::Setup {
        blocking: sluice::host_process::BLOCKING_THREADS,
        ..weir_resident::kit::Setup::default()
    }
}

/// Runs `test`, a test's synchronous body, in the kit, on the kit's pool
/// for blocking work, as sluice host runs its core's calls, given the
/// kit. A panic in the body fails the test with the body's own words.
pub fn in_kit<T: Send + 'static>(test: impl FnOnce(Kit) -> T + Send + 'static) -> T {
    weir_resident::kit::run(setup(), |kit| async move {
        let given = kit.clone();
        kit.tasks().core(move || test(given)).await
    })
}

/// The programs of the kit, for a body on the kit's pool for blocking
/// work: each runs through the kit's children, and a run's supervisor
/// starts through a `Direct` on the kit's state folder, as a pool's job
/// starts it, so that its start waits until it holds its run, and its
/// record is among the records of the kit's children.
pub fn programs(kit: &Kit) -> Programs {
    let children = tokio::runtime::Handle::current().block_on(kit.children());
    let direct = weir_resident::children::Direct::new(kit.state())
        .expect("a child call on the kit's state folder");
    Programs::new(
        Arc::new(children),
        None,
        Arc::new(sluice::runs::DirectSupervisors::new(direct.into())),
    )
}

/// `command`, a child that the test calls `what`, started through the
/// kit's children, from a body on the kit's pool for blocking work: the
/// leader of a group of its own, killed whole where it drops, and ended
/// at the kit's end where it still runs.
pub fn started(kit: &Kit, what: &str, command: Command) -> Child {
    let handle = tokio::runtime::Handle::current();
    let children = handle.block_on(kit.children());
    handle
        .block_on(children.start(Call::new(what, command)))
        .unwrap_or_else(|e| panic!("the child `{what}` did not start: {e}"))
}

/// The end of `child`, a child of the kit's, waited for from a body on
/// the kit's pool for blocking work: its leader's exit, once what is left
/// of its group is killed.
pub fn ended(child: &mut Child) -> std::process::ExitStatus {
    let exit = tokio::runtime::Handle::current()
        .block_on(child.wait())
        .unwrap_or_else(|e| panic!("the child `{}` did not end: {e}", child.what()));
    exit.status
}

/// `command`, a child that the test calls `what`, run to its end through
/// the kit's children, from a body on the kit's pool for blocking work,
/// its output and its errors written to unnamed files: its pid, for a
/// test that reads what the process did by its pid, and what it printed.
pub fn run(kit: &Kit, what: &str, mut command: Command) -> (u32, Output) {
    use std::io::{Read as _, Seek as _};
    let (mut out, mut err) = (tempfile::tempfile().unwrap(), tempfile::tempfile().unwrap());
    command
        .stdout(out.try_clone().unwrap())
        .stderr(err.try_clone().unwrap());
    let mut child = started(kit, what, command);
    let pid = child.pid();
    let status = ended(&mut child);
    let read = |file: &mut std::fs::File| {
        let mut bytes = Vec::new();
        file.rewind().unwrap();
        file.read_to_end(&mut bytes).unwrap();
        bytes
    };
    let (stdout, stderr) = (read(&mut out), read(&mut err));
    (
        pid,
        Output {
            status,
            stdout,
            stderr,
        },
    )
}

/// A watch on the file events of the kit's state folder and of all under
/// it, live once it is made. The system's events begin a moment after a
/// watch is set, and macOS's FSEvents tells no change made in that moment,
/// even one made after a look found the path not there yet. So the watch
/// writes a mark of its own in the folder, and is made only once the
/// mark's event has come: each change after that is told. A test that
/// waits on a path waits on this watch, with no bound on time of its own.
pub struct Watched {
    _watcher: notify_debouncer_full::notify::RecommendedWatcher,
    events: std::sync::mpsc::Receiver<
        notify_debouncer_full::notify::Result<notify_debouncer_full::notify::Event>,
    >,
}

impl Watched {
    /// A watch of `kit`'s state folder, live.
    pub fn new(kit: &Kit) -> Watched {
        use notify_debouncer_full::notify::{recommended_watcher, RecursiveMode, Watcher};
        // The folder resolved: the system's events name resolved paths.
        let root = std::fs::canonicalize(kit.state()).expect("the kit's state folder, resolved");
        let (told, events) = std::sync::mpsc::channel();
        let mut watcher = recommended_watcher(move |e| {
            let _ = told.send(e);
        })
        .expect("a watcher");
        watcher
            .watch(&root, RecursiveMode::Recursive)
            .expect("a watch on the kit's state folder");
        let mark = tempfile::Builder::new()
            .prefix(".watched")
            .tempfile_in(&root)
            .expect("the watch's mark");
        loop {
            let event = events.recv().expect("the folder's events");
            if event.is_ok_and(|e| e.need_rescan() || e.paths.iter().any(|p| p == mark.path())) {
                break;
            }
        }
        drop(mark);
        Watched {
            _watcher: watcher,
            events,
        }
    }

    /// Blocks until `path`, under the kit's state folder, is there or
    /// gone, as `there` says. A folder not there yet is waited for, never
    /// made: sluice makes the user's short folder closed to everyone else,
    /// and refuses one made otherwise.
    pub fn until(&self, path: &Path, there: bool) {
        while path.exists() != there {
            let _event = self.events.recv().expect("the folder's events");
        }
    }

    /// Blocks until the file `path`, under the kit's state folder, holds
    /// other than `was`.
    pub fn until_other(&self, path: &Path, was: &str) {
        while std::fs::read_to_string(path).unwrap_or_default() == was {
            let _event = self.events.recv().expect("the folder's events");
        }
    }

    /// Blocks until the file `path`, under the kit's state folder, holds
    /// `words`.
    pub fn until_holds(&self, path: &Path, words: &str) {
        while !std::fs::read_to_string(path)
            .unwrap_or_default()
            .contains(words)
        {
            let _event = self.events.recv().expect("the folder's events");
        }
    }
}

/// Blocks until `path`, under `kit`'s state folder, is there or gone, as
/// `there` says, on a live watch of the folder's file events.
pub fn until_path(kit: &Kit, path: &Path, there: bool) {
    Watched::new(kit).until(path, there);
}

/// The folder `name` under the kit's state folder, made once, by its real
/// path, as git and sluice name the folders that they read.
pub fn folder(kit: &Kit, name: &str) -> PathBuf {
    let dir = kit.state().join(name);
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent).expect("the kit's folder's parent");
    }
    std::fs::create_dir(&dir).unwrap_or_else(|e| panic!("the kit's folder {name}: {e}"));
    std::fs::canonicalize(&dir).expect("the kit's folder, resolved")
}

/// The folder standing for the user's scratch directory (35 as amended,
/// rule core.30) for every sluice a test starts and every place seam a
/// test builds beside one: `u` in the kit's state folder, shared by the
/// test's sluices as a host's processes share the user's directory, and
/// made by sluice, as a folder closed to everyone else.
pub fn user_scratch(kit: &Kit) -> PathBuf {
    std::fs::canonicalize(kit.state())
        .expect("the kit's state folder, resolved")
        .join("u")
}

/// herdr's variables, which every pane it runs sets (51).
pub const HERDR: [&str; 8] = [
    "HERDR_ENV",
    "HERDR_SESSION",
    "HERDR_SOCKET_PATH",
    "HERDR_PANE_ID",
    "HERDR_TAB_ID",
    "HERDR_WORKSPACE_ID",
    "HERDR_AGENT",
    "HERDR_BIN_PATH",
];

/// Out of reach of whatever runs git under `c`, sluice included: the
/// user's and the system's git config, so their credential helpers, and
/// every prompt and askpass program. No test may reach the user's
/// credentials or ask anyone anything. A sluice run under `c` skips the
/// retry policy's pauses, which the fakes count tries through (134), and
/// is in no herdr pane, so it records none and pushes into none (51).
/// It is started under no caller's trace context, so a suite run under
/// `sluice exec` while it sends traces nests none of its sluices in its
/// own trace or keeps it on their records (153; design D9 of
/// `a-sluice-command-shows-inside-its-callers-trace`). It reads none of
/// the host's settings, `~/.config/sluice/config.toml`, but those a test
/// gives it by an `XDG_CONFIG_HOME` of its own: a host whose service
/// manager keeps `sluice daemon` (`[daemon] managed`) would otherwise
/// have its commands start no host process. Its user's scratch directory
/// and its git config are the kit's.
pub fn isolated<'a>(c: &'a mut Command, kit: &Kit) -> &'a mut Command {
    for v in HERDR {
        c.env_remove(v);
    }
    c.env_remove("TRACEPARENT").env_remove("TRACESTATE");
    c.env("SLUICE_RETRY_SLEEP", "record")
        .env("XDG_CONFIG_HOME", settings(kit))
        .env(
            sluice::profiles::places::USER_SCRATCH_VAR,
            user_scratch(kit),
        )
        .env("GIT_CONFIG_GLOBAL", test_git_config(kit))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env_remove("GIT_ASKPASS")
        .env_remove("SSH_ASKPASS")
}

/// The settings folder of each sluice a test starts in the kit, standing
/// for the host's: `config` in the kit's state folder, which holds no
/// settings, made once. [`host_env`] and [`isolated`] name it alike.
fn settings(kit: &Kit) -> PathBuf {
    let path = kit.state().join("config");
    std::fs::create_dir_all(&path).expect("the kit's settings folder");
    path
}

/// The global git configuration of every git a test runs, sluice's own
/// among them, in the kit's state folder: nothing but git's maintenance
/// turned off. A push into a test's bare repository otherwise starts `git
/// maintenance run --auto --detach`, which outlives the test. The file
/// holds no credential helper, as `/dev/null` held none. A push to a local
/// repository keeps this variable for the receiving side, where it clears
/// `GIT_CONFIG_COUNT`.
pub fn test_git_config(kit: &Kit) -> PathBuf {
    let path = kit.state().join("gitconfig");
    let text = "[maintenance]\n\tauto = false\n[gc]\n\tauto = 0\n[receive]\n\tautogc = false\n";
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
        let tmp = path.with_extension(format!("{:?}.tmp", std::thread::current().id()));
        std::fs::write(&tmp, text).expect("the tests' git configuration");
        std::fs::rename(&tmp, &path).expect("the tests' git configuration");
    }
    path
}

/// git, [`isolated`], with every credential helper cleared before any a
/// test gives. A `sluice host` its hook starts passes only when asked, as
/// the ones the tests' commands start do, so a git command of a test moves
/// no queue (the change `the-git-hook-asks-sluice-host`, design D1).
pub fn git_command(kit: &Kit) -> Command {
    let mut c = Command::new("git");
    isolated(&mut c, kit)
        .args(["-c", "credential.helper="])
        .env("SLUICE_ROUND_SLEEP", "record");
    c
}

/// A repository's own config clears credential helpers and askpass, so
/// the git sluice's profiles run in it reaches none of the user's.
fn no_credentials(dir: &Path, kit: &Kit, programs: &Programs) {
    for (key, value) in [("credential.helper", ""), ("core.askPass", "")] {
        let mut git = git_command(kit);
        git.arg("--git-dir").arg(dir).args(["config", key, value]);
        let out = programs.output("git", git).expect("run git");
        assert!(out.status.success(), "git config {key}");
    }
}

/// `tests` starting `request` in a combination's part it holds first: a
/// round's start, refused with [`sluice_seams::AtBound`] where the host has
/// no room (71; rule core.49).
pub fn start(
    tests: &dyn sluice_seams::Tests,
    request: &sluice_seams::RunRequest,
) -> anyhow::Result<sluice_seams::RunHandle> {
    let part = tests
        .hold(sluice_seams::RunKind::Queue, "main")?
        .ok_or(sluice_seams::AtBound)?;
    tests.start(request, part)
}

/// A git that counts its starts (129): a folder of the kit's holding a
/// `git` script that appends the pid of the process that started it and
/// its arguments, one line per start, to a log, then runs the git found
/// on the path when it was made, by its absolute path. A test puts the
/// folder first on the path of the sluice it starts, and every other
/// isolation stays.
pub struct CountingGit {
    dir: PathBuf,
}

impl CountingGit {
    /// The counting git in the kit's folder `name`.
    pub fn new(kit: &Kit, name: &str) -> CountingGit {
        let real = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .map(|d| d.join("git"))
            .find(|p| p.is_file())
            .expect("git on the path");
        let dir = folder(kit, name);
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let script = bin.join("git");
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\nprintf '%s\\t%s\\n' \"$PPID\" \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
                dir.join("log").display(),
                real.display()
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        CountingGit { dir }
    }

    /// `c` with this git first on its path: the path `c` was given, or
    /// the test's own.
    pub fn on<'a>(&self, c: &'a mut Command) -> &'a mut Command {
        let given = c
            .get_envs()
            .find(|(k, _)| *k == "PATH")
            .and_then(|(_, v)| v.map(|v| v.to_os_string()));
        let rest = given
            .or_else(|| std::env::var_os("PATH"))
            .unwrap_or_default();
        let mut path = vec![self.dir.join("bin")];
        path.extend(std::env::split_paths(&rest));
        c.env("PATH", std::env::join_paths(path).unwrap())
    }

    /// Each start so far, its arguments as one line.
    pub fn starts(&self) -> Vec<String> {
        self.parented().into_iter().map(|(_, args)| args).collect()
    }

    /// Each start so far: the pid of the process that started it, and its
    /// arguments as one line.
    pub fn parented(&self) -> Vec<(u32, String)> {
        std::fs::read_to_string(self.dir.join("log"))
            .unwrap_or_default()
            .lines()
            .map(|l| match l.split_once('\t') {
                Some((pid, args)) => (pid.parse().unwrap_or(0), args.to_string()),
                None => (0, l.to_string()),
            })
            .collect()
    }

    /// How many times it has started.
    pub fn count(&self) -> usize {
        self.starts().len()
    }
}

/// A repository on disk whose `main` holds a policy, driven through the
/// binary with the host's config and state its own, folders of the kit's,
/// and git counting its starts (129). The kit holds the stop command of
/// the `sluice host` that its commands start, which ends the host and its
/// runs at the kit's end.
pub struct OnDisk {
    pub repo: Repo,
    pub git: CountingGit,
    pub config: PathBuf,
    pub state: PathBuf,
    pub sessions: PathBuf,
}

impl OnDisk {
    /// `policy` committed on `main` of a repository in the kit's folder
    /// `name`, the branch checked out.
    pub fn new(kit: &Kit, name: &str, policy: &str) -> OnDisk {
        let repo = Repo::new(kit, name);
        repo.write(".config/sluice.toml", policy);
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "sluice's policy"]);
        OnDisk::with_repo(kit, name, repo)
    }

    /// `repo`, driven with config, state and sessions of its own in the
    /// kit's folders named after `name`; the kit is given the stop
    /// command of the host its commands start.
    pub fn with_repo(kit: &Kit, name: &str, repo: Repo) -> OnDisk {
        let config = folder(kit, &format!("{name}-config"));
        let state = folder(kit, &format!("{name}-state"));
        repo.with_host(&config, &state);
        let d = OnDisk {
            repo,
            git: CountingGit::new(kit, &format!("{name}-git")),
            config,
            state,
            sessions: folder(kit, &format!("{name}-sessions")),
        };
        stops_host(kit, &env_of(&d.command(d.repo.dir())));
        d
    }

    /// The kit this setup is in.
    pub fn kit(&self) -> &Kit {
        &self.repo.kit
    }

    /// The binary, run in `dir` under [`isolated`], with this setup's
    /// config, state and counting git, in no session.
    pub fn command(&self, dir: &Path) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_sluice"));
        isolated(&mut c, self.kit())
            .current_dir(dir)
            .env("XDG_CONFIG_HOME", &self.config)
            .env("XDG_STATE_HOME", &self.state)
            .env_remove("SLUICE_AGENT")
            .env_remove("SLUICE_OTEL")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .stdin(Stdio::null());
        self.git.on(&mut c);
        c
    }

    /// `c`, a command of this setup's, run to its end through the kit's
    /// children, what it printed kept.
    pub fn output(&self, c: Command) -> Output {
        self.repo
            .programs
            .output("sluice", c)
            .expect("the command ran")
    }

    /// The binary run in the repository with `args`, its pauses between
    /// rounds skipped.
    pub fn sluice(&self, args: &[&str]) -> Output {
        let mut c = self.command(self.repo.dir());
        c.env("SLUICE_ROUND_SLEEP", "record").args(args);
        self.output(c)
    }

    /// A session's worktree on `unit/<name>` off `main`, with one commit
    /// of its own file: its directory.
    pub fn session(&self, name: &str) -> PathBuf {
        self.session_with(name, &[])
    }

    /// [`OnDisk::session`], its commit also writing `files`.
    pub fn session_with(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = self.sessions.join(name);
        self.repo.git(&[
            "worktree",
            "add",
            "-q",
            "-b",
            &format!("unit/{name}"),
            dir.to_str().unwrap(),
            "main",
        ]);
        std::fs::write(dir.join(format!("{name}.txt")), name).unwrap();
        for (path, content) in files {
            std::fs::write(dir.join(path), content).unwrap();
        }
        let at = dir.to_str().unwrap();
        self.repo.git(&["-C", at, "add", "-A"]);
        self.repo.git(&["-C", at, "commit", "-q", "-m", name]);
        dir
    }

    /// [`OnDisk::session`] submitted to `main` and waited on until it
    /// landed.
    pub fn land(&self, name: &str) {
        self.land_with(name, &[]);
    }

    /// [`OnDisk::session_with`] submitted to `main` and waited on until it
    /// landed.
    pub fn land_with(&self, name: &str, files: &[(&str, &str)]) {
        let dir = self.session_with(name, files);
        let mut c = self.command(&dir);
        c.env("SLUICE_ROUND_SLEEP", "record")
            .args(["submit", "main"]);
        let out = self.output(c);
        assert!(
            out.status.success(),
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// The environment `c` runs with: the test's own, with what `c` sets and
/// removes.
pub fn env_of(c: &Command) -> Vec<(OsString, OsString)> {
    let mut env: std::collections::BTreeMap<OsString, OsString> = std::env::vars_os().collect();
    for (k, v) in c.get_envs() {
        match v {
            Some(v) => {
                env.insert(k.to_os_string(), v.to_os_string());
            }
            None => {
                env.remove(k);
            }
        }
    }
    env.into_iter().collect()
}

impl OnDisk {
    /// The way to this setup's host process, as a command run in `dir`
    /// with this setup's environment reaches it (135).
    pub fn client(&self, dir: &Path) -> sluice::host_process::client::Client {
        sluice::host_process::client::Client::new(
            Path::new(env!("CARGO_BIN_EXE_sluice")),
            env_of(&self.command(dir)),
        )
        .expect("the host process's paths")
    }

    /// A second repository on this host, in the kit's folder `name`, its
    /// `main` holding `policy`, driven with this setup's config and state.
    pub fn another(&self, name: &str, policy: &str) -> Repo {
        let repo = Repo::new(self.kit(), name);
        repo.with_host(&self.config, &self.state);
        repo.write(".config/sluice.toml", policy);
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "sluice's policy"]);
        repo
    }

    /// The repository holding `dir`, as sluice names it: its common git
    /// directory, as the overview's `repository` gives it.
    pub fn repository(&self, dir: &Path) -> String {
        let mut c = self.command(dir);
        c.env("SLUICE_ROUND_SLEEP", "record")
            .args(["overview", "--json"]);
        let out = self.output(c);
        let doc: serde_json::Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)));
        doc["repository"]
            .as_str()
            .expect("a repository")
            .to_string()
    }
}

/// A repository with one worktree in a folder of the kit's, built with
/// the git command, each git run through the kit's children.
pub struct Repo {
    dir: PathBuf,
    kit: Kit,
    programs: Programs,
    /// The settings and state folders its git's hook reaches `sluice host`
    /// with, where a setup names them: the hook asks the setup's own
    /// `sluice host` (the change `the-git-hook-asks-sluice-host`, design
    /// D1).
    host: std::sync::Mutex<Option<(PathBuf, PathBuf)>>,
}

impl Repo {
    /// A repository in the kit's folder `name`, its `main` holding one
    /// commit.
    pub fn new(kit: &Kit, name: &str) -> Repo {
        let repo = Repo::at(kit, folder(kit, name));
        repo.git(&["init", "-q", "-b", "main"]);
        no_credentials(&repo.dir().join(".git"), kit, &repo.programs);
        repo.write("README", "scratch\n");
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "root"]);
        repo
    }

    /// The repository to be in `dir`, a folder of the kit's.
    fn at(kit: &Kit, dir: PathBuf) -> Repo {
        Repo {
            dir,
            kit: kit.clone(),
            programs: programs(kit),
            host: Default::default(),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The kit it is in.
    pub fn kit(&self) -> &Kit {
        &self.kit
    }

    /// The programs of its kit, through which each of its gits runs.
    pub fn programs(&self) -> &Programs {
        &self.programs
    }

    /// From now on, the hook of its git reaches the `sluice host` of the
    /// settings folder `config` and the state folder `state`.
    pub fn with_host(&self, config: &Path, state: &Path) {
        *self.host.lock().unwrap() = Some((config.to_path_buf(), state.to_path_buf()));
    }

    /// A bare clone of this repository, in the kit's folder named after
    /// it, added as its remote `origin`: a remote to git as a forge is.
    /// Its folder.
    pub fn bare_origin(&self) -> PathBuf {
        let name = self.dir.file_name().unwrap().to_string_lossy();
        let bare = folder(&self.kit, &format!("{name}-origin.git"));
        let at = bare.to_str().unwrap();
        self.git(&["clone", "-q", "--bare", ".", at]);
        no_credentials(&bare, &self.kit, &self.programs);
        self.git(&["remote", "add", "origin", at]);
        self.git(&["fetch", "-q", "origin"]);
        bare
    }

    /// A clone of `remote` in the kit's folder `name`, as another host's
    /// repository.
    pub fn clone_of(kit: &Kit, remote: &Path, name: &str) -> Repo {
        let repo = Repo::at(kit, folder(kit, name));
        repo.git(&["clone", "-q", remote.to_str().unwrap(), "."]);
        no_credentials(&repo.dir().join(".git"), kit, &repo.programs);
        repo
    }

    /// Commit `changes` on the branch checked out and push it to `origin`;
    /// returns the new head.
    pub fn push_change(&self, path: &str, content: &str) -> String {
        self.write(path, content);
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", path]);
        self.git(&["push", "-q", "origin", "HEAD:main"]);
        self.rev("HEAD")
    }

    /// Run git in the worktree; panics on failure, returns stdout trimmed.
    pub fn git(&self, args: &[&str]) -> String {
        let out = self.git_raw(args);
        assert!(
            out.status.success(),
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// git in the worktree, as a session runs it. Where the repository has
    /// sluice's hook, the hook asks the `sluice host` of the setup's
    /// settings and state where [`Repo::with_host`] named them, and else
    /// of the test's own folders in the repository, whose stop command the
    /// test gives the kit (the change `the-git-hook-asks-sluice-host`,
    /// design D1).
    pub fn git_raw(&self, args: &[&str]) -> Output {
        let (config, state) = self.host.lock().unwrap().clone().unwrap_or_else(|| {
            (
                self.dir().join(".git/no-config"),
                self.dir().join(".git/no-state"),
            )
        });
        let mut git = git_command(&self.kit);
        git.current_dir(self.dir())
            .args(args)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env("XDG_CONFIG_HOME", config)
            .env("XDG_STATE_HOME", state)
            .env("GIT_AUTHOR_NAME", "test")
            .env("GIT_AUTHOR_EMAIL", "test@localhost")
            .env("GIT_COMMITTER_NAME", "test")
            .env("GIT_COMMITTER_EMAIL", "test@localhost");
        self.programs.output("git", git).expect("run git")
    }

    pub fn write(&self, path: &str, content: &str) {
        let p = self.dir().join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, content).unwrap();
    }

    pub fn rev(&self, name: &str) -> String {
        self.git(&["rev-parse", name])
    }

    /// A branch off `from` with one commit applying `changes` (`None`
    /// deletes, `Some((from, to))` in `renames` renames); returns its head.
    pub fn branch(&self, name: &str, from: &str, changes: &[(&str, Option<&str>)]) -> String {
        self.branch_with(name, from, changes, &[])
    }

    pub fn branch_with(
        &self,
        name: &str,
        from: &str,
        changes: &[(&str, Option<&str>)],
        renames: &[(&str, &str)],
    ) -> String {
        self.git(&["switch", "-q", "-C", name, from]);
        for (path, content) in changes {
            match content {
                Some(c) => self.write(path, c),
                None => {
                    self.git(&["rm", "-q", path]);
                }
            }
        }
        for (a, b) in renames {
            self.git(&["mv", a, b]);
        }
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", name]);
        let head = self.rev("HEAD");
        self.git(&["switch", "-q", "--detach", "main"]);
        head
    }
}

thread_local! {
    /// The version of sluice this thread's fakes' host is (129).
    static VERSION: Cell<&'static str> = const { Cell::new(sluice::VERSION) };
}

/// The version of sluice the fakes' host is on this thread: `VERSION`,
/// unless [`set_version`] gave it another.
pub fn version() -> &'static str {
    VERSION.with(Cell::get)
}

/// Make the fakes' host on this thread a sluice of `version`, as a
/// process of a newer or older sluice than a reader the test holds.
pub fn set_version(version: &'static str) {
    VERSION.with(|v| v.set(version));
}

/// The host over the fakes: session runs counted by the fake check seam,
/// a reserve, no run directories, the test's own [`readers`], the thread's
/// [`version`], and the host process in the test's own process.
pub struct FakeHost {
    pub world: sluice_fakes::World,
    pub reserved: usize,
    pub process: FakeProcess,
    /// This host as its peers name it, the span an outcome stays owed
    /// among it (the host's `[deliveries] expire_after`).
    pub peer: sluice_core::Peer,
}

impl FakeHost {
    pub fn new(world: sluice_fakes::World, reserved: usize) -> FakeHost {
        FakeHost {
            world,
            reserved,
            process: FakeProcess {
                reserved,
                ..FakeProcess::default()
            },
            peer: sluice_core::Peer::default(),
        }
    }

    /// This host, its outcomes owed for `span` once recorded (weir 104).
    pub fn owing_for(mut self, span: std::time::Duration) -> FakeHost {
        self.peer.expire_after = span;
        self
    }
}

thread_local! {
    /// The chain the tests' host on this thread reaches AWS through, where
    /// a test points it at the fake of AWS, which answers each call in the
    /// test's own process ([`aws::FakeAws::point_here`]).
    pub(crate) static AWS_AT: RefCell<Option<sluice::profiles::codebuild::sdk::Chain>> =
        const { RefCell::new(None) };
    /// A document the fakes' host process on this thread sends its
    /// subscribers in place of its own reading's, as a test sets it (the
    /// change `sluice-host-answers-every-read`, design D6).
    static SENDS: RefCell<Option<serde_json::Value>> = const { RefCell::new(None) };
    /// The last document the fakes' host process on this thread sent.
    static SENT: RefCell<Option<serde_json::Value>> = const { RefCell::new(None) };
    /// How many passes the fakes' host process on this thread made: its
    /// document is read again after each, as `sluice host` reads it after
    /// each reading (design D6).
    static PASSES: Cell<u64> = const { Cell::new(0) };
    /// Whether the fakes' host process on this thread is to end at its
    /// next ask, as one killed does.
    static ENDS: Cell<bool> = const { Cell::new(false) };
    /// The room of the fakes' host process on this thread, which outlives
    /// each command a test runs, as sluice's host process outlives the
    /// commands that reach it (record 0087; design D12).
    static ROOM: RefCell<Option<sluice::host_process::room::Shared>> = const { RefCell::new(None) };
}

/// The fakes' host process on this thread sends `doc` to its subscribers,
/// whatever the records hold, until the guard is dropped (design D6).
pub fn host_sends(doc: &serde_json::Value) -> Sends {
    host_sends_on(doc);
    Sends
}

/// The fakes' host process on this thread sends `doc` from now on.
pub fn host_sends_on(doc: &serde_json::Value) {
    SENDS.with(|s| *s.borrow_mut() = Some(doc.clone()));
}

/// The document the fakes' host process on this thread last sent a
/// subscriber; `None` before the first.
pub fn sent() -> Option<serde_json::Value> {
    SENT.with(|s| s.borrow().clone())
}

/// While it lives, the fakes' host process sends the document a test set.
pub struct Sends;

impl Drop for Sends {
    fn drop(&mut self) {
        SENDS.with(|s| *s.borrow_mut() = None);
    }
}

/// The fakes' host process on this thread ends at its next ask, killed:
/// it lets the reader's place go, answers that ask with nothing, and the
/// next ask finds one started again, which takes the place afresh (129).
pub fn end_host_process() {
    ENDS.with(|e| e.set(true));
}

/// The fakes' host's room on this thread, bounded as the check seam and
/// `reserved` say now.
pub fn fake_room(bound: usize, reserved: usize) -> sluice::host_process::room::Shared {
    ROOM.with(|r| {
        let room = r
            .borrow_mut()
            .get_or_insert_with(|| {
                sluice::host_process::room::Shared::new(sluice::host_process::room::Room::new(
                    bound, reserved,
                ))
            })
            .clone();
        room.lock().bounds(bound, reserved);
        room
    })
}

/// The document that the fakes' host process sends a subscriber of the
/// repository `h` binds: the overview that `sluice overview --json` prints,
/// as sluice's host process reads it, or its error document where the read
/// failed, naming the follower's tick of a second.
fn overview_document(h: &sluice::host_process::Here<'_, '_>) -> serde_json::Value {
    let mut out = Vec::new();
    let mut doc = match sluice::overview::run(h.s, h.host, h.clock, h.pulls, true, &mut out) {
        Ok(_) => serde_json::from_slice(&out).expect("the overview's JSON"),
        Err(e) => sluice::told::document(sluice::told::Kind::Internal, &format!("{e:#}"), &[]),
    };
    doc["tick"] = 1.into();
    doc
}

/// sluice's host process as the fakes' host answers it, in the test's own
/// process (design D13): a pass and a step run the pass or the round on
/// the fakes' seams there, through the same `host_process::pass` the host
/// process runs; a session's or a preview's room is asked of the room it
/// keeps; and it passes only when asked, so a follower asks a pass at each
/// tick and a serve holds the repository for the next ask. What it reads
/// with lasts one command.
#[derive(Default)]
pub struct FakeProcess {
    reserved: usize,
    kept: std::sync::Mutex<sluice::host_process::pass::Kept>,
    /// The policies its passes read, kept across them as the host
    /// process's task keeps them (129).
    policies: sluice_core::Policies,
}

impl FakeProcess {
    fn room(
        &self,
        here: &sluice::host_process::Here<'_, '_>,
    ) -> anyhow::Result<sluice::host_process::room::Shared> {
        Ok(fake_room(here.s.seams().tests.bound()?, self.reserved))
    }

    /// The fakes' seams with their parts held of the room, as the host
    /// process holds a repository's.
    fn roomed<'a>(
        &self,
        here: &sluice::host_process::Here<'a, '_>,
    ) -> anyhow::Result<roomed::Roomed<'a>> {
        Ok(roomed::Roomed {
            inner: here.s.seams().tests,
            room: self.room(here)?,
            repository: here.repository()?,
            bound: here.s.seams().tests.bound()?,
            reserved: self.reserved,
        })
    }
}

impl sluice::host_process::HostProcess for FakeProcess {
    fn asked_only(&self) -> bool {
        true
    }

    fn note(&self, _: &sluice::host_process::Here<'_, '_>) -> anyhow::Result<()> {
        Ok(())
    }

    /// It passes only when asked: a serve holds the repository, and the
    /// test's next command that asks moves it.
    fn serve(&self, _: &sluice::host_process::Here<'_, '_>) -> anyhow::Result<()> {
        Ok(())
    }

    /// The fakes' host process is the test's own process: it answers.
    fn reach(&self, _: &sluice::host_process::Here<'_, '_>) -> anyhow::Result<()> {
        Ok(())
    }

    fn step(
        &self,
        here: &sluice::host_process::Here<'_, '_>,
        branch: &str,
    ) -> anyhow::Result<serde_json::Value> {
        let roomed = self.roomed(here)?;
        let seams = sluice_core::Seams {
            tests: &roomed,
            ..here.s.seams()
        };
        let s = sluice_core::Sluice::new(seams, here.clock)
            .as_peer(here.host.peer())
            .keeping(&self.policies);
        sluice::host_process::pass::step(&s, here.pulls, here.clock, branch)
    }

    fn pass(
        &self,
        here: &sluice::host_process::Here<'_, '_>,
    ) -> anyhow::Result<sluice::host_process::pass::Report> {
        if ENDS.with(|e| e.replace(false)) {
            *self.kept.locked() = Default::default();
            anyhow::bail!("sluice's host process ended");
        }
        PASSES.with(|p| p.set(p.get() + 1));
        let roomed = self.roomed(here)?;
        let seams = sluice_core::Seams {
            tests: &roomed,
            ..here.s.seams()
        };
        let s = sluice_core::Sluice::new(seams, here.clock)
            .as_peer(here.host.peer())
            .keeping(&self.policies);
        sluice::host_process::pass::pass(
            &s,
            here.host,
            here.pulls,
            here.clock,
            true,
            &mut self.kept.locked(),
        )
    }

    /// It passes only when asked: a read is answered at once, as the
    /// fakes' records stand, which every read reads directly.
    fn read(
        &self,
        here: &sluice::host_process::Here<'_, '_>,
        _: bool,
    ) -> anyhow::Result<sluice::host_process::protocol::Reading> {
        Ok(sluice::host_process::protocol::Reading {
            current: true,
            ended: Some(
                here.clock
                    .now()
                    .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            ),
            refused: None,
            looked: false,
            stale: Default::default(),
        })
    }

    fn hold<'a>(
        &'a self,
        here: &sluice::host_process::Here<'a, '_>,
        kind: sluice_seams::RunKind,
        _place: &str,
        branch: &str,
    ) -> anyhow::Result<Box<dyn sluice::host_process::Holding + 'a>> {
        let roomed = self.roomed(here)?;
        let waiter = roomed.room.lock().wait(&roomed.repository, Some(branch));
        Ok(Box::new(FakeHolding {
            roomed,
            waiter,
            kind,
            said: None,
        }))
    }

    fn room(
        &self,
        here: &sluice::host_process::Here<'_, '_>,
    ) -> anyhow::Result<
        Option<(
            sluice::host_process::protocol::Named,
            sluice::host_process::protocol::RoomView,
        )>,
    > {
        let roomed = self.roomed(here)?;
        let running = sluice_seams::Tests::running(&roomed)?;
        let mut room = roomed.room.lock();
        let now = tokio::time::Instant::now();
        let view = sluice::host_process::protocol::RoomView {
            bound: roomed.bound,
            reserve: room.reserved(),
            queue: running.queue,
            sessions: running.sessions,
            waiting: room.waiting(now),
            turn: room.turn(),
            repositories: room.repositories(now)?,
        };
        let named = sluice::host_process::protocol::Named {
            version: here.host.version().to_string(),
            pid: std::process::id(),
            since: "2026-11-07T00:00:00Z".into(),
            asked_only: true,
            daemon: false,
            program: None,
        };
        Ok(Some((named, view)))
    }

    fn subscribe<'a>(
        &'a self,
        here: Option<&'a sluice::host_process::Here<'a, 'a>>,
        folders: Vec<sluice::host_process::protocol::Added>,
    ) -> anyhow::Result<Box<dyn sluice::host_process::Subscription + 'a>> {
        if ENDS.with(|e| e.replace(false)) {
            anyhow::bail!("sluice's host process ended");
        }
        let here = here.ok_or_else(|| anyhow::anyhow!("the fakes' host reads in a binding"))?;
        let documents = folders
            .iter()
            .any(|f| f.kind != sluice::host_process::protocol::FollowKind::Run);
        Ok(Box::new(FakeSubscription {
            here,
            last: None,
            documents,
            read_at: None,
        }))
    }

    fn wait(
        &self,
        here: Option<&sluice::host_process::Here<'_, '_>>,
        _: &std::path::Path,
        ask: &sluice::host_process::protocol::WaitAsk,
    ) -> anyhow::Result<sluice::host_process::protocol::WaitStep> {
        use sluice::host_process::protocol::{Output, WaitStep};
        let here = here.ok_or_else(|| anyhow::anyhow!("the fakes' host reads in a binding"))?;
        let mut out = Vec::new();
        Ok(
            match sluice::wait_step(here.s, here.host, here.pulls, here.clock, ask, &mut out)? {
                sluice::WaitStepped::Ended(code) => WaitStep::Ended(Output {
                    stdout: String::from_utf8_lossy(&out).into_owned(),
                    stderr: Vec::new(),
                    code,
                    pass: None,
                }),
                sluice::WaitStepped::Follow(own, follows) => WaitStep::Follow {
                    own,
                    follows,
                    said: String::from_utf8_lossy(&out).into_owned(),
                    stderr: Vec::new(),
                },
                sluice::WaitStepped::Pull(pull) => WaitStep::Pull {
                    pull: Box::new(pull),
                    said: String::from_utf8_lossy(&out).into_owned(),
                    stderr: Vec::new(),
                },
                sluice::WaitStepped::Pulls(pulls) => WaitStep::Pulls {
                    pulls: Box::new(pulls),
                    said: String::from_utf8_lossy(&out).into_owned(),
                    stderr: Vec::new(),
                },
            },
        )
    }

    fn pass_of(
        &self,
        here: Option<&sluice::host_process::Here<'_, '_>>,
        _: &std::path::Path,
        _: &dyn sluice_core::Clock,
    ) -> anyhow::Result<sluice::host_process::pass::Report> {
        let here = here.ok_or_else(|| anyhow::anyhow!("the fakes' host reads in a binding"))?;
        sluice::host_process::HostProcess::pass(self, here)
    }
}

/// A subscription of the fakes' host process (the change
/// `sluice-host-answers-every-read`, design D6): the overview of the
/// repository that the command binds, sent where it changed in a part
/// other than its time, as `sluice host` sends it.
struct FakeSubscription<'a> {
    here: &'a sluice::host_process::Here<'a, 'a>,
    last: Option<serde_json::Value>,
    /// Whether it serves documents: `sluice run`'s takes none.
    documents: bool,
    /// The passes made when it last read the document.
    read_at: Option<u64>,
}

impl sluice::host_process::Subscription for FakeSubscription<'_> {
    fn asked_only(&self) -> bool {
        true
    }

    fn say(&mut self, _: &sluice::host_process::protocol::SubscriptionAsk) -> anyhow::Result<()> {
        Ok(())
    }

    fn next(
        &mut self,
        _: std::time::Duration,
    ) -> anyhow::Result<Option<sluice::host_process::protocol::SubscriptionLine>> {
        if ENDS.with(|e| e.replace(false)) {
            anyhow::bail!("sluice's host process ended");
        }
        if !self.documents {
            return Ok(None);
        }
        let h = self.here;
        // A repository gone: the document that says so, in the words its
        // read failed with (design D6).
        let repository = h.host.repository()?;
        if h.host.repository_gone(&repository) {
            let mut doc = overview_document(h);
            if doc.get("error").is_none() {
                let words = format!("the repository at {repository} is gone");
                doc = sluice::told::document(sluice::told::Kind::Internal, &words, &[]);
            }
            doc["gone"] = true.into();
            if self.last.as_ref() == Some(&doc) {
                return Ok(None);
            }
            self.last = Some(doc.clone());
            return Ok(Some(
                sluice::host_process::protocol::SubscriptionLine::Document(
                    sluice::host_process::subscription::Document {
                        folder: std::path::PathBuf::from("."),
                        overview: doc,
                    },
                ),
            ));
        }
        let passes = PASSES.with(Cell::get);
        let sent = SENDS.with(|s| s.borrow().clone());
        if sent.is_none() && self.read_at == Some(passes) {
            return Ok(None);
        }
        self.read_at = Some(passes);
        let doc = sent.unwrap_or_else(|| overview_document(h));
        // A document not yet made: the first reading's follows.
        if doc.is_null() {
            return Ok(None);
        }
        SENT.with(|s| *s.borrow_mut() = Some(doc.clone()));
        let mut untimed = doc.clone();
        if let Some(o) = untimed.as_object_mut() {
            o.remove("at");
        }
        if self.last.as_ref() == Some(&untimed) {
            return Ok(None);
        }
        self.last = Some(untimed);
        Ok(Some(
            sluice::host_process::protocol::SubscriptionLine::Document(
                sluice::host_process::subscription::Document {
                    folder: std::path::PathBuf::from("."),
                    overview: doc,
                },
            ),
        ))
    }
}

/// A session's or a preview's ask of the fakes' room, its wait let go
/// when it is dropped.
struct FakeHolding<'a> {
    roomed: roomed::Roomed<'a>,
    waiter: u64,
    kind: sluice_seams::RunKind,
    said: Option<sluice::host_process::room::Why>,
}

impl sluice::host_process::Holding for FakeHolding<'_> {
    fn next(
        &mut self,
        _: std::time::Duration,
    ) -> anyhow::Result<Option<sluice::host_process::Holds>> {
        use sluice::host_process::room::{Asked, Asker};
        match self.roomed.ask(&Asker::Session(self.waiter), None)? {
            Asked::Held(id) => Ok(Some(sluice::host_process::Holds::Held(
                self.roomed.part(self.kind, id),
            ))),
            Asked::Refused(why) if self.said != Some(why) => {
                self.said = Some(why);
                Ok(Some(sluice::host_process::Holds::Waiting(why)))
            }
            Asked::Refused(_) => Ok(None),
        }
    }
}

impl Drop for FakeHolding<'_> {
    fn drop(&mut self) {
        self.roomed.room.lock().let_go(self.waiter);
    }
}

impl sluice::exec::Host for FakeHost {
    fn reserved(&self) -> usize {
        self.reserved
    }

    /// The chain to the fake of AWS a test on this thread pointed its
    /// host at, else the host's settings, as sluice's own host reaches AWS.
    fn aws(&self, settings: &sluice::instance::Aws) -> sluice::profiles::codebuild::sdk::Chain {
        use sluice::profiles::codebuild::sdk::Chain;
        match AWS_AT.with(|a| a.borrow().clone()) {
            Some(chain) => chain,
            None => Chain::of(settings),
        }
    }

    fn peer(&self) -> sluice_core::Peer {
        self.peer.clone()
    }

    fn host_process(&self) -> &dyn sluice::host_process::HostProcess {
        &self.process
    }

    fn worktree(&self, dir: &str) -> anyhow::Result<String> {
        Ok(dir.to_string())
    }

    fn lock_sessions(&self) -> anyhow::Result<Box<dyn std::any::Any>> {
        Ok(Box::new(()))
    }

    fn begin_session(
        &self,
        _: &dyn std::any::Any,
        run: &sluice::sessions::SessionRun,
    ) -> anyhow::Result<()> {
        self.world.begin_host_run(sluice_seams::HostRun {
            worktree: run.worktree.clone(),
            branch: run.branch.clone(),
            started: run.started.clone(),
            command: run.command.clone(),
            tasks: run.tasks.clone(),
        });
        Ok(())
    }

    fn end_session(&self, worktree: &str) -> anyhow::Result<()> {
        self.world.kill_session(worktree);
        Ok(())
    }

    fn session_tasks(
        &self,
        worktree: &str,
        tasks: &[sluice_seams::TaskProgress],
    ) -> anyhow::Result<()> {
        self.world.session_tasks(worktree, tasks);
        Ok(())
    }

    fn run_dir(&self, _: &sluice_seams::RunHandle) -> Option<PathBuf> {
        None
    }

    fn end_run(&self, _: &sluice_seams::RunHandle) -> anyhow::Result<()> {
        Ok(())
    }

    /// The fakes' revisions are named whole.
    fn revision(&self, rev: &str) -> anyhow::Result<Option<String>> {
        Ok(Some(rev.to_string()))
    }

    fn name(&self) -> String {
        "fake-host".into()
    }

    fn repository(&self) -> anyhow::Result<String> {
        Ok("/fake/repo.git".into())
    }

    /// The fakes' repository is no directory: it is gone when the world
    /// says so.
    fn repository_gone(&self, _: &str) -> bool {
        self.world.is_repository_gone()
    }

    fn tips(&self) -> anyhow::Result<Vec<sluice_seams::Rev>> {
        self.world.tips()
    }

    /// The fakes hold every tip [`FakeHost::tips`] reads.
    fn holds_policy(&self, _tips: &[sluice_seams::Rev]) -> anyhow::Result<bool> {
        self.world.holds_path(sluice_core::policy::POLICY_PATH)
    }

    fn version(&self) -> &str {
        version()
    }

    fn default_branch(&self) -> anyhow::Result<Option<sluice_core::overview::OrderFrom>> {
        Ok(self
            .world
            .head()
            .map(|(branch, local)| sluice_core::overview::OrderFrom { branch, local }))
    }
}

/// A fake container engine listening at `e.sock` in `dir`, answering a
/// `GET /_ping` with `status` and anything else with a 404; its socket's
/// path. Make `dir` as short as the kit's state folder allows: a socket's
/// path is at most 104 bytes on macOS.
pub fn engine(dir: &Path, status: &'static str) -> PathBuf {
    let path = dir.join("e.sock");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let Ok(mut c) = conn else { continue };
            answer_ping(&mut c, status);
        }
    });
    path
}

/// A fake container engine's answer on `c`: `status` to a `GET /_ping`,
/// a 404 to anything else.
fn answer_ping(c: &mut (impl std::io::Read + std::io::Write), status: &str) {
    let mut asked = Vec::new();
    let mut buf = [0u8; 512];
    while !asked.windows(4).any(|w| w == b"\r\n\r\n") {
        match c.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => asked.extend_from_slice(&buf[..n]),
        }
    }
    let status = match asked.starts_with(b"GET /_ping ") {
        true => status,
        false => "HTTP/1.0 404 Not Found",
    };
    let _ = write!(
        c,
        "{status}\r\nApi-Version: 1.47\r\nContent-Length: 2\r\n\r\nOK"
    );
    let _ = c.flush();
}

/// A fake container engine on a local TCP port, answering a `GET /_ping`
/// with `status` and anything else with a 404 (design D5): its port.
pub fn tcp_engine(status: &'static str) -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let Ok(mut c) = conn else { continue };
            answer_ping(&mut c, status);
        }
    });
    port
}

/// What [`Engine::refuse`] has the fake engine answer a removal it
/// refuses: its status and its `message`.
pub const REFUSED: (&str, &str) = (
    "500 Internal Server Error",
    "could not kill the container: the fake engine refuses it",
);

/// The containers a fake [`Engine`] holds, made at each listing.
type Held = Box<dyn Fn() -> serde_json::Value + Send>;

/// What a fake [`Engine`] holds and was asked.
struct EngineState {
    held: Held,
    /// The ids removed, in order: no longer listed.
    removed: Vec<String>,
    /// The removals still to refuse, by id.
    refuse: std::collections::BTreeMap<String, u32>,
    /// How many times its containers were listed.
    listings: u32,
    /// Whether it answers as an engine that keeps each connection open.
    open: bool,
}

/// A fake container engine (record 0121): `GET /_ping` answers `200`;
/// `GET /containers/json?all=true` the containers it holds, less those
/// removed; `DELETE /containers/<id>?force=true&v=true` removes one and
/// answers `204`, `404` for one it does not hold, or [`REFUSED`] while
/// [`Engine::refuse`] says; any other ask a `404`, or a `400` for a
/// removal without both of its parameters. Each connection is answered
/// as the engine answers HTTP/1.0, then closed, unless
/// [`Engine::keep_open`] says otherwise.
#[derive(Clone)]
pub struct Engine {
    socket: Option<PathBuf>,
    port: Option<u16>,
    state: std::sync::Arc<std::sync::Mutex<EngineState>>,
}

impl Engine {
    fn new() -> Engine {
        Engine {
            socket: None,
            port: None,
            state: std::sync::Arc::new(std::sync::Mutex::new(EngineState {
                held: Box::new(|| serde_json::json!([])),
                removed: Vec::new(),
                refuse: Default::default(),
                listings: 0,
                open: false,
            })),
        }
    }

    /// Hold `containers`, a list as `GET /containers/json` gives one.
    pub fn hold(&self, containers: serde_json::Value) -> &Engine {
        self.hold_with(move || containers.clone())
    }

    /// Hold the containers `make` makes, at each listing: for those that
    /// depend on what a run wrote.
    pub fn hold_with(&self, make: impl Fn() -> serde_json::Value + Send + 'static) -> &Engine {
        self.state.lock().unwrap().held = Box::new(make);
        self
    }

    /// Answer as one host's engine answers (2026-11-11): in HTTP/1.1
    /// whatever was asked, a listing in chunks, a removal's `204` with no
    /// length, and each connection held open after its answer until the
    /// asker closes it.
    pub fn keep_open(&self) -> &Engine {
        self.state.lock().unwrap().open = true;
        self
    }

    /// Refuse the next `times` removals of `id` with [`REFUSED`].
    pub fn refuse(&self, id: &str, times: u32) -> &Engine {
        self.state
            .lock()
            .unwrap()
            .refuse
            .insert(id.to_string(), times);
        self
    }

    /// The ids removed, in order.
    pub fn removed(&self) -> Vec<String> {
        self.state.lock().unwrap().removed.clone()
    }

    /// How many times its containers were listed.
    pub fn listings(&self) -> u32 {
        self.state.lock().unwrap().listings
    }

    /// Its unix socket's path.
    pub fn socket(&self) -> PathBuf {
        self.socket.clone().expect("an engine on a unix socket")
    }

    /// Its local TCP port.
    pub fn port(&self) -> u16 {
        self.port.expect("an engine on a TCP port")
    }

    /// Answer one connection `c`.
    fn answer(&self, c: &mut (impl std::io::Read + std::io::Write)) {
        let mut asked = Vec::new();
        let mut buf = [0u8; 512];
        while !asked.windows(4).any(|w| w == b"\r\n\r\n") {
            match c.read(&mut buf) {
                Ok(0) | Err(_) => return,
                Ok(n) => asked.extend_from_slice(&buf[..n]),
            }
        }
        let line = String::from_utf8_lossy(&asked);
        let mut words = line.split_whitespace();
        let (method, target) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
        let message = |m: &str| serde_json::json!({ "message": m }).to_string();
        let (status, body) = match (method, target.split_once('?')) {
            ("GET", _) if target == "/_ping" => ("200 OK".to_string(), "OK".to_string()),
            ("GET", Some(("/containers/json", "all=true"))) => {
                let mut s = self.state.lock().unwrap();
                s.listings += 1;
                let held = (s.held)();
                let listed: Vec<_> = held
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|c| !s.removed.iter().any(|r| c["Id"] == r.as_str()))
                    .cloned()
                    .collect();
                ("200 OK".into(), serde_json::Value::from(listed).to_string())
            }
            ("DELETE", Some((path, query))) if path.starts_with("/containers/") => {
                let id = &path["/containers/".len()..];
                let mut s = self.state.lock().unwrap();
                if query != "force=true&v=true" {
                    ("400 Bad Request".into(), message(&format!("asked {query}")))
                } else if s.refuse.get(id).is_some_and(|n| *n > 0) {
                    *s.refuse.get_mut(id).unwrap() -= 1;
                    (REFUSED.0.into(), message(REFUSED.1))
                } else {
                    let held = (s.held)();
                    let holds = held.as_array().into_iter().flatten().any(|c| c["Id"] == id)
                        && !s.removed.iter().any(|r| r == id);
                    match holds {
                        true => {
                            s.removed.push(id.to_string());
                            ("204 No Content".into(), String::new())
                        }
                        false => (
                            "404 Not Found".into(),
                            message(&format!("No such container: {id}")),
                        ),
                    }
                }
            }
            _ => ("404 Not Found".into(), message("page not found")),
        };
        if !self.state.lock().unwrap().open {
            let _ = write!(
                c,
                "HTTP/1.0 {status}\r\nApi-Version: 1.47\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            let _ = c.flush();
            return;
        }
        let head = format!("HTTP/1.1 {status}\r\nApi-Version: 1.47\r\n");
        let _ = match status.starts_with("204 ") {
            true => write!(c, "{head}\r\n"),
            false => {
                let chunks: String = body
                    .as_bytes()
                    .chunks(7)
                    .map(|b| format!("{:x}\r\n{}\r\n", b.len(), String::from_utf8_lossy(b)))
                    .collect();
                write!(
                    c,
                    "{head}Content-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n{chunks}0\r\n\r\n"
                )
            }
        };
        let _ = c.flush();
        // Held until the asker closes it.
        while matches!(c.read(&mut buf), Ok(n) if n > 0) {}
    }
}

/// A fake [`Engine`] at `e.sock` in `dir`. Make `dir` as short as the
/// kit's state folder allows: a socket's path is at most 104 bytes on
/// macOS.
pub fn containers_engine(dir: &Path) -> Engine {
    let path = dir.join("e.sock");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let engine = Engine {
        socket: Some(path),
        ..Engine::new()
    };
    let serving = engine.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let Ok(mut c) = conn else { continue };
            serving.answer(&mut c);
        }
    });
    engine
}

/// A fake [`Engine`] on a local TCP port.
pub fn tcp_containers_engine() -> Engine {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let engine = Engine {
        port: Some(listener.local_addr().unwrap().port()),
        ..Engine::new()
    };
    let serving = engine.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let Ok(mut c) = conn else { continue };
            serving.answer(&mut c);
        }
    });
    engine
}

/// A container as the engine lists it: `id`, named `/<id>`, mounting each
/// of `mounts`, publishing each of `ports` on the host, and labelled with
/// each of `labels`.
pub fn container(
    id: &str,
    mounts: &[&Path],
    ports: &[u16],
    labels: &[(&str, &str)],
) -> serde_json::Value {
    serde_json::json!({
        "Id": id,
        "Names": [format!("/{id}")],
        "Image": "fake",
        "Labels": labels.iter().map(|(k, v)| (k.to_string(), serde_json::Value::from(*v))).collect::<serde_json::Map<_, _>>(),
        "Ports": ports.iter().map(|p| serde_json::json!({"IP": "0.0.0.0", "PrivatePort": 80, "PublicPort": p, "Type": "tcp"})).collect::<Vec<_>>(),
        "Mounts": mounts.iter().map(|m| serde_json::json!({"Type": "bind", "Source": m, "Destination": "/mnt", "RW": true})).collect::<Vec<_>>(),
    })
}

/// A moon workspace on `main` (moon 2.6 or later on the path): projects
/// `alpha`, `beta` and `gamma`, each with a `test` task whose inputs are
/// its `value.txt` and `notes.md`. `beta:test` depends on `alpha:test`,
/// both tagged `check-fast`, and `alpha:test` fails unless its `value.txt`
/// holds a line `ok`; `gamma:test` is tagged `check-tools`. moon's cache
/// is ignored. A run of `#check-fast` ([`moon_request`]) runs `alpha:test`
/// and `beta:test`, each passing. It is in the kit's folder `name`.
pub fn moon_workspace(kit: &Kit, name: &str) -> Repo {
    let repo = Repo::new(kit, name);
    repo.write(
        ".moon/workspace.yml",
        "projects:\n  alpha: 'alpha'\n  beta: 'beta'\n  gamma: 'gamma'\n\
         vcs:\n  client: 'git'\n  defaultBranch: 'main'\ntelemetry: false\n",
    );
    repo.write(
        "alpha/moon.yml",
        "tasks:\n  test:\n    command: 'sh test.sh'\n    inputs: ['test.sh', 'value.txt', 'notes.md']\n    tags: [check-fast]\n",
    );
    repo.write(
        "alpha/test.sh",
        "grep -qx ok value.txt || { echo \"alpha: $(cat value.txt)\"; exit 1; }\n",
    );
    repo.write(
        "beta/moon.yml",
        "dependsOn: ['alpha']\ntasks:\n  test:\n    command: 'sh test.sh'\n    inputs: ['test.sh', 'value.txt', 'notes.md', '/alpha/value.txt']\n    deps: ['alpha:test']\n    tags: [check-fast]\n",
    );
    repo.write("beta/test.sh", "grep -qx ok value.txt\n");
    repo.write(
        "gamma/moon.yml",
        "tasks:\n  test:\n    command: 'true'\n    inputs: ['value.txt']\n    tags: [check-tools]\n",
    );
    for p in ["alpha", "beta", "gamma"] {
        repo.write(&format!("{p}/value.txt"), "ok\n");
        repo.write(&format!("{p}/notes.md"), "notes\n");
    }
    repo.write(".gitignore", ".moon/cache/\n");
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "workspace"]);
    repo
}

/// The check profile of the repository whose common directory is
/// `common`, on a host of 8 cores whose bound is 2, holding its runs'
/// parts as the host process holds them
/// ([`sluice::profiles::checks::Checks::with_running`]), each of its
/// programs run through the kit's, its runs supervised by
/// [`kit_sluice`].
pub fn moon_checks(kit: &Kit, common: &Path) -> sluice::profiles::checks::Checks {
    sluice::profiles::checks::Checks::new(
        common,
        kit_sluice(kit),
        sluice::instance::Instance {
            bound: 2,
            reserved: 0,
            processors: 8,
            forge: None,
            signing: None,
            peers: Default::default(),
            systems: None,
            caches: Vec::new(),
            expire_after: sluice_core::EXPIRE_AFTER,
            telemetry: None,
            aws: Default::default(),
            managed: false,
        },
        programs(kit),
    )
    .with_running(common.join("host-running"))
}

/// A run of moon's `required` in the place `name`, `repo`'s worktree at
/// its `HEAD`, of what changed since `since` where it is given, replays
/// allowed, under the open executor, its limit 2 minutes.
pub fn moon_request(
    repo: &Repo,
    name: &str,
    required: &[&str],
    since: Option<&str>,
) -> sluice_seams::RunRequest {
    let tmp = repo.dir().join(".git/sluice/.tmp").join(name);
    std::fs::create_dir_all(&tmp).unwrap();
    sluice_seams::RunRequest {
        place: sluice_seams::Place {
            name: name.into(),
            path: repo.dir().to_path_buf(),
            tmp,
            env: Default::default(),
        },
        revision: sluice_seams::Rev::new(repo.rev("HEAD")),
        required: required.iter().map(|s| s.to_string()).collect(),
        since: since.map(sluice_seams::Rev::new),
        beyond: Vec::new(),
        limit: Some(std::time::Duration::from_secs(120)),
        limits: sluice_seams::Limits::default(),
        tests: sluice_seams::Settings::from([(
            "runner".into(),
            sluice_seams::Setting::Text("moon".into()),
        )]),
        command: None,
        replay: true,
        system: None,
    }
}

/// `request` started by `checks` and waited for to its end: the run's
/// handle and its report. The wait is on the run's lock, which its
/// supervisor holds from before [`start`] returns until it has written
/// how the run ended, so the wait has no pause of its own.
pub fn run_to_its_end(
    checks: &sluice::profiles::checks::Checks,
    request: &sluice_seams::RunRequest,
) -> (sluice_seams::RunHandle, sluice_seams::RunReport) {
    use sluice_seams::Tests as _;
    let run = start(checks, request).unwrap();
    let lock =
        std::fs::File::open(checks.runs().dir(&run.0).join("lock")).expect("the supervisor's lock");
    lock.lock()
        .expect("the run's lock, once its supervisor let it go");
    drop(lock);
    match checks.progress(&run).unwrap() {
        sluice_seams::Progress::Finished(report) => (run, report),
        other => panic!("the run let go of its lock unfinished: {other:?}"),
    }
}

/// A fake [`Engine`] over TLS on a local TCP port, taking a connection
/// only from a client whose certificate its own CA signed (design D5). The
/// CA's certificate, and a client certificate and key it signed, are
/// written to `dir` as `ca.pem`, `cert.pem` and `key.pem`, as
/// `DOCKER_CERT_PATH` holds them.
pub fn tls_containers_engine(dir: &Path) -> Engine {
    use std::sync::Arc;

    use rcgen::{
        BasicConstraints, CertificateParams, CertifiedIssuer, ExtendedKeyUsagePurpose, IsCa,
        KeyPair, KeyUsagePurpose,
    };
    use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};

    let mut ca = CertificateParams::new(Vec::<String>::new()).unwrap();
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    let ca = CertifiedIssuer::self_signed(ca, KeyPair::generate().unwrap()).unwrap();
    let signed = |names: Vec<String>, usage| {
        let key = KeyPair::generate().unwrap();
        let mut params = CertificateParams::new(names).unwrap();
        params.extended_key_usages = vec![usage];
        (params.signed_by(&key, &ca).unwrap(), key)
    };
    let (server, server_key) = signed(
        vec!["127.0.0.1".into(), "localhost".into()],
        ExtendedKeyUsagePurpose::ServerAuth,
    );
    let (client, client_key) = signed(Vec::new(), ExtendedKeyUsagePurpose::ClientAuth);
    std::fs::write(dir.join("ca.pem"), ca.pem()).unwrap();
    std::fs::write(dir.join("cert.pem"), client.pem()).unwrap();
    std::fs::write(dir.join("key.pem"), client_key.serialize_pem()).unwrap();

    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut roots = rustls::RootCertStore::empty();
    roots.add(ca.der().clone()).unwrap();
    let verifier = rustls::server::WebPkiClientVerifier::builder_with_provider(
        Arc::new(roots),
        provider.clone(),
    )
    .build()
    .unwrap();
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(server_key.serialize_der()));
    let config = Arc::new(
        rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_client_cert_verifier(verifier)
            .with_single_cert(vec![server.der().clone()], key)
            .unwrap(),
    );
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let engine = Engine {
        port: Some(listener.local_addr().unwrap().port()),
        ..Engine::new()
    };
    let serving = engine.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let Ok(tcp) = conn else { continue };
            let Ok(tls) = rustls::ServerConnection::new(config.clone()) else {
                continue;
            };
            let mut c = rustls::StreamOwned::new(tls, tcp);
            serving.answer(&mut c);
            c.conn.send_close_notify();
            let _ = std::io::Write::flush(&mut c);
        }
    });
    engine
}
