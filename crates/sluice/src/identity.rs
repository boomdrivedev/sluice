//! sluice's own identity on a forge (C.4 pushed refs: the forge's rules,
//! which only sluice's identity bypasses). A profile of the forge gives
//! credentials for a remote; the pushed refs profile hands them to its own
//! git calls through `sluice credential`, a helper named on that call's
//! command line and given the secret in that call's environment alone.
//! Nothing is written to a git config, so an agent's git never finds the
//! helper and never holds the secret.
//!
//! sluice speaks git's credential-helper protocol from the other end too:
//! a host may name in `[forge] credential` a command that gives the app's
//! token, which sluice asks as git asks a helper, [`CredentialCommand`]
//! (134, C.8; record 0108). The client names no forge and no tool, so any
//! host's secrets manager can stand behind it (rules core.1, core.26). The
//! words a command's failure gives, its standard error, go through the
//! scrub first, every shape it knows of a secret and no variable's value,
//! so no reader of the failure finds a token in them (record 0108 as
//! amended 2026-11-10; rule core.28).

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use nix::fcntl::{fcntl, FcntlArg, OFlag};
use weir_bounded::{output_kept, span, Ended, Halt};

/// What git is given to authenticate one call.
pub struct Credentials {
    pub username: String,
    pub password: String,
    /// What they are, never the secret: whose, for what, and how old, for
    /// a report of the remote's refusing them.
    pub about: String,
}

/// An identity sluice has on a forge.
pub trait Identity {
    /// What it is called, for `sluice status`.
    fn name(&self) -> String;

    /// The URL sluice's git reaches `remote_url` by as this identity;
    /// `None` when the remote is on no forge it has an identity on.
    fn url(&self, remote_url: &str) -> Option<String>;

    /// Credentials for `url`, one [`Identity::url`] gave.
    fn credentials(&self, url: &str) -> Result<Credentials>;

    /// Credentials for `url` in place of those whose password the remote
    /// `refused`, never those: ones another call got since, or ones made
    /// afresh.
    fn renew(&self, url: &str, refused: &str) -> Result<Credentials>;

    /// The author and committer a commit pushed as this identity to `url`,
    /// one [`Identity::url`] gave, names: the identity's own account where
    /// the forge links commits to one. A failure is the commit's, which is
    /// then not written, under this name or sluice's (record 0019 as
    /// amended 2026-11-18; rule core.43).
    fn author(&self, url: &str) -> Result<Author>;
}

/// Who a commit sluice writes names as its author and committer (record
/// 0019 as amended 2026-11-18; rule core.43).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Author {
    pub name: String,
    pub email: String,
}

impl Author {
    /// `sluice <sluice@localhost>`: a combination's on every host, and
    /// every commit's that no identity pushes.
    pub fn sluice() -> Author {
        Author {
            name: "sluice".into(),
            email: "sluice@localhost".into(),
        }
    }
}

impl std::fmt::Display for Author {
    /// `name <email>`, as git writes an author.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} <{}>", self.name, self.email)
    }
}

/// The forge's answer refusing an identity credentials for a remote: a
/// read that needed them is a read of the remote refused, in the forge's
/// words (133; rule core.28).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Withheld {
    /// The forge's words: what was asked of it and its answer, whole.
    pub said: String,
    /// sluice's own words on what to do, where it knows; never the
    /// forge's.
    pub note: Option<String>,
}

