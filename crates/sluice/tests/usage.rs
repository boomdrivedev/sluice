//! What a command line reads as, refused or not, and what help says, read
//! in the test's own process as the binary reads it with `Cli::try_parse`.
//! The binary's exits for help, the version and a line it cannot read are
//! the end-to-end set's (`end_to_end::forge::the_command_line_is_read_before_anything_runs`).

use clap::error::ErrorKind;
use clap::Parser as _;
use sluice::Cli;

/// The command line `args`, after `sluice`, as sluice reads it.
fn parsed(args: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied()))
}

/// What sluice says of `args`, a line it cannot read: clap's error, which
/// the binary prints on stderr and exits USAGE for.
fn refused(args: &[&str]) -> String {
    match parsed(args) {
        Ok(_) => panic!("{args:?} read"),
        Err(e) => {
            assert!(
                !matches!(e.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion),
                "{args:?}: {e}"
            );
            e.to_string()
        }
    }
}

#[test]
fn an_unknown_command_is_refused() {
    assert!(refused(&["sumbit", "main"]).contains("sumbit"));
}

#[test]
fn a_missing_argument_is_refused() {
    refused(&["submit"]);
}

/// A subject with a forecast or a status is a command line sluice cannot
/// read, saying so.
#[test]
fn a_subject_with_check_or_status_is_refused() {
    for flag in ["--check", "--status"] {
        let err = refused(&["submit", "main", "--subject", "x", flag]);
        assert!(err.contains("--subject"), "{err}");
    }
}

/// A drive with a forecast or a status, which make no submission, is a
/// command line sluice cannot read, saying so.
#[test]
fn a_drive_with_check_or_status_is_refused() {
    for flag in ["--check", "--status"] {
        let err = refused(&["submit", "main", "--drive", "d1", flag]);
        assert!(err.contains("--drive"), "{err}");
    }
}

/// The help `args` ask for, as the binary prints it.
fn help(args: &[&str]) -> String {
    match parsed(args) {
        Err(e) if e.kind() == ErrorKind::DisplayHelp => e.to_string(),
        Err(e) => panic!("{args:?}: {e}"),
        Ok(_) => panic!("{args:?} asked for no help"),
    }
}

/// The preview command's help names the drive the preview belongs to.
#[test]
fn preview_help_names_its_drive() {
    let text = help(&["preview", "--help"]);
    assert!(text.contains("--drive <ID>"), "{text}");
    assert!(text.contains("The drive the preview belongs to"), "{text}");
}

#[test]
fn submit_help_lists_the_exits_and_not_the_telemetry_flags() {
    let text = help(&["submit", "--help"]);
    for exit in [
        "0    landed, whatever failed after the landing (said on stderr)",
        "1    failed",
        "2    a conflict",
        "3    sluice itself failed",
        "4    withdrawn",
        "64   a command line",
        "130  stopped",
    ] {
        assert!(text.contains(exit), "{exit:?} in {text}");
    }
    assert!(text.contains("--drive <ID>"), "{text}");
    assert!(
        text.contains("The drive the submission's work belongs to"),
        "{text}"
    );
    assert!(!text.contains("--otel"), "{text}");
}

/// `wait`'s help lists its exits, still waiting among them, and a timeout
/// it cannot read is a usage error.
#[test]
fn wait_help_lists_the_exits_and_a_bad_timeout_is_refused() {
    let text = help(&["wait", "--help"]);
    for exit in [
        "0    landed, whatever failed after the landing (said on stderr)",
        "1    failed",
        "2    a conflict",
        "4    withdrawn",
        "5    still waiting",
        "130  stopped",
        "--timeout 9m --json",
    ] {
        assert!(text.contains(exit), "{exit:?} in {text}");
    }
    assert!(refused(&["wait", "3", "--timeout", "soon"]).contains("--timeout"));
}

/// Accepting a held branch's revision is a `sluice branch` command,
/// with an example.
#[test]
fn branch_accept_help_has_an_example() {
    let text = help(&["branch", "accept", "--help"]);
    assert!(text.contains("<BRANCH> <REVISION>"), "{text}");
    assert!(text.contains("$ sluice branch accept "), "{text}");
    assert!(help(&["branch", "--help"]).contains("accept"));
}

