//! The environment sluice's host process starts with: the host's own, never
//! its starting command's place. It keeps what a run keeps of the
//! environment it is started from, the locale, where the user keeps their
//! settings and state, the agent the user's keys are in, where telemetry
//! and the container engine are, sluice's own settings, and what sets where
//! git's configuration comes from and whether it may prompt. It keeps
//! nothing else: no variable that names a repository, worktree, index or
//! object store, no multiplexer session's, no mark of a run, and none of
//! what the check profile names as a development shell's own. A run is
//! equipped from its repository's policy.

use std::ffi::{OsStr, OsString};

use crate::profiles::checks::{run_keeps, SHELL_ONLY};

/// Kept by their whole name, beside what a run keeps.
const NAMED: [&str; 5] = [
    "SSH_AUTH_SOCK",
    "GIT_CONFIG_GLOBAL",
    "GIT_CONFIG_NOSYSTEM",
    "GIT_TERMINAL_PROMPT",
    "GCM_INTERACTIVE",
];

/// Kept by the start of their names.
const PREFIXED: [&str; 4] = ["XDG_", "OTEL_", "DOCKER_", "SLUICE_"];

/// The command's own agent, which names the session it runs in.
const AGENT: &str = "SLUICE_AGENT";

/// Whether `name` marks what a run started, a preview's among them: the
/// release of the run's place ends each process that carries it. The host
/// process is no run's, whoever starts it.
fn is_a_mark(name: &OsStr) -> bool {
    crate::runs::left::MARKS.iter().any(|mark| name == *mark)
}

/// Start this process afresh in place without the mark of a run, where it is
/// the host process, `sluice host` or `sluice daemon`, and a process of a
/// run started it. Its environment as it started is what a release
/// reads, so the mark goes only with its image. Called first in `main`,
/// before anything is taken out of the environment or any thread starts.
/// Where the start fails it is said, and nothing this process starts
/// carries the mark.
pub fn leave_the_run() {
    let marked = std::env::vars_os().any(|(name, _)| is_a_mark(&name));
    if !marked || !is_a_host(std::env::args_os().skip(1)) {
        return;
    }
    let failed = match std::env::current_exe() {
        Ok(program) => {
            let mut command = std::process::Command::new(program);
            command
                .args(std::env::args_os().skip(1))
                .env_clear()
                .envs(std::env::vars_os().filter(|(name, _)| !is_a_mark(name)));
            crate::hand_over::replace(&command)
        }
        Err(e) => e.into(),
    };
    eprintln!("sluice: warning: the host process keeps the mark of a run: {failed:#}");
    for mark in crate::runs::left::MARKS {
        std::env::remove_var(mark);
    }
}

/// The options that sluice takes before a command, each with its value in the
/// argument after it. Any other takes none, or takes it after a `=`.
const VALUED: [&str; 4] = [
    "--worktree",
    "--otel-service-name",
    "--otel-logs",
    "--otel-logs-limit",
];

/// Whether sluice's `arguments`, its program's name not among them, run it as
/// the host process: the first that is no option, nor an option's value, is
/// `host` or `daemon`.
pub(crate) fn is_a_host(arguments: impl IntoIterator<Item = impl AsRef<OsStr>>) -> bool {
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        let argument = argument.as_ref();
        if VALUED.iter().any(|option| argument == *option) {
            arguments.next();
        } else if !argument.as_encoded_bytes().starts_with(b"-") {
            return argument == "host" || argument == "daemon";
        }
    }
    false
}

/// Of `vars`, the starting command's environment, what the host process
/// starts with, in their order.
pub fn kept(vars: impl IntoIterator<Item = (OsString, OsString)>) -> Vec<(OsString, OsString)> {
    vars.into_iter()
        .filter(|(k, v)| {
            k.to_str()
                .is_some_and(|k| keeps(k) && !(v.is_empty() && names_a_folder(k)))
        })
        .collect()
}

/// Whether `name` says where a service's folders are. git's hook gives one
/// that the service does not have as an empty one
/// ([`crate::protect::Service`]), which is none.
fn names_a_folder(name: &str) -> bool {
    crate::protect::FOLDERS.contains(&name) || name == crate::credentials::STATE_VAR
}

