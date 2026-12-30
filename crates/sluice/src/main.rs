use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use clap::Parser;
use sluice::hand_over::HandOver;
use sluice::host_settings::{HostSettings, Look};
use sluice::instance::{Instance, AFRESH};
use sluice::profiles::Bound;
use sluice::retry::Policy;
use sluice::telemetry::{Caller, Settings, Telemetry};
use sluice::{run, Cli, Command, Driven, Following, Pause, Skipped, Sleep};
use sluice_core::{Clock, SystemClock};

fn main() {
    // A host process that a process of a run starts, a preview's server or an
    // agent's command, is none of the run's, and the release of its place
    // ends none of it.
    sluice::host_process::environment::leave_the_run();
    // What a `sluice run` this process started afresh from handed it, read
    // first, before any thread or child starts, and taken out of the
    // environment so no child inherits it.
    let handed = HandOver::take().unwrap_or_else(|e| {
        eprintln!("sluice: {e:#}");
        std::process::exit(3);
    });
    // What a `sluice daemon` this process started afresh from in place
    // handed it, its start lock and its socket, or what a host process that
    // hands over to it handed it, each variable taken out of the
    // environment beside the hand-over's, so no child inherits it.
    let carried = sluice::host_process::take_carried();
    raise_open_files();
    // The run as it started, which a `sluice run` starts afresh as: its
    // environment before telemetry takes anything out of it, its
    // executable through every link, and its command line.
    let started = Started {
        env: std::env::vars_os().collect(),
        program: std::env::current_exe()
            .and_then(std::fs::canonicalize)
            .map_err(|e| format!("the executable this sluice run started as: {e}")),
        args: std::env::args_os().skip(1).collect(),
    };
    let cli = Cli::try_parse().unwrap_or_else(|e| {
        // Help and the version exit 0; anything sluice cannot read exits
        // USAGE, not clap's 2, which is a conflict's.
        let code = if e.exit_code() == 0 { 0 } else { sluice::USAGE };
        let _ = e.print();
        std::process::exit(code);
    });
    // The trace context the command was started under, read once from the
    // environment it started with, which names only where its span nests
    // (`a-command-nests-its-span-under-its-callers-trace-context`).
    let cli = Cli {
        caller: Caller::read(started.env.iter().map(|(k, v)| (k, v))),
        ..cli
    };
    let json = cli.json();
    // A supervisor needs no repository: its run directory says everything.
    if let Some(Command::Supervise { dir }) = &cli.command {
        if let Err(e) = sluice::runs::supervise(dir) {
            eprintln!("sluice supervise: {e:#}");
            std::process::exit(3);
        }
        return;
    }
    // `sluice host --stop` asks the host process of this state folder to
    // end, and returns once it has exited.
    if let Some(Command::Host { stop: true }) = &cli.command {
        match sluice::host_process::client::Client::host().and_then(|c| c.stop()) {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                eprintln!("sluice host --stop: {e:#}");
                std::process::exit(3);
            }
        }
    }
    // The host process needs no repository: it holds every repository its
    // index names.
    if let Some(Command::Host { .. } | Command::Daemon) = &cli.command {
        // A host process keeps no descriptor that its starter's caller
        // left open (`nothing-detached@f807c7f5fcea`).
        sluice::host_process::close_inherited();
        // On Linux under a unit that delegates it a cgroup, each run it
        // starts gets a cgroup of its own, so a memory kill ends that run
        // alone. One that could not ready it says why, and its runs share
        // its cgroup.
        if let Err(e) = sluice::cgroups::prepare() {
            eprintln!("sluice: no run gets a cgroup of its own: {e:#}");
        }
    }
    // The processes that start runs: `sluice host`, and a pool's job. One on
    // a computer that cannot keep its credentials from a run says so here,
    // once, and starts none.
    let starts_runs = match &cli.command {
        Some(Command::Host { .. } | Command::Daemon) => true,
        // A machine made for the one run holds no credential of anyone.
        Some(Command::Job { command }) => !command.own_machine(),
        _ => false,
    };
    if starts_runs {
        if let Err(e) = sluice::credentials::prepare() {
            eprintln!("sluice: {e:#}");
        }
    }
    if let Some(Command::Host { .. }) = &cli.command {
        match sluice::host_process::run(cli.choices(), carried) {
            Ok(code) => std::process::exit(code),
            Err(e) => {
                eprintln!("sluice host: {e:#}");
                std::process::exit(3);
            }
        }
    }
    // `sluice daemon` is the host process kept running, and needs no
    // repository either.
    if let Some(Command::Daemon) = &cli.command {
        match sluice::host_process::daemon(cli.choices(), carried) {
            Ok(code) => std::process::exit(code),
            Err(e) => {
                eprintln!("sluice daemon: {e:#}");
                std::process::exit(3);
            }
        }
    }
    drop(carried);
    // `sluice hand-over` needs no repository: it asks the host process.
    if let Some(Command::HandOver) = &cli.command {
        let asked = sluice::host_process::client::Client::host().and_then(|c| c.hand_over_here());
        match asked {
            Ok(Some((before, after))) => {
                let ran = before.program.map_or_else(
                    || format!("sluice {}", before.version),
                    |p| p.display().to_string(),
                );
                let now = after.program.map_or_else(
                    || format!("sluice {}", after.version),
                    |p| p.display().to_string(),
                );
                println!(
                    "sluice: the host process {}, which ran {ran}, started afresh as {now}",
                    after.pid
                );
            }
            Ok(None) => {}
            Err(e) => {
                eprintln!("sluice hand-over: {e:#}");
                std::process::exit(3);
            }
        }
        return;
    }
    // `sluice drain` and `sluice undrain` need no repository either: they
    // are of the host.
    if let Some(code) = sluice::asks::host(&cli, &mut std::io::stdout(), &mut std::io::stderr()) {
        std::process::exit(code);
    }
    // git's credential helper needs no repository: what it gives is in
    // its environment.
    if let Some(Command::Credential { operation }) = &cli.command {
        let mut out = std::io::stdout();
        if let Err(e) = sluice::identity::helper(operation, &mut std::io::stdin().lock(), &mut out)
        {
            eprintln!("sluice credential: {e:#}");
            std::process::exit(3);
        }
        return;
    }
    // Every ref update in every worktree runs the hook: decide nothing
    // unless git asks for the decision. Whatever the hook decides, it
    // reads the whole transaction first: git runs it with SIGPIPE
    // ignored, so a writer that met the pipe closed, the shim's `printf`
    // among them, would say so on the caller's terminal. It asks `sluice
    // host`, and binds no repository (`the-git-hook-asks-sluice-host`). No
    // command puts the hook back: `sluice host` does, for each request.
    if let Some(Command::Hook { name, state }) = &cli.command {
        std::process::exit(sluice::protect::hook(
            name,
            state,
            &mut std::io::stdin().lock(),
            sluice::protect::ask,
        ));
    }
    // A read, a change, a watch, a wait or a session's command is asked of
    // sluice's host process, and binds no repository
    // (`clients-never-fetch-or-start-a-tool`).
    if let Some(code) = sluice::asks::run(&cli, &mut std::io::stdout(), &mut std::io::stderr()) {
        std::process::exit(code);
    }
    let retry = Arc::new(retry(&cli));
    // Each program this command runs, as std's `Command` runs it, in the
    // command's own process group, with no record in sluice's state folder.
    let programs = sluice::programs::Programs::of_command();
    // A build of a pool on CodeBuild makes the repository that it opens, and
    // one that runs checks loses the variables of its pool here, before any
    // thread of sluice's runs.
    let build = match (&cli.command, &programs) {
        (Some(Command::Job { command }), Ok(programs)) => {
            sluice::job::codebuild::Build::begin(command, &retry, programs)
        }
        _ => Ok(None),
    };
    let build = match build {
        Ok(build) => build,
        Err(e) => {
            eprintln!("sluice: {e:#}");
            sluice::asks::tell_json(json, &e);
            std::process::exit(3);
        }
    };
    // The host's own settings, read once: telemetry starts from them before
    // the bound opens on them and before the interrupt handler is set, so
    // no thread of sluice's runs while telemetry takes the caller's OTLP
    // variables out. A `sluice run` holds them with the sign of their file,
    // to take a change up between its passes; one started afresh holds the
    // settings it was handed, under no sign, so its first look reads the
    // file once.
    let (read, handed) = match (&cli.command, handed) {
        (Some(Command::Run { .. }), Some(doc)) => (
            HostSettings::read_handed(&doc.settings)
                .map(|settings| (settings.held().clone(), Some(settings))),
            Some(doc),
        ),
        (Some(Command::Run { .. }), None) => (
            HostSettings::read().map(|settings| (settings.held().clone(), Some(settings))),
            None,
        ),
        _ => (Instance::read().map(|instance| (instance, None)), None),
    };
    let (instance, held) = match read {
        Ok(read) => read,
        Err(e) => {
            eprintln!("sluice: {e:#}");
            sluice::asks::tell_json(json, &e);
            std::process::exit(3);
        }
    };
    // A pool's run job on a machine made for its one run says so, and
    // holds the policy's sandbox by the machine.
    let instance = sluice::job::bound_instance(cli.command.as_ref(), instance);
    let settings = Settings::choose(
        cli.choices(),
        instance.telemetry.as_ref(),
        &sluice::profiles::checks::hostname(),
        std::env::vars(),
    );
    // Telemetry that cannot start is reported and left off.
    let telemetry = if settings.send {
        match Telemetry::start(&settings) {
            Ok(t) => Some(t),
            Err(e) => {
                eprintln!("sluice: warning: telemetry off: {e:#}");
                None
            }
        }
    } else {
        None
    };
    // A kept `sluice run` follows sluice's host process on a subscription,
    // and binds no repository.
    if let (Some(Command::Run { rounds }), Some(settings)) = (&cli.command, held) {
        let code = keep(&cli, *rounds, settings, started, handed, telemetry.as_ref());
        finish(telemetry);
        std::process::exit(code);
    }
    // A pool's job alone opens a repository in its own process: its
    // machine runs no `sluice host`. Every other command was asked of
    // `sluice host` above.
    if !matches!(cli.command, Some(Command::Job { .. })) {
        let e = anyhow::anyhow!(
            "`{}` is asked of sluice's host process, and opens no repository itself",
            cli.words()
        );
        eprintln!("sluice: {e:#}");
        sluice::asks::tell_json(json, &e);
        finish(telemetry);
        std::process::exit(3);
    }
    let dir = match &build {
        Some(build) => Ok(build.repository().to_path_buf()),
        None => repository_dir(),
    };
    let opened = dir.and_then(|dir| {
        let program = std::env::current_exe()?;
        let programs = programs.as_ref().map_err(|e| anyhow::anyhow!("{e:#}"))?;
        let bound = Bound::open_with(&dir, program, instance, retry.clone(), programs)?;
        // A pool's job is its runner's one work, and holds its run's room in
        // its own process, of no host's bound.
        let common = bound.branch.common_dir()?;
        Ok(Bound {
            tests: bound
                .tests
                .with_running(common.join("sluice-job").join("running")),
            ..bound
        })
    });
    let bound = match opened {
        Ok(opened) => opened,
        Err(e) => {
            eprintln!("sluice: {e:#}");
            sluice::asks::tell_json(json, &e);
            finish(telemetry);
            std::process::exit(3);
        }
    };
    let job_run = matches!(
        cli.command,
        Some(sluice::Command::Job {
            command: sluice::JobCommand::Run { .. }
        })
    );
    if let Err(e) = sluice::stop_on_interrupt().and_then(|()| match job_run {
        true => sluice::stop_on_terminate(),
        false => Ok(()),
    }) {
        eprintln!("sluice: {e:#}");
        sluice::asks::tell_json(json, &e);
        finish(telemetry);
        std::process::exit(3);
    }
    // The tick a reader names in its document is the pause it takes.
    let every = sluice::tick(cli.command.as_ref());
    let mut out = std::io::stdout();
    let skipped = Skipped::new(every);
    let (clock, pause): (&dyn Clock, &dyn Pause) =
        match std::env::var(sluice::asks::ROUND_SLEEP_VAR).as_deref() {
            Ok("record") => (&skipped, &skipped),
            _ => (&SystemClock, &Sleep(every)),
        };
    let ran = match &build {
        Some(build) => build.run(bound.seams(), &bound, &retry, clock, pause, &mut out),
        None => run(
            cli,
            bound.seams(),
            &bound,
            &bound.branch,
            &*bound.pulls,
            clock,
            pause,
            &mut out,
        ),
    };
    let code = match ran {
        Ok(code) => code,
        Err(e) => {
            sluice::telemetry::error(&format!("sluice: {e:#}"));
            sluice::asks::tell_json(json, &e);
            3
        }
    };
    finish(telemetry);
    std::process::exit(code);
}

