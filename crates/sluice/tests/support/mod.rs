//! The support of sluice's tests: the end-to-end set's own, and the parts
//! that each other test binary takes. Each binary takes the parts that it
//! uses, in a private module `support` of its own, so the dead-code lint
//! reads each part in each binary that takes it. The end-to-end set takes
//! every part, through this file.
//!
//! Each test that makes a folder, opens a store, reads the time or runs a
//! program runs in the resident's kit, with [`setup`]: its folders are
//! under the kit's state folder, each program that it runs goes through the
//! kit's children, and each `sluice host` that it starts, by itself or
//! through a command, has its stop command given to the kit, which runs it
//! at its end, so that no process the test started outlives it.

pub mod fake_host;
pub mod fake_http;
pub mod folders;
pub mod http;
pub mod isolation;
pub mod kit;

pub use fake_host::*;
pub use folders::*;
pub use isolation::*;
pub use kit::*;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
#[cfg(feature = "tools")]
use std::process::Stdio;
use std::process::{Command, Output};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sluice::programs::Programs;
use weir_resident::children::Call;
#[cfg(feature = "tools")]
use weir_resident::children::Child;
use weir_resident::kit::Kit;

/// The environment of a `sluice` a test starts in the kit: this
/// process's, with its state folder, its settings folder, its temporary
/// folder and its user's short folder under the kit's state folder, so it
/// reaches no host but its own and leaves nothing behind the kit, and its
/// git fenced to the remotes the test makes ([`fenced_git`]).
pub fn host_env(kit: &Kit) -> Vec<(OsString, OsString)> {
    let at = |name: &str| {
        let folder = kit.state().join(name);
        std::fs::create_dir_all(&folder).expect("a folder of the kit's");
        folder.into_os_string()
    };
    let fenced = fenced_git_env(kit);
    let mut env: Vec<_> = std::env::vars_os()
        .filter(|(k, _)| {
            !["XDG_STATE_HOME", "XDG_CONFIG_HOME", "TMPDIR"]
                .iter()
                .any(|v| k == v)
                && k != sluice::profiles::places::USER_SCRATCH_VAR
                && k != sluice::credentials::TESTS_HOLD_NONE_VAR
                && k != sluice::instance::TESTS_ACCOUNT_HOME_VAR
                && !fenced.iter().any(|(v, _)| k == v)
        })
        .collect();
    env.extend(fenced.into_iter().filter_map(|(k, v)| Some((k.into(), v?))));
    env.extend([
        ("XDG_STATE_HOME".into(), at("state")),
        ("XDG_CONFIG_HOME".into(), settings(kit).into_os_string()),
        ("TMPDIR".into(), at("tmp")),
        // Made by sluice, as a folder closed to everyone else.
        (
            sluice::profiles::places::USER_SCRATCH_VAR.into(),
            user_scratch(kit).into_os_string(),
        ),
        (sluice::credentials::TESTS_HOLD_NONE_VAR.into(), "1".into()),
        (
            sluice::instance::TESTS_ACCOUNT_HOME_VAR.into(),
            kit::account_home(),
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
    Call::new("sluice", command, sluice::programs::LONGEST)
}

#[cfg(feature = "tools")]
/// Gives the kit `sluice host --stop` in `env`: the stop command of each
/// `sluice host` that a command of the test starts there, in a session of
/// its own, which the kit runs at its end. The kit keeps a stop command
/// beside the server it starts, and the host is the command's to start, so
/// the server given is `true`, which ends at once. Called from a body on
/// the kit's pool for blocking work.
pub fn stops_host(kit: &Kit, env: &[(OsString, OsString)]) {
    let handle = tokio::runtime::Handle::current();
    let mut none = handle
        .block_on(kit.serve(
            Call::new("true", Command::new("true"), sluice::programs::LONGEST),
            sluice_call(env, &["host", "--stop"]),
        ))
        .expect("the kit keeps the host's stop command");
    handle.block_on(none.wait()).expect("true ends");
}

/// The programs of the kit, for a body on the kit's pool for blocking
/// work: each runs through the kit's children, and a run's supervisor
/// starts through a `Direct` on the kit's state folder, as a pool's job
/// starts it, so that its start waits until it holds its run, and its
/// record is among the records of the kit's children. Each runs its git
/// fenced to the remotes the test makes ([`fenced_git`]): sluice's own
/// calls to a remote, made in the test's process, among them.
pub fn programs(kit: &Kit) -> Programs {
    let children = tokio::runtime::Handle::current().block_on(kit.children());
    Programs::new(
        Arc::new(Fenced {
            run: children,
            kit: kit.clone(),
        }),
        None,
        Arc::new(sluice::runs::DirectSupervisors::new(kit.state())),
    )
}

/// A child call whose every child runs its git fenced to the remotes the
/// test makes ([`fenced_git`]).
struct Fenced<R> {
    run: R,
    kit: Kit,
}

impl<R: weir_resident::children::Run> weir_resident::children::Run for Fenced<R> {
    fn output(
        &self,
        mut call: Call,
        halt: &weir_resident::children::Halt,
    ) -> std::io::Result<weir_resident::children::Ended> {
        fenced_git(call.command_mut(), &self.kit);
        self.run.output(call, halt)
    }
}

#[cfg(feature = "tools")]
/// Programs whose child call starts nothing: each call fails, naming its
/// program, so a read given them shows that it starts no program (the
/// change `sluices-clients-reach-sluice-host-alone`).
pub fn no_programs(kit: &Kit) -> Programs {
    struct Refused;
    impl weir_resident::children::Run for Refused {
        fn output(
            &self,
            call: Call,
            _: &weir_resident::children::Halt,
        ) -> std::io::Result<weir_resident::children::Ended> {
            panic!(
                "the child `{}` ({:?}) was started",
                call.what(),
                call.command().get_program()
            )
        }
    }
    Programs::new(
        Arc::new(Refused),
        None,
        Arc::new(sluice::runs::DirectSupervisors::new(kit.state())),
    )
}

#[cfg(feature = "tools")]
/// `command`, a child that the test calls `what`, started through the
/// kit's children, from a body on the kit's pool for blocking work: the
/// leader of a group of its own, killed whole where it drops, and ended
/// at the kit's end where it still runs. Its git is fenced to the remotes
/// the test makes ([`fenced_git`]).
pub fn started(kit: &Kit, what: &str, mut command: Command) -> Child {
    let handle = tokio::runtime::Handle::current();
    let children = handle.block_on(kit.children());
    fenced_git(&mut command, kit);
    handle
        .block_on(children.start(Call::new(what, command, sluice::programs::LONGEST)))
        .unwrap_or_else(|e| panic!("the child `{what}` did not start: {e}"))
}

#[cfg(feature = "tools")]
/// The end of `child`, a child of the kit's, waited for from a body on
/// the kit's pool for blocking work: its leader's exit, once what is left
/// of its group is killed.
pub fn ended(child: &mut Child) -> std::process::ExitStatus {
    let exit = tokio::runtime::Handle::current()
        .block_on(child.wait())
        .unwrap_or_else(|e| panic!("the child `{}` did not end: {e}", child.what()));
    exit.status
}

#[cfg(feature = "tools")]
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

/// How long a wait of [`Watched`] goes with no report before it looks at
/// its path itself, and how long a new watch waits for the report of its
/// mark.
const LOOK: Duration = Duration::from_secs(1);

/// A watch on the file events of the kit's state folder and of all under
/// it. Each wait looks at its path at each report that comes, and at least
/// once a second with none, so a report that is late or lost delays a wait
/// by a second at most and never holds it. The system's events begin a
/// moment after a watch is set, and macOS's FSEvents tells no change made
/// in that moment, so a new watch writes a mark of its own in the folder
/// and waits up to a second for the mark's report: once it comes, each
/// change after that is told, and where it does not, the waits go on by
/// looking. A wait has no bound on time of its own: the test's limit ends
/// one whose fact never comes.
pub struct Watched {
    _watcher: notify_debouncer_full::notify::RecommendedWatcher,
    events: std::sync::mpsc::Receiver<
        notify_debouncer_full::notify::Result<notify_debouncer_full::notify::Event>,
    >,
}

impl Watched {
    /// A watch of `kit`'s state folder, live where the report of its mark
    /// came within [`LOOK`].
    pub fn new(kit: &Kit) -> Watched {
        let watched = Watched::set(kit);
        let _live = watched.told_of_a_mark(kit.state(), LOOK);
        watched
    }

    /// A watch set on `kit`'s state folder, of which no event has come yet.
    fn set(kit: &Kit) -> Watched {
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
        Watched {
            _watcher: watcher,
            events,
        }
    }

    /// Writes a mark in `folder` and blocks until its report comes, or
    /// `limit` has passed: whether it came.
    fn told_of_a_mark(&self, folder: &Path, limit: Duration) -> bool {
        use std::sync::mpsc::RecvTimeoutError;
        let folder = std::fs::canonicalize(folder).expect("the mark's folder, resolved");
        let mark = tempfile::Builder::new()
            .prefix(".watched")
            .tempfile_in(folder)
            .expect("the watch's mark");
        let since = Instant::now();
        loop {
            let left = limit.saturating_sub(since.elapsed());
            if left.is_zero() {
                return false;
            }
            let event = match self.events.recv_timeout(left) {
                Ok(event) => event,
                Err(RecvTimeoutError::Timeout) => return false,
                Err(e) => panic!("the folder's events: {e}"),
            };
            if event.is_ok_and(|e| e.need_rescan() || e.paths.iter().any(|p| p == mark.path())) {
                return true;
            }
        }
    }

    /// Blocks until `found` holds: looked at first, then at each report,
    /// and [`LOOK`] after the last look where none came.
    fn until_found(&self, found: impl Fn() -> bool) {
        use std::sync::mpsc::RecvTimeoutError;
        while !found() {
            match self.events.recv_timeout(LOOK) {
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(e) => panic!("the folder's events: {e}"),
            }
        }
    }

    /// Blocks until `path`, under the kit's state folder, is there or
    /// gone, as `there` says. A folder not there yet is waited for, never
    /// made: sluice makes the user's short folder closed to everyone else,
    /// and refuses one made otherwise.
    pub fn until(&self, path: &Path, there: bool) {
        self.until_found(|| path.exists() == there);
    }

    #[cfg(feature = "tools")]
    /// Blocks until the file `path`, under the kit's state folder, holds
    /// other than `was`.
    pub fn until_other(&self, path: &Path, was: &str) {
        self.until_found(|| std::fs::read_to_string(path).unwrap_or_default() != was);
    }

    /// Blocks until the file `path`, under the kit's state folder, holds
    /// `words`.
    pub fn until_holds(&self, path: &Path, words: &str) {
        self.until_found(|| {
            std::fs::read_to_string(path)
                .unwrap_or_default()
                .contains(words)
        });
    }
}

/// Blocks until `path`, under `kit`'s state folder, is there or gone, as
/// `there` says, as [`Watched`] waits.
pub fn until_path(kit: &Kit, path: &Path, there: bool) {
    Watched::new(kit).until(path, there);
}

/// Proves that this computer reports changed files, on the watch that
/// [`until_path`] waits on: writes a file in `folder`, and fails the test
/// where no report of it comes within `limit`. It is for a test that is
/// about the reports themselves: one that only waits for a file goes on
/// without them, as [`Watched`] waits, and does not call it.
pub fn reports_changed_files(kit: &Kit, folder: &Path, limit: Duration) {
    assert!(
        Watched::set(kit).told_of_a_mark(folder, limit),
        "this computer lost its reports of changed files, so this is no fault of the change: \
         no report of a file written in {} came within {limit:?}",
        folder.display()
    );
}

/// git, [`isolated`], with every credential helper cleared before any a
/// test gives. A `sluice host` its hook starts passes only when asked, as
/// the ones the tests' commands start do, so a git command of a test
/// moves no queue.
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
/// round's start, refused with [`sluice_seams::AtBound`] where the host
/// has no room.
pub fn start(
    tests: &dyn sluice_seams::Tests,
    request: &sluice_seams::RunRequest,
) -> anyhow::Result<sluice_seams::RunHandle> {
    let part = tests
        .hold(
            sluice_seams::RunKind::Queue,
            "main",
            &sluice_seams::DeclaredCost::EVEN_SHARE,
        )?
        .ok_or(sluice_seams::AtBound)?;
    tests.start(request, part)
}

#[cfg(feature = "tools")]
/// A git that counts its starts: a folder of the kit's holding a
/// `git` script that appends the pid of the process that started it and
/// its arguments, one line per start, to a log, then runs the git found
/// on the path when it was made, by its absolute path. A test puts the
/// folder first on the path of the sluice it starts, and every other
/// isolation stays.
pub struct CountingGit {
    dir: PathBuf,
}

#[cfg(feature = "tools")]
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
        // A push of a submitted head waits as long as `slow-heads` says,
        // where the test wrote it ([`CountingGit::slow_heads`]).
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\nprintf '%s\\t%s\\n' \"$PPID\" \"$*\" >> '{}'\n\
                 case \"$*\" in *refs/sluice/heads/*) [ -f '{slow}' ] && sleep \"$(cat '{slow}')\";; esac\n\
                 exec '{}' \"$@\"\n",
                dir.join("log").display(),
                real.display(),
                slow = dir.join("slow-heads").display(),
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

    /// Each push of a submitted head waits `seconds` from now on, or, with
    /// none, at once again: a submit that sluice host makes slowly, as a
    /// push to a remote is on a loaded host.
    pub fn slow_heads(&self, seconds: Option<u64>) {
        let slow = self.dir.join("slow-heads");
        match seconds {
            Some(s) => std::fs::write(slow, s.to_string()).unwrap(),
            None => std::fs::remove_file(slow).unwrap(),
        }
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

#[cfg(feature = "tools")]
/// A repository on disk whose `main` holds a policy, driven through the
/// binary with the host's config and state its own, folders of the kit's,
/// and git counting its starts. The kit holds the stop command of the
/// `sluice host` that its commands start, which ends the host and its runs
/// at the kit's end.
pub struct OnDisk {
    pub repo: Repo,
    pub git: CountingGit,
    pub config: PathBuf,
    pub state: PathBuf,
    pub sessions: PathBuf,
}

#[cfg(feature = "tools")]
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

#[cfg(feature = "tools")]
/// `sluice daemon`, `like`'s program run in `like`'s folder with what a
/// command of `like`'s environment gives the host process it starts, and
/// kept running until the kit ends, once it answers: a read starts no
/// host process (`a-read-of-sluice-changes-nothing`), so a test that
/// reads with none running starts one first, as a service manager would,
/// on the environment the read's own start had. The kit stops it with
/// `sluice host --stop`.
pub fn daemon_like(kit: &Kit, like: &Command) -> Child {
    let env = env_of(like);
    let dir = like
        .get_current_dir()
        .map_or_else(|| std::env::current_dir().unwrap(), Path::to_path_buf);
    let mut c = Command::new(like.get_program());
    // What a command that starts the host process gives it of its own
    // environment.
    c.current_dir(&dir)
        .env_clear()
        .envs(sluice::host_process::environment::kept(env.clone()))
        .arg("daemon")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let child = tokio::runtime::Handle::current()
        .block_on(kit.serve(
            Call::new("sluice", c, sluice::programs::LONGEST),
            sluice_call(&env, &["host", "--stop"]),
        ))
        .expect("the daemon starts");
    let client =
        sluice::host_process::client::Client::new(Path::new(env!("CARGO_BIN_EXE_sluice")), env)
            .expect("the host process's paths");
    // A host process that ends for being idle may still hold the socket
    // as the daemon starts: the daemon answers once it names itself.
    Watched::new(kit).until_holds(&client.paths().version(), "\"daemon\":true");
    until_path(kit, &client.paths().socket, true);
    client
        .answering()
        .expect("the daemon's socket")
        .expect("the daemon answers");
    child
}

#[cfg(feature = "tools")]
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

#[cfg(feature = "tools")]
/// The service that git's hook asks, of the sluice at `program` in `env`.
pub fn service_of(program: &Path, env: &[(OsString, OsString)]) -> sluice::protect::Service {
    sluice::protect::Service::of(program, |name| {
        let (_, value) = env.iter().find(|(k, _)| k == name)?;
        Some(value.clone())
    })
    .expect("the service's folders")
}

#[cfg(feature = "tools")]
/// sluice's binary copied into `bin`: another sluice, at its own path.
pub fn copied(bin: &Path) -> PathBuf {
    let copy = bin.join("sluice");
    std::fs::copy(env!("CARGO_BIN_EXE_sluice"), &copy).unwrap();
    std::fs::canonicalize(&copy).unwrap()
}

#[cfg(feature = "tools")]
/// A copy of sluice in the kit's folder `name`, with `version` written
/// beside it in `sluice.version`, as the package that installs it would,
/// where one is given.
pub fn packaged(kit: &Kit, name: &str, version: Option<&str>) -> PathBuf {
    let bin = folder(kit, name);
    let copy = copied(&bin);
    if let Some(version) = version {
        std::fs::write(bin.join(sluice::version::FILE), version).unwrap();
    }
    copy
}

#[cfg(feature = "tools")]
impl OnDisk {
    /// The way to this setup's host process, as a command run in `dir` with
    /// this setup's environment reaches it.
    pub fn client(&self, dir: &Path) -> sluice::host_process::client::Client {
        sluice::host_process::client::Client::new(
            Path::new(env!("CARGO_BIN_EXE_sluice")),
            env_of(&self.command(dir)),
        )
        .expect("the host process's paths")
    }

    /// `sluice daemon`, started in `dir` with this setup's environment and
    /// kept running until the kit ends, once it answers: a read starts no
    /// host process (`a-read-of-sluice-changes-nothing`), so a test that
    /// reads with none running starts one first, as a service manager
    /// would. The kit stops it with `sluice host --stop`.
    pub fn daemon(&self, dir: &Path) -> Child {
        daemon_like(self.kit(), &self.command(dir))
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
}

/// A repository with one worktree in a folder of the kit's, built with
/// the git command, each git run through the kit's children.
pub struct Repo {
    dir: PathBuf,
    kit: Kit,
    programs: Programs,
    /// The settings and state folders its git's hook reaches `sluice host`
    /// with, where a setup names them: the hook asks the setup's own
    /// `sluice host` (`the-git-hook-asks-sluice-host`).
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

    #[cfg(feature = "tools")]
    /// From now on, the hook of its git reaches the `sluice host` of the
    /// settings folder `config` and the state folder `state`.
    pub fn with_host(&self, config: &Path, state: &Path) {
        *self.host.lock().unwrap() = Some((config.to_path_buf(), state.to_path_buf()));
    }

    #[cfg(feature = "tools")]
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

    #[cfg(feature = "tools")]
    /// A clone of `remote` in the kit's folder `name`, as another host's
    /// repository.
    pub fn clone_of(kit: &Kit, remote: &Path, name: &str) -> Repo {
        let repo = Repo::at(kit, folder(kit, name));
        repo.git(&["clone", "-q", remote.to_str().unwrap(), "."]);
        no_credentials(&repo.dir().join(".git"), kit, &repo.programs);
        repo
    }

    #[cfg(feature = "tools")]
    /// A bare clone of `remote` made at `bare`, a path under `kit`'s state
    /// folder, with a tracking branch for each of its branches and no
    /// branch of its own, as a runner makes the host's one clone.
    pub fn bare_clone_of(kit: &Kit, remote: &Path, bare: &Path) -> Repo {
        std::fs::create_dir_all(bare).unwrap();
        let repo = Repo::at(kit, bare.to_path_buf());
        repo.git(&["init", "-q", "--bare", "-b", "main"]);
        no_credentials(bare, kit, &repo.programs);
        repo.git(&["remote", "add", "origin", remote.to_str().unwrap()]);
        repo.git(&["fetch", "-q", "origin"]);
        repo
    }

    #[cfg(feature = "tools")]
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
    /// settings and state where [`Repo::with_host`] named them, and else of
    /// the test's own folders in the repository, whose stop command the
    /// test gives the kit (`the-git-hook-asks-sluice-host`).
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

    #[cfg(feature = "tools")]
    /// A branch off `from` with one commit applying `changes` (`None`
    /// deletes, `Some((from, to))` in `renames` renames); returns its head.
    pub fn branch(&self, name: &str, from: &str, changes: &[(&str, Option<&str>)]) -> String {
        self.branch_with(name, from, changes, &[])
    }

    #[cfg(feature = "tools")]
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

#[cfg(feature = "tools")]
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

#[cfg(feature = "tools")]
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

#[cfg(feature = "tools")]
/// A fake container engine on a local TCP port, answering a `GET /_ping`
/// with `status` and anything else with a 404: its port.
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

/// A fake container engine: `GET /_ping` answers `200`;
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

#[cfg(feature = "tools")]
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
            memory: 16 << 30,
            forge: None,
            signing: None,
            peers: Default::default(),
            systems: None,
            caches: Vec::new(),
            expire_after: sluice_core::EXPIRE_AFTER,
            telemetry: None,
            managed: false,
            clones: Default::default(),
            early_check: None,
            aws: None,
            credentials: Default::default(),
            machine: sluice::instance::Machine::Shared,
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
        always: Vec::new(),
        beyond: Vec::new(),
        limit: Some(std::time::Duration::from_secs(120)),
        limits: sluice_seams::Limits::default(),
        tests: sluice_seams::Settings::from([(
            "runner".into(),
            sluice_seams::Setting::Text("moon".into()),
        )]),
        command: None,
        replay: true,
        listing: None,
        system: None,
        signed: false,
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

/// A stand-in of macOS's `/bin/bash`, bash 3.2, as `folder/bash`: it
/// answers its version, 3.2.57, and, run as sluice runs a bash to source a
/// toolchain, `-c 'source "$0" >&2; exec "$@"' <script> <command>…`, it
/// reads a script that holds bash 4's `;&` no further than the syntax
/// error there, as bash 3.2 does, then runs the command.
pub fn old_bash(folder: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::create_dir_all(folder).unwrap();
    let bash = folder.join("bash");
    std::fs::write(
        &bash,
        "#!/bin/sh\n\
         if [ \"$1\" = --version ]; then\n  \
           echo 'GNU bash, version 3.2.57(1)-release (arm64-apple-darwin25)'\n  exit 0\nfi\n\
         [ \"$1\" = -c ] || exit 2\nscript=$3\nshift 3\n\
         if grep -q ';&' \"$script\"; then\n  \
           echo \"$script: line 1: syntax error near unexpected token \\`;&'\" >&2\n\
         else\n  . \"$script\" >&2\nfi\nexec \"$@\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&bash, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A fake [`Engine`] over TLS on a local TCP port, taking a connection only
/// from a client whose certificate its own CA signed. The CA's certificate,
/// and a client certificate and key it signed, are written to `dir` as
/// `ca.pem`, `cert.pem` and `key.pem`, as `DOCKER_CERT_PATH` holds them.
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