/// Whether the host process keeps `name` of its starter's environment.
fn keeps(name: &str) -> bool {
    if name == AGENT
        || is_a_mark(OsStr::new(name))
        || SHELL_ONLY.iter().any(|p| name.starts_with(p)) && !run_keeps(name)
    {
        return false;
    }
    run_keeps(name) || NAMED.contains(&name) || PREFIXED.iter().any(|p| name.starts_with(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(vars: &[(&str, &str)]) -> Vec<String> {
        kept(
            vars.iter()
                .map(|(k, v)| (OsString::from(k), OsString::from(v))),
        )
        .into_iter()
        .map(|(k, _)| k.into_string().unwrap())
        .collect()
    }

    /// Nothing of the command that started it: its repository, worktree,
    /// index and object store, its multiplexer's session, its development
    /// shell, its agent and the mark of its run.
    #[test]
    fn the_host_process_keeps_none_of_its_starters_place() {
        let mut started_from: Vec<(String, &str)> = [
            ("GIT_DIR", "/work/repo/.git"),
            ("GIT_WORK_TREE", "/work/repo"),
            ("GIT_INDEX_FILE", "/work/repo/.git/index"),
            ("GIT_COMMON_DIR", "/work/repo/.git"),
            ("GIT_OBJECT_DIRECTORY", "/work/repo/.git/objects"),
            ("GIT_ALTERNATE_OBJECT_DIRECTORIES", "/elsewhere"),
            ("GIT_PREFIX", "src/"),
            ("TMUX", "/tmp/tmux-501/default,1,0"),
            ("TMUX_PANE", "%1"),
            ("SLUICE_AGENT", "agent-1"),
            ("SLUICE_PREVIEW", "one"),
            ("SLUICE_RUN_ID", "one"),
            ("PWD", "/work/repo"),
            ("OLDPWD", "/work"),
            ("GIT_ASKPASS", "/bin/askpass"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        // A multiplexer's pane's session, as the driver profile names it.
        for pane in crate::profiles::session_variables() {
            started_from.push((pane.to_string(), "p-1"));
        }
        // What the check profile names as a development shell's own.
        for shell in SHELL_ONLY {
            started_from.push((format!("{shell}ROOT"), "/work/repo"));
        }
        let vars: Vec<(&str, &str)> = started_from.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        assert_eq!(of(&vars), Vec::<String>::new());
    }

    /// The host process is told whatever options stand before its command, and
    /// each option of sluice's that takes a value apart is one of [`VALUED`].
    #[test]
    fn the_host_process_is_told_behind_its_options() {
        for (arguments, host) in [
            (&["host"][..], true),
            (&["daemon", "--otel"], true),
            (&["--otel", "daemon"], true),
            (&["--otel=false", "host"], true),
            (&["--otel-logs", "off", "daemon"], true),
            (&["--otel-logs-limit=1", "daemon"], true),
            (&["--otel-service-name", "host", "status"], false),
            (&["--otel", "status", "host"], false),
            (&["supervise", "host"], false),
            (&["--otel-logs"], false),
            (&[], false),
        ] {
            assert_eq!(is_a_host(arguments), host, "{arguments:?}");
        }
        use clap::CommandFactory as _;
        for option in crate::Cli::command().get_arguments() {
            let valued = option.get_action().takes_values() && !option.is_require_equals_set();
            if let Some(long) = option.get_long() {
                let named = VALUED.contains(&format!("--{long}").as_str());
                assert_eq!(named, valued, "--{long}");
            }
        }
    }

    /// A folder that git's hook gives as empty is none to the host process that
    /// the hook starts.
    #[test]
    fn the_host_process_keeps_no_empty_folder() {
        let started_from = [
            ("HOME", "/Users/u"),
            ("XDG_STATE_HOME", ""),
            ("XDG_CONFIG_HOME", "/Users/u/.config"),
            ("SLUICE_USER_SCRATCH", ""),
            ("SLUICE_RUN_STATE", ""),
        ];
        assert_eq!(of(&started_from), vec!["HOME", "XDG_CONFIG_HOME"]);
    }

    /// No caller's trace context, so a round the host process runs nests
    /// under no command that started it.
    #[test]
    fn the_host_process_keeps_no_caller_s_trace_context() {
        let started_from = [
            (
                "TRACEPARENT",
                "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
            ),
            ("TRACESTATE", "agent=a1"),
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:4318"),
        ];
        assert_eq!(of(&started_from), vec!["OTEL_EXPORTER_OTLP_ENDPOINT"]);
    }

    /// The host's own: what a run keeps, the locale, the user's settings
    /// and state, the agent of their keys, telemetry, the container engine,
    /// sluice's settings and git's configuration.
    #[test]
    fn the_host_process_keeps_the_hosts_own() {
        let host = [
            ("PATH", "/usr/bin:/bin"),
            ("HOME", "/Users/u"),
            ("USER", "u"),
            ("LOGNAME", "u"),
            ("SHELL", "/bin/zsh"),
            ("TMPDIR", "/var/folders/x"),
            ("LANG", "en_US.UTF-8"),
            ("TERM", "xterm"),
            ("LC_ALL", "C"),
            ("XDG_STATE_HOME", "/Users/u/.local/state"),
            ("XDG_CONFIG_HOME", "/Users/u/.config"),
            ("SSH_AUTH_SOCK", "/tmp/agent.sock"),
            ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:4318"),
            ("DOCKER_HOST", "unix:///var/run/docker.sock"),
            ("SLUICE_ROUND_SLEEP", "record"),
            ("SLUICE_USER_SCRATCH", "/tmp/s"),
            ("GIT_CONFIG_GLOBAL", "/dev/null"),
            ("GIT_CONFIG_NOSYSTEM", "1"),
            ("GIT_TERMINAL_PROMPT", "0"),
            ("GCM_INTERACTIVE", "never"),
        ];
        let names: Vec<&str> = host.iter().map(|(k, _)| *k).collect();
        assert_eq!(of(&host), names);
        // What a run keeps of the environment it starts from, the tool
        // homes on `PATH` among it, is kept whatever the shell names.
        for (k, _) in std::env::vars().filter(|(k, _)| run_keeps(k)) {
            assert_eq!(of(&[(k.as_str(), "x")]), std::slice::from_ref(&k));
        }
    }
}