/// Raise this process's soft limit on open files to its hard limit, as
/// far as the system lets one process open (macOS's
/// `kern.maxfilesperproc`), before sluice reads or starts anything, so a
/// supervisor's low default, launchd's 256 among them, holds neither
/// sluice nor the runs it starts, which inherit the raised limit
/// (`every-sluice-process-raises-its-open-files-limit`). A soft limit
/// already at its hard limit is left as it is. Where the system refuses,
/// sluice goes on under the limit it was given and says so.
fn raise_open_files() {
    if let Err(e) = rlimit::increase_nofile_limit(u64::MAX) {
        eprintln!("sluice: warning: the limit on open files stays as sluice was started with: {e}");
    }
}

/// Send what telemetry holds, where it started.
fn finish(telemetry: Option<Telemetry>) {
    if let Some(t) = telemetry {
        t.finish();
    }
}

/// What a `sluice run` keeps to bind its repository afresh: the folder it
/// opened it from, the executable that supervises its check runs, the
/// host's settings it holds with their file's sign, and the retry policy
/// its calls to a remote run under; and, to start itself afresh, the run
/// as it started and what it was handed where it started afresh itself.
struct Kept {
    dir: PathBuf,
    settings: HostSettings,
    started: Started,
    handed: Option<HandOver>,
}