#[test]
fn only_the_root_help_names_the_telemetry_flags() {
    let text = help(&["--help"]);
    for flag in [
        "--otel ",
        "--otel-service-name",
        "--otel-logs ",
        "--otel-logs-limit",
    ] {
        assert!(text.contains(flag), "{flag:?} in {text}");
    }
}

/// The root help names OpenTelemetry's own settings, which turn telemetry,
/// or one signal of it, off.
#[test]
fn the_root_help_names_opentelemetrys_off_switches() {
    let text = help(&["--help"]);
    for setting in [
        "OTEL_SDK_DISABLED=true",
        "OTEL_TRACES_EXPORTER",
        "OTEL_METRICS_EXPORTER",
        "OTEL_LOGS_EXPORTER",
    ] {
        assert!(text.contains(setting), "{setting:?} in {text}");
    }
}

/// The root help names the host's own settings, where telemetry is set up,
/// and the file that holds them
/// (`sluices-telemetry-is-the-hosts-own-setting`).
#[test]
fn the_root_help_names_the_hosts_telemetry_table() {
    let text = help(&["--help"]);
    for words in ["[telemetry]", "~/.config/sluice/config.toml"] {
        assert!(text.contains(words), "{words:?} in {text}");
    }
}

/// A command still takes the telemetry flags the root help names: the line
/// reads, never refused as one with a flag it cannot read.
#[test]
fn a_command_still_takes_the_telemetry_flags() {
    parsed(&["submit", "main", "--check", "--otel-logs", "tail"]).expect("read");
}

/// A command chooses of telemetry only what its flags give it, each `None`
/// where it was given none, so the host's `[telemetry]` holds
/// (`sluices-telemetry-is-the-hosts-own-setting`); each flag is read from
/// its `SLUICE_OTEL*` variable where the line gives none, and `SLUICE_OTEL`
/// takes each word `--otel=` takes. What a run gets while telemetry is off
/// is `telemetry::tests::a_run_gets_nothing_while_telemetry_is_off`.
#[test]
fn the_telemetry_flags_and_variables_choose_for_the_command_alone() {
    use clap::CommandFactory as _;
    use sluice::telemetry::{Choices, Logs};
    let choices = |args: &[&str]| {
        let mut line = vec!["step", "bolt/telemetry"];
        line.extend(args);
        parsed(&line).unwrap().choices()
    };
    // Read with none of the variables set, as `support::isolated` gives a
    // command none of the host's; cargo-nextest runs each test in a
    // process of its own.
    for name in [
        "SLUICE_OTEL",
        "SLUICE_OTEL_SERVICE_NAME",
        "SLUICE_OTEL_LOGS",
        "SLUICE_OTEL_LOGS_LIMIT",
    ] {
        std::env::remove_var(name);
    }
    assert_eq!(choices(&[]), Choices::default());
    assert_eq!(
        choices(&[
            "--otel",
            "--otel-service-name",
            "ci-sluice",
            "--otel-logs",
            "tail",
            "--otel-logs-limit",
            "100",
        ]),
        Choices {
            otel: Some(true),
            service: Some("ci-sluice".into()),
            logs: Some(Logs::Tail),
            logs_limit: Some(100),
        }
    );
    assert_eq!(choices(&["--otel-logs", "off"]).logs, Some(Logs::Off));
    for (word, on) in [
        ("1", true),
        ("true", true),
        ("yes", true),
        ("on", true),
        ("0", false),
        ("false", false),
        ("no", false),
        ("off", false),
    ] {
        let flag = format!("--otel={word}");
        assert_eq!(choices(&[flag.as_str()]).otel, Some(on), "{flag}");
    }
    let command = Cli::command();
    let variable = |id: &str| {
        command
            .get_arguments()
            .find(|a| a.get_id() == id)
            .and_then(|a| a.get_env())
            .map(|v| v.to_string_lossy().into_owned())
    };
    for (id, name) in [
        ("otel", "SLUICE_OTEL"),
        ("otel_service_name", "SLUICE_OTEL_SERVICE_NAME"),
        ("otel_logs", "SLUICE_OTEL_LOGS"),
        ("otel_logs_limit", "SLUICE_OTEL_LOGS_LIMIT"),
    ] {
        assert_eq!(variable(id).as_deref(), Some(name), "{id}");
    }
}