impl std::fmt::Display for Withheld {
    /// The forge's words, then the note on the next line.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.said)?;
        if let Some(note) = &self.note {
            write!(f, "\n{note}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Withheld {}

/// The [`Withheld`] `e` is, or that caused it.
pub fn withheld(e: &anyhow::Error) -> Option<&Withheld> {
    e.chain().find_map(|c| c.downcast_ref::<Withheld>())
}

/// The variables a git call of sluice's is given its credentials in, read
/// by the helper that call runs.
pub const USERNAME_VAR: &str = "SLUICE_CREDENTIAL_USERNAME";
pub const PASSWORD_VAR: &str = "SLUICE_CREDENTIAL_PASSWORD";

/// The variable naming the file a git call of sluice's made for its
/// helper to mark once it gives git the credentials: git asks a helper
/// only when the remote asks for credentials, and sends one of its own
/// configuration's without asking, so a call the remote refused is told
/// as refusing sluice's credentials only where git asked for them (record
/// 0019 as amended 2026-11-18). The file holds no secret.
pub const ASKED_VAR: &str = "SLUICE_CREDENTIAL_ASKED";

/// `sluice credential <operation>`, git's credential helper protocol: a
/// `get` answers with the credentials in its environment, when it has
/// any, and marks the file [`ASKED_VAR`] names, which it opens and never
/// makes; `store` and `erase` keep and remove nothing. What git sends is
/// read to its end either way.
pub fn helper(operation: &str, input: &mut dyn BufRead, out: &mut dyn Write) -> Result<()> {
    let mut line = String::new();
    while input.read_line(&mut line)? > 0 && line.trim_end() != "" {
        line.clear();
    }
    if operation != "get" {
        return Ok(());
    }
    if let (Ok(username), Ok(password)) = (std::env::var(USERNAME_VAR), std::env::var(PASSWORD_VAR))
    {
        if let Some(asked) = std::env::var_os(ASKED_VAR) {
            std::fs::OpenOptions::new()
                .append(true)
                .open(&asked)
                .and_then(|mut f| f.write_all(b"get\n"))
                .map_err(|e| {
                    anyhow!(
                        "marking {} as asked: {e}",
                        std::path::Path::new(&asked).display()
                    )
                })?;
        }
        write!(out, "username={username}\npassword={password}\n")?;
    }
    Ok(())
}

/// How long a credential command has to answer before it is stopped: as
/// long as a try of any call to a remote has (record 0108).
pub const COMMAND_LIMIT: Duration = crate::retry::TRY_FOR;

/// The most of a command's standard output, and of its standard error,
/// that is read; what it writes past it is passed over. Standard error cut
/// there is given to its last whole line, so a token cut at the limit,
/// too short for its shape, leaves none of itself (record 0108 as amended
/// 2026-11-10).
const OUTPUT_LIMIT: u64 = 64 * 1024;

/// What a credential command is asked for, in git's words: the protocol,
/// the host and the path of the repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub protocol: String,
    pub host: String,
    pub path: String,
}

/// What a credential command gave: the token, and its end where it gave
/// one (`password_expiry_utc`).
pub struct Given {
    pub password: String,
    pub ends: Option<DateTime<Utc>>,
}

/// A command the host names that gives a credential, asked as git asks a
/// credential helper (`gitcredentials(7)`, `git-credential(1)`): run with
/// its arguments and then the operation, with no shell, in a process group
/// of its own, what is asked written on its standard input (record 0108).
/// A command a test's `CredentialCommand::answered_by` makes is answered
/// by what it is given in place of a program.
#[derive(Clone)]
pub struct CredentialCommand {
    program: PathBuf,
    args: Vec<String>,
    limit: Duration,
    #[cfg(any(test, feature = "test-util"))]
    answers: Option<std::sync::Arc<dyn CredentialRun>>,
}

/// What answers a credential command in place of its program: the
/// operation and what is asked on its standard input in, how the command
/// ended and what it printed out.
#[cfg(any(test, feature = "test-util"))]
pub trait CredentialRun: Send + Sync {
    fn run(&self, operation: &str, input: &str) -> std::io::Result<Ended>;
}

impl std::fmt::Debug for CredentialCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("CredentialCommand");
        d.field("program", &self.program)
            .field("args", &self.args)
            .field("limit", &self.limit);
        #[cfg(any(test, feature = "test-util"))]
        d.field("answered", &self.answers.is_some());
        d.finish()
    }
}

/// Two commands are one where they run one program with one set of
/// arguments to one limit, and are answered by one thing.
impl PartialEq for CredentialCommand {
    fn eq(&self, other: &Self) -> bool {
        self.program == other.program
            && self.args == other.args
            && self.limit == other.limit
            && self.answered_alike(other)
    }
}

impl Eq for CredentialCommand {}

impl std::fmt::Display for CredentialCommand {
    /// The program and its arguments, space-separated.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.program.display())?;
        for a in &self.args {
            write!(f, " {a}")?;
        }
        Ok(())
    }
}

impl CredentialCommand {
    /// The command `program` with `args`, given [`COMMAND_LIMIT`] to answer.
    pub fn new(program: impl Into<PathBuf>, args: Vec<String>) -> CredentialCommand {
        CredentialCommand {
            program: program.into(),
            args,
            limit: COMMAND_LIMIT,
            #[cfg(any(test, feature = "test-util"))]
            answers: None,
        }
    }