/// A kept `sluice run` of the folder it runs in: its exit. It goes through
/// no `run`, and is one span in its caller's trace all the same
/// (`a-command-nests-its-span-under-its-callers-trace-context`).
fn keep(
    cli: &Cli,
    rounds: Option<usize>,
    settings: HostSettings,
    started: Started,
    handed: Option<HandOver>,
    telemetry: Option<&Telemetry>,
) -> i32 {
    let every = sluice::tick(cli.command.as_ref());
    let skipped = Skipped::new(every);
    let (clock, pause): (&dyn Clock, &dyn Pause) =
        match std::env::var(sluice::asks::ROUND_SLEEP_VAR).as_deref() {
            Ok("record") => (&skipped, &skipped),
            _ => (&SystemClock, &Sleep(every)),
        };
    let mut out = std::io::stdout();
    let ran = sluice::stop_on_interrupt()
        .and_then(|()| Ok(std::env::current_dir()?))
        .and_then(|dir| {
            let kept = Kept {
                dir,
                settings,
                started,
                handed,
            };
            sluice::telemetry::command(cli.caller.as_ref(), &cli.words(), || {
                keep_running(kept, rounds, telemetry, clock, pause, &mut out)
            })
        });
    match ran {
        Ok(code) => code,
        Err(e) => {
            sluice::telemetry::error(&format!("sluice: {e:#}"));
            3
        }
    }
}

