//! What keeps each git and each sluice that a test runs out of reach of
//! the user's: their settings, their scratch folder, their git
//! configuration and their credentials, all of them the kit's.

use std::path::PathBuf;
use std::process::Command;

use weir_resident::kit::Kit;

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
pub(super) fn settings(kit: &Kit) -> PathBuf {
    let path = kit.state().join("config");
    std::fs::create_dir_all(&path).expect("the kit's settings folder");
    path
}

/// The global git configuration of every git a test runs, sluice's own
/// among them, in the kit's state folder: git's maintenance turned off,
/// and a user named. A push into a test's bare repository otherwise starts
/// `git maintenance run --auto --detach`, which outlives the test; and a
/// git with no user named, writing a ref's log, looks the host's name up
/// for an address, a name lookup that sluice's sandbox refuses. The file
/// holds no credential helper, as `/dev/null` held none. A push to a local
/// repository keeps this variable for the receiving side, where it clears
/// `GIT_CONFIG_COUNT`.
pub fn test_git_config(kit: &Kit) -> PathBuf {
    let path = kit.state().join("gitconfig");
    let text = "[maintenance]\n\tauto = false\n[gc]\n\tauto = 0\n[receive]\n\tautogc = false\n\
                [user]\n\tname = test\n\temail = test@localhost\n";
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
        let tmp = path.with_extension(format!("{:?}.tmp", std::thread::current().id()));
        std::fs::write(&tmp, text).expect("the tests' git configuration");
        std::fs::rename(&tmp, &path).expect("the tests' git configuration");
    }
    path
}