    /// Whether `self` and `other` are answered by one thing: by their
    /// programs, or by one answer a test gave both.
    #[cfg(any(test, feature = "test-util"))]
    fn answered_alike(&self, other: &CredentialCommand) -> bool {
        match (&self.answers, &other.answers) {
            (None, None) => true,
            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// Whether `self` and `other` are answered by one thing: their
    /// programs, in a build that holds no test's answers.
    #[cfg(not(any(test, feature = "test-util")))]
    fn answered_alike(&self, _: &CredentialCommand) -> bool {
        true
    }

    /// The command named `program`, answered by `answers` in place of a
    /// program that runs.
    #[cfg(any(test, feature = "test-util"))]
    pub fn answered_by(
        program: impl Into<PathBuf>,
        answers: std::sync::Arc<dyn CredentialRun>,
    ) -> CredentialCommand {
        CredentialCommand {
            answers: Some(answers),
            ..CredentialCommand::new(program, Vec::new())
        }
    }

    /// `self`, given `limit` to answer instead: a test's.
    pub fn limited(mut self, limit: Duration) -> CredentialCommand {
        self.limit = limit;
        self
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The credential for what is `asked`: the command run with `get`, its
    /// `password` and `password_expiry_utc` read from its standard output,
    /// every other key passed over as git passes it over. A command that
    /// exits non-zero, prints no `password` or gives nothing within its
    /// limit fails, its failure naming the command and giving its standard
    /// error, never its standard output, which may hold a token; at the
    /// limit its process group is asked to end and then killed
    /// ([`weir_bounded::output_kept`]), so a child it started ends with
    /// it. The standard error is given as the scrub leaves
    /// it, every string shaped as a secret it knows replaced by
    /// `[redacted]` before any failure is made, so the failure, and every
    /// report, log line, kept state and status made from it, holds no token
    /// (record 0108 as amended 2026-11-10).
    pub fn get(&self, asked: &Asked) -> Result<Given> {
        let input = format!(
            "protocol={}\nhost={}\npath={}\n\n",
            asked.protocol, asked.host, asked.path
        );
        let Ended {
            status,
            stopped,
            stdout: out,
            stderr: err,
            stderr_cut,
            ..
        } = self.run("get", &input, OUTPUT_LIMIT)?;
        let text = String::from_utf8_lossy(&err);
        let text = if stderr_cut {
            text.rfind('\n').map_or("", |end| &text[..end])
        } else {
            &text
        };
        let words = crate::scrub::Scrub::shapes().scrub(text.trim());
        let failed = |what: String| {
            let mut e = format!("[forge] credential {self} {what}");
            if !words.is_empty() {
                e.push_str(&format!(": {words}"));
            }
            anyhow!(e)
        };
        if stopped.is_some() {
            return Err(failed(format!(
                "gave nothing in {} and was stopped",
                span(self.limit)
            )));
        }
        // A halt never set runs the command, so it ran and has an exit.
        let Some(status) = status else {
            return Err(failed("ran no process".into()));
        };
        if !status.success() {
            use std::os::unix::process::ExitStatusExt;
            let how = match (status.code(), status.signal()) {
                (Some(code), _) => format!("exited {code}"),
                (None, Some(signal)) => format!("was ended by signal {signal}"),
                (None, None) => format!("ended {status}"),
            };
            return Err(failed(how));
        }
        let (mut password, mut ends) = (None, None);
        for line in String::from_utf8_lossy(&out).lines() {
            if line.is_empty() {
                break;
            }
            match line.split_once('=') {
                Some(("password", v)) => password = Some(v.to_string()),
                Some(("password_expiry_utc", v)) => ends = Some(v.to_string()),
                _ => {}
            }
        }
        let Some(password) = password.filter(|p| !p.is_empty()) else {
            return Err(failed("gave no password".into()));
        };
        let ends = ends.and_then(|v| {
            let end = v
                .trim()
                .parse::<i64>()
                .ok()
                .and_then(|s| DateTime::from_timestamp(s, 0));
            if end.is_none() {
                static TOLD: std::sync::Once = std::sync::Once::new();
                TOLD.call_once(|| {
                    tracing::warn!(
                        "[forge] credential {self} gave a password_expiry_utc that is no time in \
                         seconds since the epoch, {v:?}: its token is held as one given with no end"
                    )
                });
            }
            end
        });
        Ok(Given { password, ends })
    }

    /// Tell the command that `password`, given for what is `asked`, was
    /// refused: run with `erase`, as git runs a helper, its exit and output
    /// not read, as git reads none. A command that cannot be started is
    /// logged, and nothing more.
    pub fn erase(&self, asked: &Asked, username: &str, password: &str) {
        let input = format!(
            "protocol={}\nhost={}\npath={}\nusername={username}\npassword={password}\n\n",
            asked.protocol, asked.host, asked.path
        );
        if let Err(e) = self.run("erase", &input, 0) {
            tracing::warn!("{e:#}");
        }
    }

    /// The process the command is started as for `operation`, as git
    /// starts a credential helper: its program with no shell, its
    /// arguments, then the operation.
    fn command(&self, operation: &str) -> std::process::Command {
        let mut command = crate::workers::command(&self.program, "credential");
        command.args(&self.args).arg(operation);
        command
    }

    /// The command run for `operation` to its limit, in a process group of
    /// its own, `input` on its standard input and the first `kept` bytes of
    /// its standard output and error kept (record 0109 as amended
    /// 2026-11-11). Its input is written whole into a pipe before it
    /// starts, so a command that reads none of it, or ends first, holds
    /// nothing up, and a token it carries touches no file. Started again
    /// for a moment while the system calls the program busy, as it does
    /// while another process still holds it open for writing.
    fn run(&self, operation: &str, input: &str, kept: u64) -> Result<Ended> {
        let failed =
            |e: std::io::Error| anyhow!("[forge] credential {self} could not be started: {e}");
        #[cfg(any(test, feature = "test-util"))]
        if let Some(answers) = &self.answers {
            return answers.run(operation, input).map_err(failed);
        }
        let mut tries = 0;
        loop {
            let (asked, mut asking) = std::io::pipe().map_err(failed)?;
            // What is asked is a few short lines, which a pipe holds whole
            // with no reader. Its write never waits: what the pipe cannot
            // hold fails here, before anything is started.
            fcntl(&asking, FcntlArg::F_SETFL(OFlag::O_NONBLOCK))
                .map_err(std::io::Error::from)
                .and_then(|_| asking.write_all(input.as_bytes()))
                .map_err(failed)?;
            drop(asking);
            let ran = output_kept(
                self.command(operation).stdin(Stdio::from(asked)),
                self.limit,
                kept,
                &Halt::default(),
            );
            match ran {
                Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 20 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => return Err(failed(e)),
                Ok(ended) => return Ok(ended),
            }
        }
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    fn asked() -> Asked {
        Asked {
            protocol: "https".into(),
            host: "github.com".into(),
            path: "o/r".into(),
        }
    }

    /// A command's answer, given in place of a program that runs, and each
    /// operation it was asked with what was asked.
    struct Answer {
        status: Option<i32>,
        stopped: bool,
        stdout: &'static str,
        stderr: String,
        stderr_cut: bool,
        asked: std::sync::Mutex<Vec<(String, String)>>,
    }

    impl Answer {
        fn exits(code: i32, stdout: &'static str, stderr: &str) -> Answer {
            Answer {
                status: Some(code),
                stopped: false,
                stdout,
                stderr: stderr.into(),
                stderr_cut: false,
                asked: Default::default(),
            }
        }
    }

    impl CredentialRun for Answer {
        fn run(&self, operation: &str, input: &str) -> std::io::Result<Ended> {
            use std::os::unix::process::ExitStatusExt as _;
            self.asked
                .lock()
                .unwrap()
                .push((operation.into(), input.into()));
            Ok(Ended {
                status: self
                    .status
                    .map(|c| std::process::ExitStatus::from_raw(c << 8)),
                stopped: self.stopped.then_some(weir_bounded::Stopped::AtLimit),
                stdout: self.stdout.as_bytes().to_vec(),
                stderr: self.stderr.as_bytes().to_vec(),
                stdout_cut: false,
                stderr_cut: self.stderr_cut,
            })
        }
    }

    /// What the command answering with `answer` fails with for a `get`.
    fn failure(answer: Answer) -> String {
        let command = CredentialCommand::answered_by("/opt/helper", std::sync::Arc::new(answer));
        format!("{:#}", command.get(&asked()).err().unwrap())
    }

    /// The forge-identity spec's "The command refuses", "The command prints
    /// no password" and "The command hangs" (record 0108): each fails,
    /// naming the command and what it said, and never what it printed on
    /// its output, which may hold a token.
    #[test]
    fn a_credential_command_that_gives_no_token_says_why() {
        let e = failure(Answer::exits(
            1,
            "password=tok-1\n",
            "no drive on this host serves o/r\n",
        ));
        assert!(
            e.starts_with("[forge] credential /opt/helper exited 1"),
            "{e}"
        );
        assert!(e.contains("no drive on this host serves o/r"), "{e}");
        assert!(!e.contains("tok-1"), "{e}");
        let e = failure(Answer::exits(0, "username=x-access-token\n", ""));
        assert!(
            e.starts_with("[forge] credential /opt/helper gave no password"),
            "{e}"
        );
        let hangs = Answer {
            status: None,
            stopped: true,
            ..Answer::exits(0, "", "")
        };
        let command = CredentialCommand::answered_by("/opt/helper", std::sync::Arc::new(hangs))
            .limited(Duration::from_millis(300));
        let e = format!("{:#}", command.get(&asked()).err().unwrap());
        assert!(e.contains("gave nothing in 300ms and was stopped"), "{e}");
    }

    /// The forge-identity spec's "The command's words hold a token" and "A
    /// command that prints no password names a token" (record 0108 as
    /// amended 2026-11-10): a token in what the command said is scrubbed
    /// from its failure.
    #[test]
    fn a_credential_commands_words_carry_no_token() {
        let e = failure(Answer::exits(
            1,
            "",
            "the cached ghs_0123456789abcdefghijABCDEFGHIJ012345 was refused\n",
        ));
        assert!(e.contains("exited 1"), "{e}");
        assert!(e.contains("the cached [redacted] was refused"), "{e}");
        assert!(!e.contains("0123456789abcdefghij"), "{e}");
        let e = failure(Answer::exits(
            0,
            "username=x-access-token\n",
            "github_pat_0123456789abcdefghij_ABCDEFGHIJ\n",
        ));
        assert!(e.contains("gave no password"), "{e}");
        assert!(!e.contains("0123456789abcdefghij"), "{e}");
    }

    /// The forge-identity spec's "A token across the limit" (record 0108 as
    /// amended 2026-11-10): what the command said, cut at its limit, ends
    /// at its last whole line, so a token the cut split is no part of it.
    #[test]
    fn a_credential_commands_words_cut_at_their_limit_end_at_a_whole_line() {
        let cut = Answer {
            stderr: format!("{}\nghs_0123456789a", "x".repeat(65520)),
            stderr_cut: true,
            ..Answer::exits(1, "", "")
        };
        let e = failure(cut);
        let tail = crate::scrub::end(&e, 200);
        assert!(e.contains("exited 1"), "{tail}");
        assert!(e.contains(&"x".repeat(65520)), "{tail}");
        assert!(!e.contains("ghs_"), "{tail}");
    }

    /// `erase` tells the command the refused token as git tells a helper,
    /// its exit not read (record 0108).
    #[test]
    fn erase_tells_the_command_the_refused_token() {
        let answer = std::sync::Arc::new(Answer::exits(1, "", ""));
        CredentialCommand::answered_by("/opt/helper", answer.clone()).erase(
            &asked(),
            "x-access-token",
            "tok-1",
        );
        assert_eq!(
            *answer.asked.lock().unwrap(),
            [(
                "erase".to_string(),
                "protocol=https\nhost=github.com\npath=o/r\nusername=x-access-token\npassword=tok-1\n\n"
                    .to_string()
            )]
        );
    }

    /// The forge-identity spec's "The command asked as a credential helper"
    /// (record 0108): `get` writes what is asked on the command's standard
    /// input as git writes it to a helper, and reads the password and its
    /// end from what the command printed, passing every other key over;
    /// the command is started as git starts a helper, its program with no
    /// shell, its arguments, then the operation. That a real program so
    /// started is asked so is the end-to-end set's
    /// (`end_to_end::forge::tools::sluice_forge_check_starts_the_hosts_credential_command`).
    #[test]
    fn a_credential_command_is_asked_as_git_asks_a_helper() {
        let answer = std::sync::Arc::new(Answer::exits(
            0,
            "username=x-access-token\npassword=tok-1\npassword_expiry_utc=1790000000\nquit=0\n",
            "",
        ));
        let command = CredentialCommand::answered_by("/opt/helper", answer.clone());
        let given = command.get(&asked()).unwrap();
        assert_eq!(given.password, "tok-1");
        assert_eq!(given.ends, DateTime::from_timestamp(1_790_000_000, 0));
        assert_eq!(
            *answer.asked.lock().unwrap(),
            [(
                "get".to_string(),
                "protocol=https\nhost=github.com\npath=o/r\n\n".to_string()
            )]
        );
        let command = CredentialCommand::new("/opt/helper", vec!["--app".into(), "sluice".into()]);
        assert_eq!(command.to_string(), "/opt/helper --app sluice");
        let started = command.command("get");
        assert_eq!(started.get_program(), "/opt/helper");
        assert_eq!(
            started.get_args().collect::<Vec<_>>(),
            ["--app", "sluice", "get"]
        );
    }
}