/// The run as it started, which it starts afresh as: its environment
/// before telemetry took the caller's OTLP variables out of it, the
/// executable it started as resolved through every link, or why that
/// could not be read, and its arguments.
struct Started {
    env: Vec<(OsString, OsString)>,
    program: Result<PathBuf, String>,
    args: Vec<OsString>,
}

/// A kept `sluice run`, a follower of sluice's host process, one pass at a
/// time, looking at the host's settings between two passes. It holds
/// nothing its settings decide but its own telemetry: a change that moves
/// `[telemetry]` it takes up by starting itself afresh, carrying the passes
/// it followed and what it said, once the new settings bind; any other
/// change is nothing for it to take up. A file gone, unreadable or refused
/// leaves it on what it holds, said once.
fn keep_running(
    mut kept: Kept,
    rounds: Option<usize>,
    telemetry: Option<&Telemetry>,
    clock: &dyn Clock,
    pause: &dyn Pause,
    out: &mut dyn Write,
) -> anyhow::Result<i32> {
    let file = kept
        .settings
        .path()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let mut following = match kept.handed.take() {
        Some(doc) => {
            eprintln!(
                "sluice: took up the host's settings in {file}: {} changed, in this sluice run \
                 started afresh",
                doc.tables.join(", ")
            );
            Following::handed(rounds, &doc)
        }
        None => {
            let mut following = Following::new(rounds);
            following.start()?;
            following
        }
    };
    // A subscription of its folder as `run`, on the host process's socket,
    // with no binding.
    let process = sluice::host_process::Socketed::default();
    let mut runner =
        sluice::subscriber::Runner::new(&process, None, kept.dir.clone(), following.tick());
    loop {
        if let Driven::Ended(code) = following.next(&mut runner, clock, pause, out)? {
            return Ok(code);
        }
        let refused = |why: &str| {
            sluice::telemetry::warn(&format!(
                "sluice: warning: {file} is refused, so this sluice run keeps the settings it \
                 holds until the file changes: {why}"
            ))
        };
        // A change it takes up only by starting afresh that it could not
        // start afresh for is said once, with the tables, and the run keeps
        // the settings it holds.
        let not_afresh = |tables: &[&str], cause: &str, why: &str| {
            sluice::telemetry::warn(&format!(
                "sluice: warning: {file} changed {}, which this sluice run takes up only by \
                 starting afresh, and {cause}, so it keeps the settings it holds until the file \
                 changes: {why}",
                tables.join(", ")
            ))
        };
        match kept.settings.look() {
            Look::Same => {}
            Look::Refused(why) => refused(&why),
            Look::Changed(instance, text) => {
                let tables = kept.settings.held().changed_tables(&instance);
                if !tables.iter().any(|t| AFRESH.contains(t)) {
                    // Nothing it holds: the host process takes it up.
                    kept.settings.accept(instance);
                    continue;
                }
                if let Some(t) = telemetry {
                    t.flush();
                }
                let _ = out.flush();
                let why = start_afresh(&kept.started, &following, &tables, text);
                not_afresh(&tables, "it could not start afresh", &format!("{why:#}"));
            }
        }
    }
}

