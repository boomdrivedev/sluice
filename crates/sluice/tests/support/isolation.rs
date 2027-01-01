//! What keeps each git and each sluice that a test runs out of reach of
//! the user's: their settings, their scratch folder, their git
//! configuration and their credentials, all of them the kit's.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;

use weir_resident::kit::Kit;

/// The folder standing for the user's scratch directory for every sluice
/// a test starts and every place seam a test builds beside one: `u` in
/// the kit's state folder, shared by the test's sluices as a host's
/// processes share the user's directory, and made by sluice, as a folder
/// closed to everyone else.
pub fn user_scratch(kit: &Kit) -> PathBuf {
    std::fs::canonicalize(kit.state())
        .expect("the kit's state folder, resolved")
        .join("u")
}

/// herdr's variables, which every pane it runs sets.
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

/// Out of reach of whatever runs git under `c`, sluice included: the user's
/// and the system's git config, so their credential helpers, and every
/// prompt and askpass program, and fenced to the remotes the test makes
/// ([`fenced_git`]). No test may reach the user's credentials or
/// ask anyone anything. A sluice run under `c` skips the retry policy's
/// pauses, which the fakes count tries through, and is in no herdr pane, so
/// it records none and pushes into none. It is started under no caller's
/// trace context, so a suite run under `sluice exec` while it sends traces
/// nests none of its sluices in its own trace or keeps it on their records.
/// It reads none of the host's settings, `~/.config/sluice/config.toml`,
/// but those a test gives it by an `XDG_CONFIG_HOME` of its own: a host
/// whose service manager keeps `sluice daemon` (`[daemon] managed`) would
/// otherwise have its commands start no host process. A host process it
/// starts holds no run, since the gate's own sandbox lets it start none
/// ([`sluice::credentials::TESTS_HOLD_NONE_VAR`]). Its user's scratch
/// directory and its git config are the kit's.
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
        .env(sluice::credentials::TESTS_HOLD_NONE_VAR, "1")
        .env(
            sluice::instance::TESTS_ACCOUNT_HOME_VAR,
            super::kit::account_home(),
        )
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env_remove("GIT_ASKPASS")
        .env_remove("SSH_ASKPASS");
    fenced_git(c, kit)
}

/// The git that `c` runs, and every git it runs in turn, given the kit's
/// global git configuration ([`test_git_config`]) and none of the system's,
/// with no list of protocols in its environment to stand in for the
/// fence's: it reaches only the remotes the test makes
/// (`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).
pub fn fenced_git<'a>(c: &'a mut Command, kit: &Kit) -> &'a mut Command {
    for (k, v) in fenced_git_env(kit) {
        match v {
            Some(v) => c.env(k, v),
            None => c.env_remove(k),
        };
    }
    c
}

/// [`fenced_git`]'s variables, each set or, with no value, removed: for a
/// process given its whole environment.
pub fn fenced_git_env(kit: &Kit) -> [(&'static str, Option<OsString>); 3] {
    [
        ("GIT_CONFIG_GLOBAL", Some(test_git_config(kit).into())),
        ("GIT_CONFIG_NOSYSTEM", Some("1".into())),
        ("GIT_ALLOW_PROTOCOL", None),
    ]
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
///
/// It holds the fence of each test's git, tests/git-fence.gitconfig, as
/// tests/git-fence.sh writes it for a shell test, with the kit's state
/// folder, as given and resolved, rewritten to itself: a git a test runs
/// reaches the repositories in the kit's folder and the servers the test
/// starts on the loopback, and fails at once on any other remote
/// (`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).
pub fn test_git_config(kit: &Kit) -> PathBuf {
    let path = kit.state().join("gitconfig");
    let mut text = String::from(
        "[maintenance]\n\tauto = false\n[gc]\n\tauto = 0\n[receive]\n\tautogc = false\n\
         [user]\n\tname = test\n\temail = test@localhost\n",
    );
    text.push_str(include_str!("../../../../tests/git-fence.gitconfig"));
    let resolved = std::fs::canonicalize(kit.state()).expect("the kit's state folder, resolved");
    for at in [kit.state(), resolved.as_path()] {
        let at = at.display();
        text.push_str(&format!(
            "[url \"{at}/\"]\n\tinsteadOf = {at}/\n[url \"file://{at}/\"]\n\tinsteadOf = file://{at}/\n"
        ));
    }
    let text = text.as_str();
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
        let tmp = path.with_extension(format!("{:?}.tmp", std::thread::current().id()));
        std::fs::write(&tmp, text).expect("the tests' git configuration");
        std::fs::rename(&tmp, &path).expect("the tests' git configuration");
    }
    path
}