/// Start this `sluice run` afresh in its own process, as it `started`,
/// handing it `text`, the settings it read and bound, the `tables` that
/// changed, and the passes `following` followed and what it said. It
/// returns only where the start failed, with why; the run then follows
/// on, holding all it held.
fn start_afresh(
    started: &Started,
    following: &Following,
    tables: &[&str],
    text: String,
) -> anyhow::Error {
    let program = match &started.program {
        Ok(program) => program,
        Err(why) => return anyhow::anyhow!("{why}"),
    };
    let doc = HandOver {
        settings: text,
        tables: tables.iter().map(|t| t.to_string()).collect(),
        passes: following.passes(),
        told: following.told(),
    };
    doc.start(program, &started.args, &started.env)
}

/// The folder the repository is opened from: the one the command runs
/// in, so none takes a folder below a worktree's top for the worktree.
/// `sluice equip`, which equips the worktree holding its folder, runs in
/// sluice's host process, which finds the worktree's top.
fn repository_dir() -> anyhow::Result<PathBuf> {
    Ok(std::env::current_dir()?)
}

/// The retry policy every call to a remote runs under
/// (`every-call-to-a-remote-runs-under-one-retry-policy`): a wait's five
/// minutes, ending at its `--timeout`, for a waiting submit and `sluice
/// wait`, and thirty seconds for anything else. A spent allowance is
/// waited out by a waiting submit and `sluice wait` within their
/// `--timeout`, and by any other command but a round of `sluice run` or
/// `sluice step` and a submit that does not wait, which stop on it at
/// once (the user, 2026-10-28). Tests that run the binary set
/// `SLUICE_RETRY_SLEEP=record` to skip its pauses.
fn retry(cli: &Cli) -> Policy {
    let policy = match &cli.command {
        Some(Command::Wait { timeout, .. }) => Policy::waiting(timeout.map(|t| Instant::now() + t)),
        Some(Command::Submit {
            no_wait: false,
            check: false,
            status: false,
            ..
        }) => Policy::waiting(None),
        Some(Command::Submit { no_wait: true, .. }) => Policy::command().unpaused(),
        Some(Command::Run { .. } | Command::Step { .. }) => Policy::round(),
        _ => Policy::command(),
    };
    policy.recording_where_set()
}
