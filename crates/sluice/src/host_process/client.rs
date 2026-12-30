//! How a command reaches sluice's host process: it connects to the socket and
//! says `hello` with its version. Where nothing answers and the host's settings
//! say `[daemon] managed`, the host's service manager keeps `sluice daemon`,
//! and the command starts nothing and fails at once
//! (`the-service-manager-starts-each-resident@d0e66e466414`). Otherwise it
//! takes `host/start.lock`, tries once more, and starts the process through
//! process-wrap in a session of its own, working in `/`, reading nothing, its
//! output in `host/log` and the previous process's kept as `log.1`, with the
//! host's own environment. It waits up to ten seconds for it to answer, and
//! otherwise fails naming the log. Ten commands at once take the start lock in
//! turn: the first starts the process, and the others find it answering. A
//! command newer than the process that answers has it hand over once; an older
//! one uses the process as it is. The process that hands over starts afresh in
//! place as the command's own executable, and the command uses the image
//! started afresh. A host process of an older sluice can end instead, and the
//! command then starts its own. A command that starts a process, or has one
//! start afresh, says at the terminal which records of an earlier sluice its
//! repository holds ([`crate::earlier`]).

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::{BufReader, ErrorKind};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use process_wrap::std::{CommandWrap, ProcessSession};

use super::pass::Report;
use super::protocol::{receive, send, Answer, Hello, Named, Output, Request};
use super::version::older;
use super::{environment, Paths};
use crate::version::Version;

/// How long a command waits for a process it started to answer.
pub const START_WAIT: Duration = Duration::from_secs(10);

/// [`Client::none_runs`] for a command that has no way to a host process,
/// since none has run: the service manager's words where the host's
/// settings say `[daemon] managed`, else [`NONE_RUNS`].
pub fn none_runs_here() -> String {
    let settings = crate::instance::config_path_in(|k| std::env::var_os(k));
    match crate::instance::managed(settings.as_deref()) {
        true => format!(
            "no sluice host runs, and a read starts none: the host's service manager runs sluice daemon ([daemon] managed in {})",
            settings.unwrap_or_default().display()
        ),
        false => NONE_RUNS.to_string(),
    }
}

/// A read that no host process answers, which started none, in the words
/// that say so: a watch that meets it at its start ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoneRuns(pub String);

impl std::fmt::Display for NoneRuns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for NoneRuns {}

/// What a read that no host process answers says, where no service manager
/// keeps one: it starts none (`a-read-of-sluice-changes-nothing`).
pub const NONE_RUNS: &str = "no sluice host runs, and a read starts none: `sluice daemon` keeps one running, and a command that changes something starts one";

/// A host process that did not answer an ask within the ask's own
/// read deadline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unanswered {
    pub within: Duration,
    /// The host process's sluice, as words name it.
    pub sluice: String,
    pub pid: u32,
}

impl std::fmt::Display for Unanswered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "sluice's host process, {} (pid {}), did not answer within {} ms",
            self.sluice,
            self.pid,
            self.within.as_millis()
        )
    }
}

impl std::error::Error for Unanswered {}

/// How long a command waits for each line of what lasts, an act, a refresh
/// or a wait, and never for the whole of it: six times the ten seconds
/// after which `sluice host` sends a line
/// (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change`),
/// and what flume waits for each.
pub const LINE_WITHIN: Duration = Duration::from_secs(60);

/// A host process that gave no line of what lasts within a command's bound
/// for one: it hangs, and the command ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoLine {
    pub within: Duration,
    /// The host process's sluice, as words name it.
    pub sluice: String,
    pub pid: u32,
}

impl std::fmt::Display for NoLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "sluice's host process, {} (pid {}), gave no line within {:?}",
            self.sluice, self.pid, self.within
        )
    }
}

impl std::error::Error for NoLine {}

/// How long a command waits for each line of `request`: a bound where
/// `sluice host` sends one while the request lasts, and none for a read,
/// which it answers with one line.
fn line_within(request: &Request) -> Option<Duration> {
    let lasts = super::changes::is_change(request)
        || matches!(request, Request::Refresh { .. } | Request::Wait { .. });
    lasts.then_some(LINE_WITHIN)
}

/// Whether `e` is a read of the socket that ran out of its time.
fn timed_out(e: &anyhow::Error) -> bool {
    e.downcast_ref::<std::io::Error>()
        .is_some_and(|io| matches!(io.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut))
}

/// A submit whose ask reached a host process, and whose answer could not
/// be read: whether its submission was made is unknown, never refused, and
/// `sluice status` of its branch reads it
/// (`a-submit-whose-answer-is-not-read-says-its-submission-is-unknown`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsettled {
    pub branch: String,
    /// The host process's sluice, as words name it.
    pub sluice: String,
    pub pid: u32,
    /// Why the answer could not be read.
    pub cause: String,
}

impl Unsettled {
    /// The read that settles whether the submission was made.
    pub fn settles(&self) -> String {
        format!("sluice status {}", self.branch)
    }
}

impl std::fmt::Display for Unsettled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the submission's state is unknown: sluice's host process, {} (pid {}), was asked \
             the submit, and its answer could not be read: {}. The submission may have been \
             made; `{}` reads whether it was",
            self.sluice,
            self.pid,
            self.cause,
            self.settles()
        )
    }
}

impl std::error::Error for Unsettled {}

/// How long a newer command waits for an older host process it asked to
/// hand over to end: the time that process gives its tasks to finish the
/// rounds they are in, and a start's wait after.
pub const HAND_OVER_WAIT: Duration =
    Duration::from_secs(super::tasks::FINISH_FOR.as_secs() + START_WAIT.as_secs());

/// A command's way to the host process of one state folder.
#[derive(Clone, Debug)]
pub struct Client {
    /// The sluice executable a process is started from.
    program: PathBuf,
    paths: Paths,
    /// This command's version, as its package names it
    /// (`a-tool-reads-its-version-from-the-package-that-installed-it`).
    version: Option<Version>,
    /// The environment of the command, which a process it starts keeps the
    /// host's own of.
    env: Vec<(OsString, OsString)>,
}

/// A connection to the host process, past its `hello`.
pub struct Connection {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    /// The process that answered.
    pub named: Named,
    /// On a subscription, how long the wait for each line is at most, and
    /// when the last came.
    follows: Option<(Duration, Instant)>,
}

/// What `log` holds past its first `from` bytes, its lines joined, at
/// most its last kilobyte.
fn said_since(log: &Path, from: u64) -> String {
    let Ok(bytes) = std::fs::read(log) else {
        return String::new();
    };
    let from = usize::try_from(from).unwrap_or(0).min(bytes.len());
    let text = String::from_utf8_lossy(&bytes[from..]);
    let said: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let said = said.join(" ");
    match said.char_indices().rev().nth(1023) {
        Some((at, _)) => format!("…{}", &said[at..]),
        None => said,
    }
}

/// Whether `e`, of a connect to `socket`, is a sandbox's refusal, as inside a
/// run of sluice's: macOS says it is not permitted, and on Linux what lies at
/// the path is no socket ([`crate::credentials`]). Of a path that is no socket
/// Linux says that the connection is refused, and macOS that it is no socket.
fn kept_from(socket: &Path, e: &std::io::Error) -> bool {
    use std::os::unix::fs::FileTypeExt as _;
    e.kind() == ErrorKind::PermissionDenied
        || e.raw_os_error() == Some(nix::errno::Errno::ENOTSOCK as i32)
        || e.kind() == ErrorKind::ConnectionRefused
            && std::fs::metadata(socket).is_ok_and(|m| !m.file_type().is_socket())
}

/// `name` of a command's environment `var` as the way to its host process
/// reads it: in a run, which keeps no `XDG_STATE_HOME`, the one that the run
/// is told of ([`crate::credentials::STATE_VAR`]), unless the check sets its
/// own.
fn of_a_run(var: impl Fn(&str) -> Option<OsString>, name: &str) -> Option<OsString> {
    let set = var(name);
    if name != "XDG_STATE_HOME" || set.as_ref().is_some_and(|v| !v.is_empty()) {
        return set;
    }
    let told = var(crate::credentials::STATE_VAR)?;
    crate::credentials::told_state(&var("HOME")?, &told).map(PathBuf::into_os_string)
}

/// Whether the process `pid` still runs: one of the user's own, a signal
/// it could be sent, or one it may not be sent.
fn alive(pid: u32) -> bool {
    let Ok(pid) = i32::try_from(pid) else {
        return false;
    };
    !matches!(
        nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None),
        Err(nix::errno::Errno::ESRCH)
    )
}

/// The answer to a hand-over: an error the host process answered with
/// fails with its words; any other answer, or none, goes on.
fn refused(answer: Result<Answer>) -> Result<()> {
    match answer {
        Ok(Answer::Error(why)) => Err(anyhow!(why)),
        _ => Ok(()),
    }
}

/// Whether this process is a client installed beside the `sluice` of its
/// release, as `wt-submit` is, rather than that `sluice` itself.
static BESIDE_SLUICE: AtomicBool = AtomicBool::new(false);

/// Declares this process a client installed beside the `sluice` of its
/// release, as `wt-submit` is: it starts that `sluice` as `sluice host`.
/// The binary's `main` declares it before it asks anything.
pub fn installed_beside_sluice() {
    BESIDE_SLUICE.store(true, Ordering::Relaxed);
}

/// The `sluice` of this release, which a client starts as `sluice host` and
/// names in a hand-over: this executable, whatever its name, unless the
/// process is a client installed beside it, and then the `sluice` beside
/// it: a client and its `sluice host` are one release.
fn own_sluice() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    if BESIDE_SLUICE.load(Ordering::Relaxed) {
        return Ok(exe.with_file_name("sluice"));
    }
    Ok(exe)
}

impl Client {
    /// `program`'s way to the host process a command whose environment is
    /// `env` reaches: that environment's state folder's.
    pub fn new(program: &Path, env: Vec<(OsString, OsString)>) -> Result<Client> {
        let var = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        Ok(Client {
            program: program.to_path_buf(),
            paths: Paths::from_env(|k| of_a_run(var, k))?,
            version: crate::version::own().copied(),
            env,
        })
    }

    /// This sluice's way to its user's host process where one has run,
    /// making nothing: `None` where none has.
    pub fn found() -> Result<Option<Client>> {
        let env: Vec<(OsString, OsString)> = std::env::vars_os().collect();
        let var = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        let Some(paths) = Paths::found_from_env(|k| of_a_run(var, k))? else {
            return Ok(None);
        };
        Ok(Some(Client {
            program: own_sluice()?,
            paths,
            version: crate::version::own().copied(),
            env,
        }))
    }

    /// This sluice's way to its user's host process.
    pub fn host() -> Result<Client> {
        Client::new(&own_sluice()?, std::env::vars_os().collect())
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    /// What this command says first: its version, its revision and its
    /// build.
    fn hello(&self) -> Hello {
        Hello::of(self.version.as_ref())
    }

    /// The environment of the command, as a process it starts is given it.
    pub fn env(&self) -> &[(OsString, OsString)] {
        &self.env
    }

    /// The process that answers now, its connection past `hello`; `None`
    /// where none answers. It starts nothing. Inside a run of sluice's, which
    /// reaches no such socket, it is an error that says so.
    pub fn answering(&self) -> Result<Option<Connection>> {
        self.answering_at(&self.paths.socket)
    }

    /// What `sluice host` says of the git hook's `request`, asked on the
    /// hook's own socket, which answers inside a run and outside it alike,
    /// whatever its version. One that has no such socket, an older sluice's,
    /// is asked on its one socket, as it is: the hook has no host process hand
    /// over. Where nothing answers on either, the host process is started, as
    /// for any command, which the output says in one line.
    ///
    /// In a sandboxed run it is asked at the run's own door, the one socket
    /// of its that the run reaches, and none is started from there.
    pub fn judged(&self, request: &Request) -> Result<Output> {
        if let Some(door) = self.door() {
            return self.judged_at(&door, request, crate::protect::ASK_FOR);
        }
        if let Some(mut c) = self.answering_at(&self.paths.hook)? {
            return c.output(request, None);
        }
        if let Some(mut c) = self.answering()? {
            return c.output(request, None);
        }
        let mut started = self.start()?;
        let mut output = match self.answering_at(&self.paths.hook)? {
            Some(mut c) => c.output(request, None),
            None => started.output(request, None),
        }?;
        output.stderr.insert(
            0,
            format!(
                "sluice: no host process answered for {}, so git's hook started one",
                self.paths.state.display()
            ),
        );
        Ok(output)
    }

    /// The door of the sandboxed run that this command runs in, where the
    /// run's host process is the one this command would ask
    /// ([`crate::credentials::DOOR_VAR`]).
    fn door(&self) -> Option<PathBuf> {
        let told = self
            .env
            .iter()
            .find(|(name, _)| name == crate::credentials::DOOR_VAR)?;
        crate::credentials::told_door(&self.paths.hook, &told.1)
    }

    /// What `sluice host` says of the hook's `request` at a run's `door`. A
    /// host process that starts afresh closes the door and opens it again, so
    /// it is asked again until it answers, for `within`.
    fn judged_at(&self, door: &Path, request: &Request, within: Duration) -> Result<Output> {
        let until = std::time::Instant::now() + within;
        loop {
            let mut last = None;
            if let Some(mut c) = self.answering_at(door)? {
                match c.ask(request) {
                    Ok(Answer::Output(output)) => return Ok(output),
                    Ok(Answer::Error(words)) => bail!(words),
                    Ok(other) => return Err(unexpected(other)),
                    Err(e) => last = Some(e),
                }
            }
            if std::time::Instant::now() >= until {
                let why = format!("nothing answers at this run's socket, {}", door.display());
                return Err(match last {
                    Some(e) => e.context(why),
                    None => anyhow!(why),
                });
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// [`Client::answering`], on the host process's socket at `socket`.
    fn answering_at(&self, socket: &Path) -> Result<Option<Connection>> {
        let stream = match UnixStream::connect(socket) {
            Ok(s) => s,
            Err(e) if kept_from(socket, &e) => {
                return Err(e).with_context(|| {
                    format!(
                        "this command may not connect to {}: no run of sluice's reaches \
                         sluice's host process, so run the command outside the run",
                        socket.display()
                    )
                })
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::NotFound | ErrorKind::ConnectionRefused | ErrorKind::ConnectionReset
                ) =>
            {
                return Ok(None)
            }
            Err(e) => return Err(e).with_context(|| format!("connecting to {}", socket.display())),
        };
        stream.set_read_timeout(Some(START_WAIT))?;
        let mut writer = stream.try_clone()?;
        let mut reader = BufReader::new(stream);
        // A process ending drops what it no longer answers.
        if send(&mut writer, &self.hello()).is_err() {
            return Ok(None);
        }
        let Ok(named) = receive::<Named>(&mut reader) else {
            return Ok(None);
        };
        wait_at_most(reader.get_ref(), None)?;
        Ok(Some(Connection {
            reader,
            writer,
            named,
            follows: None,
        }))
    }

    /// The host process, started where none answers, and an older one handed
    /// over once for this newer command's own: started afresh in place as this
    /// command's executable, whose image started afresh is this command's own
    /// start. A command older than the newest sluice that has run as the host
    /// process asks for no hand-over, and uses the host process that answers
    /// as it is.
    pub fn reach(&self) -> Result<Connection> {
        let answering = self.answering()?;
        self.reach_from(answering)
    }

    /// [`Client::reach`], from the process `answering` now.
    fn reach_from(&self, answering: Option<Connection>) -> Result<Connection> {
        let named = answering.as_ref().map(|c| c.named.clone());
        match reaching(named.as_ref(), self.version.as_ref(), || {
            self.paths.refused_start(&self.hello()).is_some()
        }) {
            Reach::Start => self.start(),
            Reach::Use => answering.context("the host process that answers"),
            Reach::HandOver => self
                .afresh(answering.context("the host process that answers")?, true)?
                .context("the host process that answers"),
        }
    }

    /// A read's way to the host process
    /// (`a-read-of-sluice-changes-nothing`): the process that answers, an
    /// older one handed over once as [`Client::reach`] has it; `None` where
    /// none answers, or where the older one ends instead of handing over. It
    /// starts no host process.
    pub fn reach_running(&self) -> Result<Option<Connection>> {
        let answering = self.answering()?;
        let named = answering.as_ref().map(|c| c.named.clone());
        match reaching(named.as_ref(), self.version.as_ref(), || {
            self.paths.refused_start(&self.hello()).is_some()
        }) {
            Reach::Start => Ok(None),
            Reach::Use => Ok(answering),
            Reach::HandOver => {
                self.afresh(answering.context("the host process that answers")?, false)
            }
        }
    }

    /// The words of a read that no host process answers, which starts none:
    /// where the host's settings say `[daemon] managed`, the service
    /// manager's, else the advice to keep one running.
    pub fn none_runs(&self) -> String {
        let settings = self.settings();
        match crate::instance::managed(settings.as_deref()) {
            true => format!(
                "no sluice host runs, and a read starts none: {}",
                managed_refusal(&self.paths, settings.as_deref())
            ),
            false => NONE_RUNS.to_string(),
        }
    }

    /// The hand-over this command asks of a host process: to start afresh
    /// in place as this command's executable, resolved through every link.
    pub(crate) fn hand_over(&self) -> Request {
        Request::HandOver {
            program: self.program(),
            ends: false,
        }
    }

    /// This command's executable, resolved through every link, which an older
    /// daemon starts afresh as.
    fn program(&self) -> Option<PathBuf> {
        std::fs::canonicalize(&self.program).ok()
    }

    /// Have the older host process `c` start afresh in place as this
    /// command's executable, and wait, as long as a hand-over is waited for
    /// ([`HAND_OVER_WAIT`]), for a host process that is not the image it
    /// asked, another pid or the same pid with another `since`, which it
    /// uses as a start of its own, whatever its version. A host process of
    /// an older sluice that ends instead lets its pid go, and the command
    /// then starts its own. Where the image it asked still answers, or its
    /// pid still runs, at the end of the wait, it fails naming the log.
    /// Where the process refuses the hand-over, it fails at once with its
    /// words. Where `starts` is false, a read's, the command starts none
    /// where the older one ended, and gives `None`.
    fn afresh(&self, mut c: Connection, starts: bool) -> Result<Option<Connection>> {
        let asked = c.named.clone();
        send(&mut c.writer, &self.hand_over())?;
        refused(receive::<Answer>(&mut c.reader))?;
        drop(c);
        let until = Instant::now() + HAND_OVER_WAIT;
        loop {
            let answered = self.answering()?;
            let named = answered.as_ref().map(|c| &c.named);
            match handing(
                &asked,
                named,
                named.is_some() || alive(asked.pid),
                Instant::now() >= until,
                &self.program,
                &self.paths.log(),
            ) {
                Handing::Use => {
                    crate::earlier::say_at_start();
                    return answered.context("the host process that answers").map(Some);
                }
                Handing::Start if starts => return self.start().map(Some),
                Handing::Start => return Ok(None),
                Handing::Fail(words) => bail!(words),
                Handing::Wait => {}
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// `sluice hand-over`: have the host process that answers, where it
    /// runs another executable than this command's, start afresh in place
    /// as this command's, keeping its runs, and wait for the image started
    /// afresh. It starts no host process. The process asked and the one
    /// that answers after; `None` where none answers, or where it runs this
    /// command's executable already. A sluice older than the newest that
    /// has run as the host process asks nothing, and fails.
    pub fn hand_over_here(&self) -> Result<Option<(Named, Named)>> {
        if let Some(why) = self.paths.refused_start(&self.hello()) {
            bail!(why);
        }
        let Some(mut c) = self.answering()? else {
            return Ok(None);
        };
        let program = self.program();
        if program.is_some() && c.named.program == program {
            return Ok(None);
        }
        let asked = c.named.clone();
        send(&mut c.writer, &self.hand_over())?;
        refused(receive::<Answer>(&mut c.reader))?;
        drop(c);
        let until = Instant::now() + HAND_OVER_WAIT;
        loop {
            let answered = self.answering()?.map(|c| c.named);
            match handed_here(
                &asked,
                answered.as_ref(),
                answered.is_some() || alive(asked.pid),
                Instant::now() >= until,
                &self.program,
                &self.paths.log(),
            ) {
                Handing::Use => {
                    crate::earlier::say_at_start();
                    return Ok(Some((
                        asked,
                        answered.context("the host process that answers")?,
                    )));
                }
                Handing::Fail(words) => bail!(words),
                Handing::Start | Handing::Wait => {}
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// `sluice host --stop`: asks the host process that answers to end, as
    /// a daemon that takes its place asks, then takes the host's lock,
    /// which a host process holds for as long as it lives, so it returns
    /// once that process has exited, having ended its children. Where none
    /// answers, it returns at once and starts none.
    pub fn stop(&self) -> Result<()> {
        let Some(mut c) = self.answering()? else {
            return Ok(());
        };
        send(
            &mut c.writer,
            &Request::HandOver {
                program: None,
                ends: true,
            },
        )?;
        refused(receive::<Answer>(&mut c.reader))?;
        drop(c);
        let lock = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(self.paths.lock())
            .with_context(|| format!("opening {}", self.paths.lock().display()))?;
        lock.lock()
            .with_context(|| format!("taking {}", self.paths.lock().display()))?;
        Ok(())
    }

    /// The host's settings file, in the command's own environment.
    fn settings(&self) -> Option<PathBuf> {
        crate::instance::config_path_in(|k| {
            self.env
                .iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.clone())
        })
    }

    /// Start the host process under the start lock, unless one answers once
    /// the lock is this command's, and wait for it to answer. A command
    /// older than the newest sluice that has run as the host process starts
    /// none, and fails saying why. Where the host's settings say `[daemon]
    /// managed`, the host's service manager keeps `sluice daemon`, and the
    /// command starts none and fails at
    /// once (`the-service-manager-starts-each-resident@d0e66e466414`).
    fn start(&self) -> Result<Connection> {
        let settings = self.settings();
        if crate::instance::managed(settings.as_deref()) {
            bail!(managed_refusal(&self.paths, settings.as_deref()));
        }
        let lock = self.start_lock()?;
        if let Some(c) = self.answering()? {
            return Ok(c);
        }
        if let Some(why) = self.paths.refused_start(&self.hello()) {
            bail!(why);
        }
        // The process keeps the log before its own as `log.1` once it holds
        // its lock; what it says before that goes to the last one's.
        let log = self.paths.log();
        let out = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)
            .with_context(|| format!("opening {}", log.display()))?;
        let mut command = Command::new(&self.program);
        command
            .arg("host")
            .current_dir("/")
            .stdin(Stdio::null())
            .stdout(out.try_clone()?)
            .stderr(out)
            .env_clear()
            .envs(environment::kept(self.env.clone()));
        // A session of its own, so no signal to this command's terminal or
        // group reaches it (`each-worker-starts-through-process-wrap@025fae162990`).
        let mut command = CommandWrap::from(command);
        command.wrap(ProcessSession);
        // What the log holds before it, so what the process says as it
        // fails at its start is read apart from what came before.
        let before = std::fs::metadata(&log).map_or(0, |m| m.len());
        let started = command.spawn();
        let child = match started {
            Ok(c) => c,
            Err(e) => {
                drop(lock);
                bail!(
                    "sluice's host process could not be started from {}: {e}; see {}",
                    self.program.display(),
                    log.display()
                );
            }
        };
        let until = Instant::now() + START_WAIT;
        let mut child = Some(child);
        loop {
            let answered = self.answering()?;
            let ended = match answered {
                Some(_) => None,
                None => child.as_mut().and_then(|c| c.try_wait().ok().flatten()),
            };
            if ended.is_some() {
                child = None;
            }
            let past = Instant::now() >= until;
            match starting(answered.is_some(), ended, past, &log, || {
                said_since(&log, before)
            }) {
                Starting::Answered => {
                    // Reaped once it ends, so it never waits on this command.
                    if let Some(mut child) = child.take() {
                        std::thread::spawn(move || child.wait());
                    }
                    crate::earlier::say_at_start();
                    return answered.context("the host process that answers");
                }
                Starting::Fail(words) => {
                    drop(lock);
                    if let Some(mut child) = child.take() {
                        std::thread::spawn(move || child.wait());
                    }
                    bail!(words);
                }
                Starting::Wait => {}
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The start lock, once whatever holds it lets go.
    fn start_lock(&self) -> Result<File> {
        let path = self.paths.start_lock();
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&path)
            .with_context(|| format!("creating {}", path.display()))?;
        file.lock()
            .with_context(|| format!("locking {}", path.display()))?;
        Ok(file)
    }

    /// Ask `request` of the host process, started where none answers, and
    /// read its one answer.
    pub fn ask(&self, request: &Request) -> Result<Answer> {
        let mut c = self.reach()?;
        c.ask(request)
    }

    /// A read's output: the host process, started where none answers,
    /// answers `request` with what the command prints and its exit code. A
    /// host process that ends before it answers, or answers with an error,
    /// is an error, in its words.
    pub fn output(&self, request: &Request) -> Result<Output> {
        self.reach()?.output(request, None)
    }

    /// [`Client::output`], its answer waited for `within` at most: past
    /// it, the error is an [`Unanswered`].
    pub fn output_within(&self, request: &Request, within: Duration) -> Result<Output> {
        self.reach()?.output(request, Some(within))
    }

    /// A session's command: the host process, started where none answers,
    /// runs `request`; what it writes is printed as it comes, on standard
    /// output and standard error as the command wrote it, and its exit code
    /// is given. Ctrl-C, where [`crate::stop_on_interrupt`] took it, closes
    /// the connection's side of this command, which stops the command as
    /// Ctrl-C stopped it, and what the command says of its stop is still
    /// printed. A host process that ends before the command's `output`, or
    /// answers with an error, is an error, in its words.
    pub fn command(&self, request: &Request) -> Result<i32> {
        self.command_to(request, &mut std::io::stdout(), &mut std::io::stderr())
    }

    /// [`Client::command`], what it writes on `out` and `err`.
    pub fn command_to(
        &self,
        request: &Request,
        out: &mut dyn std::io::Write,
        err: &mut dyn std::io::Write,
    ) -> Result<i32> {
        let c = self.reach()?;
        commanded(c, request, &mut || self.next_host_process(), out, err)
    }

    /// The host process after one that stopped while a check of this
    /// command waited for room: where the host's settings say `[daemon]
    /// managed`, the one that the host's service manager starts, waited for
    /// [`NEXT_WAIT`] at most.
    fn next_host_process(&self) -> Result<Next<'_>> {
        let settings = self.settings();
        if !crate::instance::managed(settings.as_deref()) {
            return Ok(Next::Unmanaged);
        }
        let refusal = managed_refusal(&self.paths, settings.as_deref());
        Ok(Next::Waited(Box::new(move || {
            let look = || self.answering();
            Ok(match looked_for(look, &Looks::host(), NEXT_WAIT)? {
                Found::It(c) => Some(self.reach_from(Some(c))?),
                Found::Stopped => None,
                Found::None => bail!(refusal),
            })
        })))
    }

    /// `sluice drain`: the host closed to new checks, and, with `wait`, each
    /// check that runs waited for, named on `out` as they change. A host
    /// process that starts afresh meanwhile is asked again, and one that
    /// ended is an error: its checks ended with it. Ctrl-C ends the wait
    /// alone.
    pub fn drain(
        &self,
        wait: bool,
        json: bool,
        out: &mut dyn std::io::Write,
        err: &mut dyn std::io::Write,
    ) -> Result<i32> {
        let c = self.reach()?;
        drained(
            c,
            (wait, json),
            &mut |pid| self.after_hand_over(pid),
            &crate::was_interrupted,
            out,
            err,
        )
    }

    /// The process `pid`, once it answers again after its connection
    /// closed; `None` where it ended, another answers, or none does within a
    /// hand-over's wait.
    fn after_hand_over(&self, pid: u32) -> Result<Option<Connection>> {
        let look = || {
            Ok(match self.answering()? {
                Some(c) => Some((c.named.pid == pid).then_some(c)),
                None if !alive(pid) => Some(None),
                None => None,
            })
        };
        Ok(match looked_for(look, &Looks::host(), HAND_OVER_WAIT)? {
            Found::It(c) => c,
            Found::Stopped | Found::None => None,
        })
    }

    /// [`Client::command`] where a host process answers now, starting none:
    /// `None` where none answers, or its socket cannot be reached, since a
    /// worktree's release with nothing to free starts no host process
    /// (`a-worktrees-release-that-frees-nothing-writes-nothing-and-starts-no-host-process`).
    pub fn command_if_answering(
        &self,
        request: &Request,
        out: &mut dyn std::io::Write,
        err: &mut dyn std::io::Write,
    ) -> Result<Option<i32>> {
        let Ok(Some(c)) = self.answering() else {
            return Ok(None);
        };
        let mut c = c;
        c.command(request)?;
        c.relay(out, err).map(Some)
    }
}

/// How long a check that waited for room as sluice's service stopped waits
/// for the next host process: longer than the 75 seconds that the service
/// has to stop and the 30 that it has to start again.
pub const NEXT_WAIT: Duration = Duration::from_secs(3 * 60);

/// What a check that waited for room says, once, as sluice's service stops.
const WAITS_FOR_NEXT: &str = "sluice: the host process restarts; this check waits for the next one";

/// What `sluice drain` says as Ctrl-C ends its wait.
const STAYS_DRAINED: &str =
    "sluice: stopped waiting; the host stays drained, and `sluice undrain` opens it";

/// What follows a host process that stopped while a check waited for room.
enum Next<'a> {
    /// It was stopped on purpose, and no service starts another: the
    /// command fails, and starts none.
    Unmanaged,
    /// The service starts another: the wait for it, which gives none where
    /// Ctrl-C ended it.
    Waited(Box<dyn FnOnce() -> Result<Option<Connection>> + 'a>),
}

/// What a wait for a host process reads: the time, its pause between two
/// looks, and whether Ctrl-C ended it.
struct Looks<'a> {
    now: &'a dyn Fn() -> Duration,
    pause: &'a dyn Fn(Duration),
    interrupted: &'a dyn Fn() -> bool,
}

impl Looks<'_> {
    /// The command's own.
    fn host() -> Looks<'static> {
        static BEGAN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        Looks {
            now: &|| BEGAN.get_or_init(Instant::now).elapsed(),
            pause: &std::thread::sleep,
            interrupted: &crate::was_interrupted,
        }
    }
}

/// What came of a wait.
#[derive(Debug, PartialEq, Eq)]
enum Found<T> {
    It(T),
    /// Nothing, within the wait.
    None,
    /// Ctrl-C ended the wait.
    Stopped,
}

/// What `look` finds, looked for every 100 ms, `within` at most.
fn looked_for<T>(
    mut look: impl FnMut() -> Result<Option<T>>,
    looks: &Looks<'_>,
    within: Duration,
) -> Result<Found<T>> {
    let until = (looks.now)() + within;
    loop {
        if (looks.interrupted)() {
            return Ok(Found::Stopped);
        }
        if let Some(found) = look()? {
            return Ok(Found::It(found));
        }
        if (looks.now)() >= until {
            return Ok(Found::None);
        }
        (looks.pause)(Duration::from_millis(100));
    }
}

/// A session's command `request` asked on `c`, its lines written on `out`
/// and `err` as they come. Where its run waited for room as the host
/// process stopped, the command asks the `next` one the same, having said
/// so once.
fn commanded<'a>(
    mut c: Connection,
    request: &Request,
    next: &mut dyn FnMut() -> Result<Next<'a>>,
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> Result<i32> {
    let mut said = false;
    loop {
        let named = c.named.clone();
        c.command(request)?;
        match c.relayed(out, err)? {
            Relayed::Exit(code) => return Ok(code),
            Relayed::Closed(e) => return Err(ended(&named, &e)),
            Relayed::NotStarted => {}
        }
        let Next::Waited(waited) = next()? else {
            return Err(ended(&named, &anyhow!("no run of it had started")));
        };
        if !said {
            said = true;
            let _ = writeln!(err, "{WAITS_FOR_NEXT}");
        }
        c = match waited()? {
            Some(c) => c,
            None => {
                let _ = writeln!(err, "stopped: nothing ran");
                return Ok(crate::STOPPED);
            }
        };
    }
}

/// A drain asked on `c`, `(wait, json)` as the command was given them, and
/// followed to its end. The host is closed by the first ask alone, so a
/// host that a restart opened is never drained again. Once the connection
/// closes, `again` gives the same process where it started afresh, and none
/// where it ended.
fn drained(
    mut c: Connection,
    (wait, json): (bool, bool),
    again: &mut dyn FnMut(u32) -> Result<Option<Connection>>,
    interrupted: &dyn Fn() -> bool,
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> Result<i32> {
    let mut close = true;
    loop {
        let named = c.named.clone();
        let request = Request::Drain { close, wait, json };
        let ended = match c.command(&request) {
            Ok(()) => c.relayed(out, err)?,
            // The host was closed by an earlier ask: this image ended too.
            Err(e) if !close => Relayed::Closed(e),
            Err(e) => return Err(e),
        };
        if let Relayed::Exit(code) = ended {
            return Ok(code);
        }
        let next = match interrupted() {
            true => None,
            false => again(named.pid)?,
        };
        c = match next {
            Some(c) => c,
            None if interrupted() => {
                let _ = writeln!(err, "{STAYS_DRAINED}");
                return Ok(crate::STOPPED);
            }
            None => bail!(
                "sluice's host process, {} (pid {}), ended while the drain waited, and the \
                 checks that still ran ended with it; the next host process takes checks",
                named.naming(),
                named.pid
            ),
        };
        close = false;
    }
}

/// How a command's answer on a connection ended.
#[derive(Debug)]
enum Relayed {
    /// With its `output`: its exit code.
    Exit(i32),
    /// The host process stopped while the command's run waited for room.
    NotStarted,
    /// The host process closed the connection before the `output`.
    Closed(anyhow::Error),
}

/// A command whose host process, `named`, ended before it did, and why.
fn ended(named: &Named, why: &anyhow::Error) -> anyhow::Error {
    anyhow!(
        "sluice's host process, {} (pid {}), ended before the command did: {why:#}",
        named.naming(),
        named.pid
    )
}

/// Each read of `stream` waits `most` at the longest. macOS refuses to set
/// it on a stream whose other end closed, `EINVAL`: a read of that one waits
/// for nothing, and what was sent before the close is still to be read.
fn wait_at_most(stream: &UnixStream, most: Option<Duration>) -> std::io::Result<()> {
    match stream.set_read_timeout(most) {
        Err(e) if e.kind() == ErrorKind::InvalidInput => Ok(()),
        set => set,
    }
}

impl Connection {
    /// A read's output on this connection: what the command prints and its
    /// exit code. Each `stderr` line that the host process sends before it,
    /// as it does while it makes a change
    /// (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change`),
    /// comes first among the output's lines of standard error. A host
    /// process that ends before it answers, or answers with an error, is an
    /// error, in its words and naming its version. One that sends no line
    /// `within`, where given, is an [`Unanswered`], and one that sends none
    /// of what lasts within [`LINE_WITHIN`] is a [`NoLine`].
    fn output(&mut self, request: &Request, within: Option<Duration>) -> Result<Output> {
        let named = self.named.clone();
        send(&mut self.writer, request)?;
        let bound = within.or_else(|| line_within(request));
        let mut said = Vec::new();
        let mut answer = self.heard(bound);
        while let Ok(Answer::Stderr(line)) = answer {
            said.push(line);
            answer = self.heard(bound);
        }
        match answer {
            Ok(Answer::Output(mut output)) => {
                said.append(&mut output.stderr);
                output.stderr = said;
                Ok(output)
            }
            Ok(Answer::Error(words)) => bail!(
                "sluice's host process, {} (pid {}), did not answer: {words}",
                named.naming(),
                named.pid
            ),
            Ok(other) => Err(unexpected(other)),
            Err(e) if e.is::<NoLine>() => Err(match within {
                Some(within) => Unanswered {
                    within,
                    sluice: named.naming(),
                    pid: named.pid,
                }
                .into(),
                None => e,
            }),
            Err(e) => bail!(
                "sluice's host process, {} (pid {}), ended before it answered: {e:#}",
                named.naming(),
                named.pid
            ),
        }
    }

    /// The next line of what this connection asked, waited for `within`
    /// where given: past it, the error is a [`NoLine`].
    fn heard(&mut self, within: Option<Duration>) -> Result<Answer> {
        wait_at_most(self.reader.get_ref(), within)?;
        receive::<Answer>(&mut self.reader).map_err(|e| match within {
            Some(within) if timed_out(&e) => NoLine {
                within,
                sluice: self.named.naming(),
                pid: self.named.pid,
            }
            .into(),
            _ => e,
        })
    }

    /// A wait's step on this connection, each line that the host process
    /// sends while it takes the step given to `said` as it comes, and each
    /// waited for `within` at most.
    fn waited(
        &mut self,
        request: &Request,
        within: Duration,
        said: &mut dyn FnMut(&str),
    ) -> Result<super::protocol::WaitStep> {
        let named = self.named.clone();
        send(&mut self.writer, request)?;
        loop {
            match self.heard(Some(within)) {
                Ok(Answer::Stderr(line)) => said(&line),
                Ok(Answer::Waited(step)) => return Ok(step),
                Ok(Answer::Error(words)) => bail!(
                    "sluice's host process, {} (pid {}), did not answer: {words}",
                    named.naming(),
                    named.pid
                ),
                Ok(other) => return Err(unexpected(other)),
                Err(e) if e.is::<NoLine>() => return Err(e),
                Err(e) => bail!(
                    "sluice's host process, {} (pid {}), ended before it answered: {e:#}",
                    named.naming(),
                    named.pid
                ),
            }
        }
    }

    /// Ask a command whose lines come as it writes them. Ctrl-C closes this
    /// side of the connection, which stops the command.
    fn command(&mut self, request: &Request) -> Result<()> {
        send(&mut self.writer, request)?;
        let closing = self.writer.try_clone()?;
        std::thread::spawn(move || {
            while !crate::was_interrupted() {
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = closing.shutdown(std::net::Shutdown::Write);
        });
        Ok(())
    }

    /// A session's command's answer on this connection: each `stdout`
    /// written to `out` and each `stderr` line to `err` as it comes, then
    /// its `output`'s, and its exit code. A host process that ends before
    /// the `output`, or answers with an error, is an error, in its words.
    fn relay(&mut self, out: &mut dyn std::io::Write, err: &mut dyn std::io::Write) -> Result<i32> {
        match self.relayed(out, err)? {
            Relayed::Exit(code) => Ok(code),
            Relayed::Closed(e) => Err(ended(&self.named, &e)),
            Relayed::NotStarted => Err(ended(&self.named, &anyhow!("no run of it had started"))),
        }
    }

    /// [`Connection::relay`], a host process that ended before the `output`
    /// told apart.
    fn relayed(
        &mut self,
        out: &mut dyn std::io::Write,
        err: &mut dyn std::io::Write,
    ) -> Result<Relayed> {
        let named = self.named.clone();
        loop {
            match receive::<Answer>(&mut self.reader) {
                Ok(Answer::Stdout(text)) => {
                    let _ = out.write_all(text.as_bytes());
                    let _ = out.flush();
                }
                Ok(Answer::Stderr(line)) => {
                    let _ = writeln!(err, "{line}");
                }
                Ok(Answer::Output(output)) => {
                    let _ = out.write_all(output.stdout.as_bytes());
                    let _ = out.flush();
                    for line in &output.stderr {
                        let _ = writeln!(err, "{line}");
                    }
                    return Ok(Relayed::Exit(output.code));
                }
                Ok(Answer::NotStarted) => return Ok(Relayed::NotStarted),
                Ok(Answer::Error(words)) => bail!(
                    "sluice's host process, {} (pid {}), did not answer: {words}",
                    named.naming(),
                    named.pid
                ),
                Ok(other) => return Err(unexpected(other)),
                Err(e) => return Ok(Relayed::Closed(e)),
            }
        }
    }
}

impl Client {
    /// A submit's answer: what it printed, and the wait it follows next, as
    /// `output` answers a read; each line the host process sends while it
    /// makes the submit said on `err` as it comes.
    pub fn submitted(
        &self,
        request: &Request,
        err: &mut dyn std::io::Write,
    ) -> Result<super::protocol::Submitted> {
        self.reach()?.submitted(request, err)
    }

    /// A wait's step of `ask`, from `folder`, as `output` answers a read:
    /// each line that the host process sends while the step lasts is said on
    /// standard error, and waited for [`LINE_WITHIN`] at most.
    pub fn wait(
        &self,
        folder: &Path,
        ask: &super::protocol::WaitAsk,
    ) -> Result<super::protocol::WaitStep> {
        let request = Request::Wait {
            folder: folder.to_path_buf(),
            caller: crate::caller::here(),
            wait: ask.clone(),
        };
        let mut c = self.reach()?;
        c.waited(&request, LINE_WITHIN, &mut |line| {
            crate::telemetry::say(line)
        })
    }

    /// Tell the host process `repository` has work: it holds it and
    /// passes it.
    pub fn serve(&self, repository: &Path) -> Result<()> {
        match self.ask(&Request::Serve {
            repository: repository.to_path_buf(),
        })? {
            Answer::Ok => Ok(()),
            other => Err(unexpected(other)),
        }
    }

    /// One round of `branch` of the repository that holds `folder`, as
    /// `sluice step --json` prints it, with what it said and its line.
    pub fn step(&self, folder: &Path, branch: &str) -> Result<serde_json::Value> {
        match self.ask(&Request::Step {
            folder: folder.to_path_buf(),
            branch: branch.to_string(),
        })? {
            Answer::Step(doc) => Ok(doc),
            other => Err(unexpected(other)),
        }
    }

    /// The results `ask` names of `repository`, as `branch`'s gate reads
    /// them, from the host process's index, started where none answers.
    pub fn results(
        &self,
        repository: &Path,
        branch: &str,
        ask: &sluice_seams::ResultAsk,
    ) -> Result<Vec<u8>> {
        match self.ask(&Request::Results {
            repository: repository.to_path_buf(),
            branch: branch.to_string(),
            wants: ask.clone(),
        })? {
            Answer::Results(lines) => Ok(lines.into_bytes()),
            other => Err(unexpected(other)),
        }
    }

    /// What each of `tasks` measured in its last results on `branch` that
    /// this host ran in `repository`, from the host process's index,
    /// started where none answers.
    pub fn measured(
        &self,
        repository: &Path,
        branch: &str,
        tasks: &std::collections::BTreeSet<String>,
    ) -> Result<std::collections::BTreeMap<String, super::results::Measured>> {
        match self.ask(&Request::Measured {
            repository: repository.to_path_buf(),
            branch: branch.to_string(),
            tasks: tasks.clone(),
        })? {
            Answer::Measured(m) => Ok(m),
            other => Err(unexpected(other)),
        }
    }

    /// A pass of the repository that holds `folder` now, once it ends, at
    /// the asker's time `at`.
    pub fn pass(&self, folder: &Path, at: Option<chrono::DateTime<chrono::Utc>>) -> Result<Report> {
        match self.ask(&Request::Pass {
            folder: folder.to_path_buf(),
            at: at.map(|at| at.to_rfc3339()),
        })? {
            Answer::Pass(r) => Ok(r),
            other => Err(unexpected(other)),
        }
    }

    /// A subscription of `folders`, each followed as its kind says, the
    /// connection kept open for more `add` and `remove` lines and for the
    /// lines that the host process sends. A subscription whose every folder
    /// is a watch, `sluice overview --json --watch --stdin`'s among them,
    /// is a read: it starts no host process, and where none answers it
    /// fails with [`NoneRuns`]. One that follows a wait or `sluice run`
    /// reaches the host process as a change does.
    pub fn subscribe(&self, folders: Vec<super::protocol::Added>) -> Result<Connection> {
        let watches = folders
            .iter()
            .all(|a| a.kind == super::protocol::FollowKind::Watch);
        let mut c = match watches {
            true => match self.reach_running()? {
                Some(c) => c,
                None => return Err(NoneRuns(self.none_runs()).into()),
            },
            false => self.reach()?,
        };
        let subscribe = Request::Subscribe {
            folders,
            alive: true,
        };
        send(&mut c.writer, &subscribe)?;
        c.follows = Some((LINE_WITHIN, Instant::now()));
        Ok(c)
    }
}

impl Connection {
    /// A submit's answer on this connection, as [`Client::submitted`] gives
    /// it: `sluice submit --status`, a read, asks it of a host
    /// that answers. Each `stderr` line the host process sends while it
    /// makes the change is said on `err` as it comes
    /// (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change`),
    /// and waited for [`LINE_WITHIN`] at most. A submit whose ask was sent
    /// and whose answer cannot be read, or does not come, fails as an
    /// [`Unsettled`].
    pub fn submitted(
        mut self,
        request: &Request,
        err: &mut dyn std::io::Write,
    ) -> Result<super::protocol::Submitted> {
        let c = &mut self;
        let named = c.named.clone();
        send(&mut c.writer, request)?;
        // The branch whose status settles a submit that was asked: none
        // for `--status`, which makes nothing.
        let settled_by = match request {
            Request::Submit { submit, .. } if !submit.status => Some(submit.branch.clone()),
            _ => None,
        };
        loop {
            match c.heard(line_within(request)) {
                Ok(Answer::Stderr(line)) => {
                    let _ = writeln!(err, "{line}");
                    let _ = err.flush();
                }
                Ok(Answer::Submitted(submitted)) => return Ok(submitted),
                Ok(Answer::Error(words)) => bail!(
                    "sluice's host process, {} (pid {}), did not answer: {words}",
                    named.naming(),
                    named.pid
                ),
                Ok(other) => return Err(unexpected(other)),
                Err(e) => {
                    return Err(match settled_by {
                        Some(branch) => Unsettled {
                            branch,
                            sluice: named.naming(),
                            pid: named.pid,
                            cause: format!("{e:#}"),
                        }
                        .into(),
                        None if e.is::<NoLine>() => e,
                        None => anyhow!(
                            "sluice's host process, {} (pid {}), ended before it answered: {e:#}",
                            named.naming(),
                            named.pid
                        ),
                    })
                }
            }
        }
    }

    /// A read's output on this connection, waited for `within` at most
    /// where given: what [`Client::output`] gives, of a host that answers.
    pub fn read_output(&mut self, request: &Request, within: Option<Duration>) -> Result<Output> {
        self.output(request, within)
    }

    /// Ask `request` and read the one answer.
    pub fn ask(&mut self, request: &Request) -> Result<Answer> {
        send(&mut self.writer, request)?;
        receive(&mut self.reader)
    }

    /// The next answer on the connection, waiting up to `wait`
    /// where given: `None` where none came within it.
    pub fn next(&mut self, wait: Option<Duration>) -> Result<Option<Answer>> {
        wait_at_most(self.reader.get_ref(), wait)?;
        match receive::<Answer>(&mut self.reader) {
            Ok(a) => Ok(Some(a)),
            Err(e) => {
                let timed_out = e.downcast_ref::<std::io::Error>().is_some_and(|io| {
                    matches!(io.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
                });
                match timed_out {
                    true => Ok(None),
                    false => Err(e),
                }
            }
        }
    }

    /// The next line on a subscription that says something, waiting up to
    /// `wait` where given: `None` where none came within it. A line that
    /// says only that the host process lives is passed over. Where no line
    /// at all came within [`LINE_WITHIN`] of the last, the host process
    /// hangs, and the error is a [`NoLine`].
    pub fn line(
        &mut self,
        wait: Option<Duration>,
    ) -> Result<Option<super::protocol::SubscriptionLine>> {
        use super::protocol::SubscriptionLine;
        let until = wait.map(|wait| Instant::now() + wait);
        loop {
            let now = Instant::now();
            let left = until.map(|until| until.saturating_duration_since(now));
            let bound = self
                .follows
                .map(|(within, last)| (last + within).saturating_duration_since(now));
            // A socket takes no time of zero.
            let read = left
                .into_iter()
                .chain(bound)
                .min()
                .map(|read| read.max(Duration::from_millis(1)));
            wait_at_most(self.reader.get_ref(), read)?;
            match receive::<SubscriptionLine>(&mut self.reader) {
                Ok(line) => {
                    if let Some((_, last)) = &mut self.follows {
                        *last = Instant::now();
                    }
                    if !matches!(line, SubscriptionLine::Alive(_)) {
                        return Ok(Some(line));
                    }
                }
                Err(e) if timed_out(&e) => {
                    if let Some((within, _)) = self
                        .follows
                        .filter(|(within, last)| last.elapsed() >= *within)
                    {
                        return Err(NoLine {
                            within,
                            sluice: self.named.naming(),
                            pid: self.named.pid,
                        }
                        .into());
                    }
                }
                Err(e) => return Err(e),
            }
            if until.is_some_and(|until| Instant::now() >= until) {
                return Ok(None);
            }
        }
    }

    /// A second handle of the connection's stream, which writes the lines
    /// of a subscription from another thread and shuts it down.
    pub fn stream(&self) -> Result<UnixStream> {
        Ok(self.writer.try_clone()?)
    }

    /// Send `ask` on a subscription: an `add` or a `remove` line.
    pub fn say(&mut self, ask: &super::protocol::SubscriptionAsk) -> Result<()> {
        send(&mut self.writer, ask)
    }
}

/// An answer the request does not take.
fn unexpected(answer: Answer) -> anyhow::Error {
    match answer {
        Answer::Error(words) => anyhow!("{words}"),
        other => anyhow!("sluice's host process answered {other:?}"),
    }
}

/// What a command does with the host process that answers.
#[derive(Debug, PartialEq, Eq)]
enum Reach {
    /// It uses the process as it is.
    Use,
    /// It has the older process hand over, once.
    HandOver,
    /// None answers: it starts one.
    Start,
}

/// A command of sluice `own` uses the host process `answering` where that
/// process is as new as it or newer, and has an older one hand over; where none
/// answers, it starts one. A command older than the newest sluice that has run
/// as the host process, as `older_than_newest` says, asks for no hand-over. A
/// command of no version is older than every version, so it asks no host
/// process to hand over.
fn reaching(
    answering: Option<&Named>,
    own: Option<&Version>,
    older_than_newest: impl FnOnce() -> bool,
) -> Reach {
    match answering {
        None => Reach::Start,
        Some(n) if older(n.release().as_ref(), own) && !older_than_newest() => Reach::HandOver,
        Some(_) => Reach::Use,
    }
}

/// What a command that asked a host process to hand over does at a look.
#[derive(Debug, PartialEq, Eq)]
enum Handing {
    /// A host process other than the image it asked answers: it uses it.
    Use,
    /// None answers and the process it asked has ended: it starts its own.
    Start,
    /// It looks again.
    Wait,
    /// It fails, in these words.
    Fail(String),
}

/// At a look after it asked `asked` to hand over, a newer command uses
/// `answered` where it is not the image it asked (another pid, or the same
/// pid with another `since`), whatever its version; where none answers and
/// `asked`'s pid no longer `lives`, it starts its own. It waits otherwise,
/// until the hand-over's wait is `past`, and then fails, naming its
/// `program` and the `log`. The wait is [`HAND_OVER_WAIT`], longer than a
/// start's: an older host process finishes its tasks' rounds before
/// it ends.
fn handing(
    asked: &Named,
    answered: Option<&Named>,
    lives: bool,
    past: bool,
    program: &Path,
    log: &Path,
) -> Handing {
    match answered {
        Some(n) if n.pid != asked.pid || n.since != asked.since => Handing::Use,
        None if !lives => Handing::Start,
        _ if !past => Handing::Wait,
        Some(_) => Handing::Fail(format!(
            "sluice's host process, {} (pid {}), was asked to start afresh as {} and still answers as it was after {} seconds; see {}",
            asked.naming(),
            asked.pid,
            program.display(),
            HAND_OVER_WAIT.as_secs(),
            log.display()
        )),
        None => Handing::Fail(format!(
            "sluice's host process, {} (pid {}), was asked to hand over and has not ended or started afresh within {} seconds; see {}",
            asked.naming(),
            asked.pid,
            HAND_OVER_WAIT.as_secs(),
            log.display()
        )),
    }
}

/// `sluice hand-over`'s look after it asked `asked` to hand over: done
/// where another image answers; a process that ended instead fails it, as
/// does one that has not started afresh once the wait is `past`, naming
/// `program` and the `log`. It never starts a host process.
fn handed_here(
    asked: &Named,
    answered: Option<&Named>,
    lives: bool,
    past: bool,
    program: &Path,
    log: &Path,
) -> Handing {
    match answered {
        Some(n) if n.pid != asked.pid || n.since != asked.since => Handing::Use,
        None if !lives => Handing::Fail(format!(
            "sluice's host process, {} (pid {}), ended when asked to hand over; see {}",
            asked.naming(),
            asked.pid,
            log.display()
        )),
        _ if past => Handing::Fail(format!(
            "sluice's host process, {} (pid {}), was asked to start afresh as {} and did not within {} seconds; see {}",
            asked.naming(),
            asked.pid,
            program.display(),
            HAND_OVER_WAIT.as_secs(),
            log.display()
        )),
        _ => Handing::Wait,
    }
}

/// Why a command starts no host process where none answers and the host's
/// settings at `settings` say `[daemon] managed`: the socket, the setting
/// and the log (`the-service-manager-starts-each-resident@d0e66e466414`).
fn managed_refusal(paths: &Paths, settings: Option<&Path>) -> String {
    format!(
        "sluice's host process answers on no socket at {}; the host's service manager runs sluice daemon ([daemon] managed in {}); see {}",
        paths.socket.display(),
        settings.unwrap_or(Path::new("")).display(),
        paths.log().display()
    )
}

/// What a command does at a look after it started the host process.
#[derive(Debug, PartialEq, Eq)]
enum Starting {
    /// It answers.
    Answered,
    /// It looks again.
    Wait,
    /// It fails, in these words.
    Fail(String),
}

/// At a look after it started the host process, a command uses it once it
/// `answered`. A process that `ended` at its start, refusing the host's
/// settings among it, is said at once, in what it `said` in its log, rather
/// than waited for; one that ended well found another answering, which a
/// later look finds. Once the start's wait is `past`, it fails. Each
/// failure names the `log`.
fn starting(
    answered: bool,
    ended: Option<std::process::ExitStatus>,
    past: bool,
    log: &Path,
    said: impl FnOnce() -> String,
) -> Starting {
    if answered {
        return Starting::Answered;
    }
    if let Some(ended) = ended.filter(|e| !e.success()) {
        let said = said();
        return Starting::Fail(format!(
            "sluice's host process ended at its start ({ended}){}; see {}",
            match said.is_empty() {
                true => String::new(),
                false => format!(": {said}"),
            },
            log.display()
        ));
    }
    match past {
        true => Starting::Fail(format!(
            "sluice's host process did not answer within {} seconds of its start; see {}",
            START_WAIT.as_secs(),
            log.display()
        )),
        false => Starting::Wait,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(version: &str, pid: u32, since: &str) -> Named {
        Named {
            version: version.to_string(),
            revision: "8d41b7c".to_string(),
            build: "rustc 1.99.1 for aarch64-apple-darwin".to_string(),
            pid,
            since: since.to_string(),
            asked_only: false,
            daemon: false,
            program: None,
        }
    }

    /// A newer command has an older host process hand over; an older or an
    /// equal one uses it as it is
    /// (`never-break-an-existing-client@ed293965fc5c`), as does a command
    /// older than the newest sluice that has run; where none answers, a
    /// command starts one. Where one answers, a command uses it whatever
    /// the host's settings say of the service manager, which only a start
    /// reads (`a_managed_host_starts_no_host_process`).
    #[test]
    fn a_command_hands_over_only_an_older_host_process() {
        let older = named("0.71.0", 7, "2026-11-07T00:00:00Z");
        let newer = named("9.0.0", 7, "2026-11-07T00:00:00Z");
        let never = || -> bool { panic!("the newest is read only for a hand-over") };
        let v = |text: &str| Version::parse(text);
        let own = v("0.72.0");
        assert_eq!(
            reaching(Some(&older), own.as_ref(), || false),
            Reach::HandOver
        );
        assert_eq!(reaching(Some(&older), own.as_ref(), || true), Reach::Use);
        assert_eq!(reaching(Some(&newer), own.as_ref(), never), Reach::Use);
        assert_eq!(
            reaching(Some(&older), v("0.71.0").as_ref(), never),
            Reach::Use
        );
        assert_eq!(reaching(None, own.as_ref(), never), Reach::Start);
        // A command of no version asks no host process to hand over, of a
        // version or of none, and starts one where none answers.
        assert_eq!(reaching(Some(&older), None, never), Reach::Use);
        assert_eq!(
            reaching(Some(&named("", 7, "2026-11-07T00:00:00Z")), None, never),
            Reach::Use
        );
        assert_eq!(reaching(None, None, never), Reach::Start);
    }

    /// After its ask, a newer command uses the image started afresh in
    /// place (the same pid, a later `since`) or a process started in the
    /// older one's place (another pid); it waits while the older one
    /// finishes its rounds, past a start's ten seconds, and starts its own
    /// once that one has ended with none answering; at the end of the
    /// hand-over's wait it fails naming the log.
    #[test]
    fn a_newer_command_waits_out_a_hand_over_and_uses_what_follows() {
        let asked = named("0.71.0", 7, "2026-11-07T00:00:00Z");
        let (program, log) = (Path::new("/bin/sluice"), Path::new("/state/host/log"));
        let afresh = named("0.72.0", 7, "2026-11-08T00:00:00Z");
        let other = named("0.72.0", 8, "2026-11-08T00:00:00Z");
        assert_eq!(
            handing(&asked, Some(&afresh), true, false, program, log),
            Handing::Use
        );
        assert_eq!(
            handing(&asked, Some(&other), true, true, program, log),
            Handing::Use
        );
        assert!(HAND_OVER_WAIT > START_WAIT, "longer than a start");
        assert_eq!(
            handing(&asked, None, true, false, program, log),
            Handing::Wait
        );
        assert_eq!(
            handing(&asked, Some(&asked), true, false, program, log),
            Handing::Wait
        );
        assert_eq!(
            handing(&asked, None, false, false, program, log),
            Handing::Start
        );
        for answered in [None, Some(&asked)] {
            let Handing::Fail(words) = handing(&asked, answered, true, true, program, log) else {
                panic!("{answered:?}: no failure past the wait");
            };
            assert!(words.contains("/state/host/log"), "{words}");
            assert!(words.contains("pid 7"), "{words}");
        }
    }

    /// For a new package, `sluice hand-over` is done once another image
    /// answers; a host process that ended instead, or that has not started
    /// afresh by the end of the wait, fails it naming the log; it never
    /// starts one.
    #[test]
    fn sluice_hand_over_is_done_once_another_image_answers() {
        let asked = named("0.71.0", 7, "2026-11-07T00:00:00Z");
        let (program, log) = (Path::new("/bin/sluice"), Path::new("/state/host/log"));
        let afresh = named("0.72.0", 7, "2026-11-08T00:00:00Z");
        assert_eq!(
            handed_here(&asked, Some(&afresh), true, false, program, log),
            Handing::Use
        );
        assert_eq!(
            handed_here(&asked, Some(&asked), true, false, program, log),
            Handing::Wait
        );
        assert_eq!(
            handed_here(&asked, None, true, false, program, log),
            Handing::Wait
        );
        let Handing::Fail(ended) = handed_here(&asked, None, false, false, program, log) else {
            panic!("an ended process is no hand-over");
        };
        assert!(
            ended.contains("ended when asked to hand over") && ended.contains("/state/host/log")
        );
        let Handing::Fail(late) = handed_here(&asked, Some(&asked), true, true, program, log)
        else {
            panic!("no failure past the wait");
        };
        assert!(
            late.contains("/bin/sluice") && late.contains("/state/host/log"),
            "{late}"
        );
    }

    /// An error the host process answers a hand-over with fails the command
    /// at once, in its words, before any wait; any other answer, or none,
    /// goes on.
    #[test]
    fn a_refused_hand_over_fails_in_its_words() {
        let failed = refused(Ok(Answer::Error("no hand-over to sluice 0.72.0".into())));
        assert_eq!(
            format!("{:#}", failed.unwrap_err()),
            "no hand-over to sluice 0.72.0"
        );
        assert!(refused(Ok(Answer::Ok)).is_ok());
        assert!(refused(Err(anyhow!("the connection closed"))).is_ok());
    }

    /// The paths of a state folder and a user's directory under `dir`.
    fn paths_in(dir: &Path) -> Paths {
        Paths::of(&dir.join("state"), &dir.join("user")).unwrap()
    }

    /// A folder of the test's own under the kit's state folder.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(state: &Path, name: &str) -> Scratch {
            let dir = state.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(std::fs::canonicalize(&dir).unwrap())
        }
    }

    /// `the-service-manager-starts-each-resident@d0e66e466414`: a command
    /// that finds no host process answering where the service manager keeps
    /// `sluice daemon` starts none, and says why, naming the socket, the
    /// setting and the log.
    #[test]
    fn a_managed_host_starts_no_host_process() {
        crate::in_kit(|kit, _| {
            let dir = Scratch::new(kit.state(), "managed");
            let paths = paths_in(&dir.0);
            let settings = dir.0.join("config.toml");
            std::fs::write(&settings, "[daemon]\nmanaged = true\n").unwrap();
            assert!(crate::instance::managed(Some(&settings)));
            let words = managed_refusal(&paths, Some(&settings));
            for said in [
                paths.socket.display().to_string(),
                "service manager runs sluice daemon".to_string(),
                format!("[daemon] managed in {}", settings.display()),
                paths.log().display().to_string(),
            ] {
                assert!(words.contains(&said), "{said:?} not in {words}");
            }
        })
    }

    /// A host process of `version` that answers on `socket` until the test
    /// ends, `said` on standard error to each request.
    fn answers_on(socket: &Path, version: &str, said: &'static str) {
        std::fs::create_dir_all(socket.parent().unwrap()).unwrap();
        let listener = std::os::unix::net::UnixListener::bind(socket).unwrap();
        let named = named(version, 7, "2026-12-28T00:00:00Z");
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut writer = stream;
                if receive::<Hello>(&mut reader).is_err() || send(&mut writer, &named).is_err() {
                    continue;
                }
                if receive::<Request>(&mut reader).is_ok() {
                    let output = Output {
                        stderr: vec![said.into()],
                        ..Output::default()
                    };
                    let _ = send(&mut writer, &Answer::Output(output));
                }
            }
        });
    }

    /// The hook asks on its own socket, and so needs no other; a host
    /// process of an older sluice, which has none, is asked on its one
    /// socket, so a write is judged there too.
    #[test]
    fn the_hook_asks_on_its_own_socket_and_an_older_host_on_its_one() {
        crate::in_kit(|kit, _| {
            let client = |name: &str| {
                let dir = kit.state().join(name);
                Client {
                    program: dir.join("no-such-sluice"),
                    paths: paths_in(&dir),
                    version: Version::parse("0.147.0"),
                    env: Vec::new(),
                }
            };
            let asked = Request::ReferenceTransaction {
                folder: "/w".into(),
                git_dir: None,
                by: "git commit".into(),
                lines: String::new(),
            };
            let own = client("a");
            answers_on(&own.paths.hook, "0.147.0", "the hook's own");
            // What lies at the other socket's path in a run on Linux.
            std::fs::write(&own.paths.socket, "").unwrap();
            let said = own.judged(&asked).unwrap();
            assert_eq!(said.stderr, ["the hook's own"]);

            let older = client("b");
            answers_on(&older.paths.socket, "0.147.0", "the one socket");
            let said = older.judged(&asked).unwrap();
            assert_eq!(said.stderr, ["the one socket"]);
        })
    }

    /// The hook of a newer sluice has no host process hand over: an older one,
    /// with a socket for the hook or with none, is sent the transaction and
    /// nothing else.
    #[test]
    fn a_hook_has_no_host_process_hand_over() {
        crate::in_kit(|kit, _| {
            let asked = Request::ReferenceTransaction {
                folder: "/w".into(),
                git_dir: None,
                by: "git branch -D unit/a".into(),
                lines: String::new(),
            };
            for name in ["own-socket", "one-socket"] {
                let dir = kit.state().join(name);
                let client = Client {
                    program: dir.join("no-such-sluice"),
                    paths: paths_in(&dir),
                    version: Version::parse("9.0.0"),
                    env: Vec::new(),
                };
                let at = match name {
                    "own-socket" => &client.paths.hook,
                    _ => &client.paths.socket,
                };
                std::fs::create_dir_all(at.parent().unwrap()).unwrap();
                let listener = std::os::unix::net::UnixListener::bind(at).unwrap();
                let named = named("0.147.0", 7, "2026-12-28T00:00:00Z");
                let (heard, hears) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    for stream in listener.incoming().flatten() {
                        let mut reader = BufReader::new(stream.try_clone().unwrap());
                        let mut writer = stream;
                        let _ = receive::<Hello>(&mut reader);
                        let _ = send(&mut writer, &named);
                        while let Ok(request) = receive::<Request>(&mut reader) {
                            let _ = heard.send(request);
                            let _ = send(&mut writer, &Answer::Output(Output::default()));
                        }
                    }
                });
                let output = client.judged(&asked).unwrap();
                assert_eq!(output.code, 0, "{name}");
                assert!(output.stderr.is_empty(), "{name}: {output:?}");
                let first = hears.recv().unwrap();
                assert!(
                    matches!(first, Request::ReferenceTransaction { .. }),
                    "{name}: {first:?}"
                );
                assert!(hears.try_recv().is_err(), "{name}: asked more than once");
                assert!(!client.paths.log().exists(), "{name}: one was started");
            }
        })
    }

    /// The hook of a sandboxed run's git asks at the run's own door, and
    /// asks again while a host process that starts afresh opens it again;
    /// where nothing comes to answer there its write is refused, and no host
    /// process is asked or started elsewhere. A check with a host process of
    /// its own asks that one.
    #[test]
    fn a_sandboxed_runs_hook_asks_at_its_door_alone() {
        crate::in_kit(|kit, _| {
            let client = |name: &str, told: &dyn Fn(&Paths) -> OsString| {
                let dir = kit.state().join(name);
                let paths = paths_in(&dir);
                Client {
                    program: dir.join("no-such-sluice"),
                    env: vec![(crate::credentials::DOOR_VAR.into(), told(&paths))],
                    paths,
                    version: Version::parse("0.147.0"),
                }
            };
            let asked = Request::ReferenceTransaction {
                folder: "/w".into(),
                git_dir: None,
                by: "git".into(),
                lines: String::new(),
            };
            let door = kit.state().join("d.sock");
            let its = |paths: &Paths| std::env::join_paths([&paths.hook, &door]).unwrap();
            let run = client("a", &its);
            answers_on(&run.paths.hook, "0.147.0", "the common one");
            let short = Duration::from_millis(1);
            let e = run.judged_at(&door, &asked, short).unwrap_err();
            assert!(format!("{e:#}").contains("d.sock"), "{e:#}");

            let late = door.clone();
            let opens = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(200));
                // One that closes each connection, as a door of a host process
                // that does not answer yet.
                let early = std::os::unix::net::UnixListener::bind(&late).unwrap();
                drop(early.accept().unwrap());
                std::fs::remove_file(&late).unwrap();
                drop(early);
                answers_on(&late, "0.147.0", "the run's door");
            });
            assert_eq!(run.judged(&asked).unwrap().stderr, ["the run's door"]);
            opens.join().unwrap();

            let other = Path::new("/another/hosts.sock");
            let own = client("b", &|_| std::env::join_paths([other, &door]).unwrap());
            answers_on(&own.paths.hook, "0.147.0", "the check's own");
            assert_eq!(own.judged(&asked).unwrap().stderr, ["the check's own"]);
        })
    }

    /// In a run a command looks for the host process at the state folder that
    /// the run is told of; at the check's own, where the check sets one or has
    /// a home of its own.
    #[test]
    fn a_command_in_a_run_finds_its_hosts_moved_state_folder() {
        crate::in_kit(|kit, _| {
            let dir = Scratch::new(kit.state(), "told").0;
            let (home, moved, own) = (dir.join("home"), dir.join("moved"), dir.join("own"));
            let told = std::env::join_paths([&home, &moved]).unwrap();
            let state = |vars: &[(&str, &Path)]| {
                let mut env = vec![
                    (crate::credentials::STATE_VAR.into(), told.clone()),
                    (
                        crate::profiles::places::USER_SCRATCH_VAR.into(),
                        dir.join("u").into_os_string(),
                    ),
                ];
                env.extend(vars.iter().map(|(k, v)| (k.into(), v.into())));
                let client = Client::new(Path::new("/no-such-sluice"), env).unwrap();
                client.paths().state.clone()
            };
            assert_eq!(state(&[("HOME", &home)]), moved.join("sluice"));
            assert_eq!(
                state(&[("HOME", &home), ("XDG_STATE_HOME", &own)]),
                own.join("sluice")
            );
            assert_eq!(state(&[("HOME", &own)]), own.join(".local/state/sluice"));
        })
    }

    /// Inside a run a command is told at once that the run reaches no
    /// `sluice host`, by the socket's path, and starts none. The hook of a
    /// host process with no socket for it is told so too, and its write is
    /// refused.
    #[test]
    fn a_command_kept_from_the_socket_says_so_and_starts_no_host() {
        crate::in_kit(|kit, _| {
            let dir = kit.state().join("c");
            let c = Client {
                program: dir.join("no-such-sluice"),
                paths: paths_in(&dir),
                version: Version::parse("0.147.0"),
                env: Vec::new(),
            };
            std::fs::write(&c.paths.socket, "").unwrap();
            let at = c.paths.socket.display().to_string();
            let hook = Request::ReferenceTransaction {
                folder: "/w".into(),
                git_dir: None,
                by: "git commit".into(),
                lines: String::new(),
            };
            for failed in [
                c.answering().map(drop),
                c.reach().map(drop),
                c.reach_running().map(drop),
                c.judged(&hook).map(drop),
            ] {
                let said = format!("{:#}", failed.unwrap_err());
                assert!(said.contains(&at), "{said}");
                assert!(said.contains("run the command outside the run"), "{said}");
            }
            assert!(!c.paths.log().exists(), "it started a host process");
            // Each system's word for it, on every system.
            use nix::errno::Errno;
            let kept = |e: Errno| {
                let e = std::io::Error::from_raw_os_error(e as i32);
                kept_from(&c.paths.socket, &e)
            };
            for word in [Errno::EPERM, Errno::ECONNREFUSED, Errno::ENOTSOCK] {
                assert!(kept(word), "{word}");
            }
            assert!(!kept(Errno::ENOENT));
        })
    }

    /// A read starts no sluice host (`a-read-of-sluice-changes-nothing`): a
    /// read's way to the host process gives none where none answers, and
    /// starts none: it takes no start lock and writes no log. What it says
    /// names `sluice daemon`, or the service manager where the host's
    /// settings say `[daemon] managed`. A read that a host answers is
    /// `a_read_beside_a_host_changes_nothing` in `tests/end_to_end`.
    #[test]
    fn a_read_reaches_only_a_host_that_answers() {
        crate::in_kit(|kit, _| {
            let dir = Scratch::new(kit.state(), "read");
            let config = dir.0.join("config");
            let client = |config: &Path| Client {
                program: dir.0.join("no-such-sluice"),
                paths: paths_in(&dir.0),
                version: Version::parse("0.72.0"),
                env: vec![("XDG_CONFIG_HOME".into(), config.as_os_str().to_owned())],
            };
            let c = client(&config);
            assert!(c.reach_running().unwrap().is_none(), "one answered");
            assert!(!c.paths.start_lock().exists(), "a read took the start lock");
            assert!(!c.paths.log().exists(), "a read started a host process");
            assert_eq!(c.none_runs(), NONE_RUNS);
            assert!(NONE_RUNS.contains("sluice daemon"), "{NONE_RUNS}");

            std::fs::create_dir_all(config.join("sluice")).unwrap();
            std::fs::write(
                config.join("sluice/config.toml"),
                "[daemon]\nmanaged = true\n",
            )
            .unwrap();
            let words = client(&config).none_runs();
            assert!(words.starts_with("no sluice host runs"), "{words}");
            assert!(
                words.contains("service manager runs sluice daemon"),
                "{words}"
            );
        })
    }

    /// A host process that ends at its start is said at once in what it
    /// said, and one that does not answer within ten seconds of its start
    /// fails the command; each names its log.
    #[test]
    fn a_host_process_that_cannot_start_names_its_log() {
        use std::os::unix::process::ExitStatusExt;
        let log = Path::new("/state/host/log");
        let never = || -> String { panic!("the log is read only for a failed start") };
        assert_eq!(starting(true, None, true, log, never), Starting::Answered);
        assert_eq!(starting(false, None, false, log, never), Starting::Wait);
        // One that ended well found another answering: looked at again.
        let well = std::process::ExitStatus::from_raw(0);
        assert_eq!(
            starting(false, Some(well), false, log, never),
            Starting::Wait
        );
        let failed = std::process::ExitStatus::from_raw(256);
        let Starting::Fail(ended) = starting(false, Some(failed), false, log, || {
            "the settings do not read".into()
        }) else {
            panic!("a failed start waited");
        };
        assert!(ended.contains("ended at its start"), "{ended}");
        assert!(ended.contains("the settings do not read"), "{ended}");
        assert!(ended.contains("/state/host/log"), "{ended}");
        let Starting::Fail(late) = starting(false, None, true, log, never) else {
            panic!("no failure past the wait");
        };
        assert!(
            late.contains("within 10 seconds") && late.contains("/state/host/log"),
            "{late}"
        );
    }

    /// The hand-over a command asks names the command's own executable
    /// resolved through every link, which the older process starts
    /// afresh as.
    #[test]
    fn a_hand_over_names_the_commands_own_executable() {
        crate::in_kit(|kit, _| {
            let dir = Scratch::new(kit.state(), "program");
            let real = dir.0.join("sluice-real");
            std::fs::write(&real, "").unwrap();
            let link = dir.0.join("sluice");
            std::os::unix::fs::symlink(&real, &link).unwrap();
            let env = vec![
                (
                    OsString::from("XDG_STATE_HOME"),
                    dir.0.join("state").into_os_string(),
                ),
                (
                    OsString::from(crate::profiles::places::USER_SCRATCH_VAR),
                    dir.0.join("user").into_os_string(),
                ),
            ];
            let client = Client::new(&link, env).unwrap();
            assert_eq!(
                client.hand_over(),
                Request::HandOver {
                    program: Some(real),
                    ends: false
                }
            );
        })
    }

    /// A connection to a host process of `version` whose side of the
    /// connection `host` runs on its own thread with the request it reads.
    fn connected(
        version: &str,
        host: impl FnOnce(UnixStream, Request) + Send + 'static,
    ) -> (Connection, std::thread::JoinHandle<()>) {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let host = std::thread::spawn(move || {
            let mut reader = BufReader::new(theirs.try_clone().unwrap());
            let request = receive::<Request>(&mut reader).unwrap();
            host(theirs, request);
        });
        let c = Connection {
            reader: BufReader::new(ours.try_clone().unwrap()),
            writer: ours,
            named: named(version, 7, "2026-11-22T00:00:00Z"),
            follows: None,
        };
        (c, host)
    }

    /// A read whose host process closes the connection at its ask fails
    /// saying the host process ended before it answered, which `main` says
    /// as sluice's host process not answering and exits 3 for; one whose
    /// host process answers with an error fails in its words, naming that
    /// host process's version.
    #[test]
    fn a_read_its_host_process_does_not_answer_says_so() {
        let ask = Request::Status {
            folder: PathBuf::from("/w/a"),
            caller: Default::default(),
            target: Some("main".into()),
            all: false,
            json: true,
            branch: None,
        };
        let (mut closed, host) = connected("0.72.0", |theirs, _| drop(theirs));
        let failed = closed.output(&ask, None).unwrap_err();
        host.join().unwrap();
        assert!(
            format!("{failed:#}")
                .contains("sluice's host process, sluice 0.72.0 (pid 7), ended before it answered"),
            "{failed:#}"
        );
        let words = "sluice 0.72.0 asked what this host process, sluice 9.9.9, does not know";
        let (mut older, host) = connected("9.9.9", move |mut theirs, request| {
            assert!(matches!(request, Request::Status { .. }), "{request:?}");
            send(&mut theirs, &Answer::Error(words.into())).unwrap();
        });
        let failed = older.output(&ask, None).unwrap_err();
        host.join().unwrap();
        assert!(
            format!("{failed:#}")
                .contains(&format!("sluice 9.9.9 (pid 7), did not answer: {words}")),
            "{failed:#}"
        );
    }

    /// An ask whose host process reads it and does not answer within its
    /// deadline fails as an [`Unanswered`], naming the host process and
    /// the deadline.
    #[test]
    fn an_ask_past_its_deadline_is_unanswered() {
        let ask = Request::Protected {
            folder: PathBuf::from("/w/a"),
            json: true,
        };
        let (done, waiting) = std::sync::mpsc::channel::<()>();
        let (mut slow, host) = connected("0.72.0", move |theirs, request| {
            assert!(matches!(request, Request::Protected { .. }), "{request:?}");
            let _ = waiting.recv();
            drop(theirs);
        });
        let failed = slow
            .output(&ask, Some(Duration::from_millis(50)))
            .unwrap_err();
        done.send(()).unwrap();
        host.join().unwrap();
        assert_eq!(
            failed.downcast_ref::<Unanswered>(),
            Some(&Unanswered {
                within: Duration::from_millis(50),
                sluice: "sluice 0.72.0".into(),
                pid: 7,
            }),
            "{failed:#}"
        );
        assert_eq!(
            failed.to_string(),
            "sluice's host process, sluice 0.72.0 (pid 7), did not answer within 50 ms"
        );
    }

    /// branch-reads' "Something that lasts says so every ten seconds": a
    /// client bounds its wait for each line, and never the whole. A wait's
    /// step, and an act, that last longer than the bound are answered, each
    /// line said; a host process that gives no line within it ends the ask,
    /// which says so.
    #[test]
    fn a_client_bounds_the_wait_for_a_line() {
        let wait = || Request::Wait {
            folder: PathBuf::from("/w/a"),
            caller: Default::default(),
            wait: super::super::protocol::WaitAsk::default(),
        };
        let done = Output {
            stdout: "#7 landed\n".into(),
            stderr: Vec::new(),
            code: 0,
            pass: None,
        };
        // Six lines a quarter of a second apart, under a bound of one second.
        let slowly = |answer: Answer| {
            move |mut theirs: UnixStream, _: Request| {
                for n in 1..=6 {
                    std::thread::sleep(Duration::from_millis(250));
                    send(&mut theirs, &Answer::Stderr(format!("line {n}"))).unwrap();
                }
                send(&mut theirs, &answer).unwrap();
            }
        };
        let within = Duration::from_secs(1);
        let lines: Vec<String> = (1..=6).map(|n| format!("line {n}")).collect();

        let ended = super::super::protocol::WaitStep::Ended(done.clone());
        let (mut slow, host) = connected("0.72.0", slowly(Answer::Waited(ended.clone())));
        let mut said = Vec::new();
        let step = slow
            .waited(&wait(), within, &mut |line| said.push(line.to_string()))
            .expect("the wait goes on past the bound");
        host.join().unwrap();
        assert_eq!((step, said), (ended, lines.clone()));

        let act = Request::Protected {
            folder: PathBuf::from("/w/a"),
            json: true,
        };
        let (mut slow, host) = connected("0.72.0", slowly(Answer::Output(done)));
        let output = slow.output(&act, Some(within)).expect("the act is made");
        host.join().unwrap();
        assert_eq!(output.stderr, lines);

        // A host process that hangs.
        let (done, waiting) = std::sync::mpsc::channel::<()>();
        let (mut hangs, host) = connected("0.72.0", move |theirs, _| {
            let _ = waiting.recv();
            drop(theirs);
        });
        let failed = hangs
            .waited(&wait(), Duration::from_millis(50), &mut |_| {})
            .unwrap_err();
        done.send(()).unwrap();
        host.join().unwrap();
        assert_eq!(
            failed.to_string(),
            "sluice's host process, sluice 0.72.0 (pid 7), gave no line within 50ms"
        );

        // What lasts is bounded by itself, each line by more than the ten
        // seconds between two; a read, answered in one line, is not.
        for lasts in [submit_ask("main", false), wait()] {
            assert_eq!(line_within(&lasts), Some(LINE_WITHIN));
        }
        assert!(LINE_WITHIN > super::super::changes::STILL_MAKING);
        let read = Request::Status {
            folder: PathBuf::from("/w/a"),
            caller: Default::default(),
            target: None,
            all: false,
            json: true,
            branch: None,
        };
        assert_eq!(line_within(&read), None);
    }

    /// A subscription's client bounds its wait for a line too: lines that
    /// say only that the host process lives keep it past the bound and are
    /// given to no reader, and a host process that gives none within it
    /// hangs, which is said.
    #[test]
    fn a_subscription_bounds_the_wait_for_a_line() {
        use super::super::protocol::SubscriptionLine;
        let subscribe = || Request::Subscribe {
            folders: Vec::new(),
            alive: true,
        };
        let (done, waiting) = std::sync::mpsc::channel::<()>();
        let (mut c, host) = connected("0.72.0", move |mut theirs, _| {
            for n in 1..=6 {
                std::thread::sleep(Duration::from_millis(250));
                send(&mut theirs, &SubscriptionLine::Alive(n)).unwrap();
            }
            let told = serde_json::json!({ "folder": "/r" });
            send(&mut theirs, &SubscriptionLine::State(told)).unwrap();
            let _ = waiting.recv();
            drop(theirs);
        });
        send(&mut c.writer, &subscribe()).unwrap();
        c.follows = Some((Duration::from_secs(1), Instant::now()));
        assert_eq!(c.line(Some(Duration::from_millis(400))).unwrap(), None);
        assert_eq!(
            c.line(None).unwrap(),
            Some(SubscriptionLine::State(
                serde_json::json!({ "folder": "/r" })
            ))
        );
        let failed = c.line(None).unwrap_err();
        done.send(()).unwrap();
        host.join().unwrap();
        assert_eq!(
            failed.to_string(),
            "sluice's host process, sluice 0.72.0 (pid 7), gave no line within 1s"
        );
    }

    /// A submit asked of `branch` from `/w/a`, not waiting, or a read of
    /// its status.
    fn submit_ask(branch: &str, status: bool) -> Request {
        Request::Submit {
            folder: PathBuf::from("/w/a"),
            caller: Default::default(),
            submit: super::super::protocol::SubmitAsk {
                branch: branch.into(),
                no_wait: true,
                json: true,
                status,
                ..Default::default()
            },
        }
    }

    /// A submit whose host process sends `stderr` lines while it makes the
    /// change says each on standard error as it comes, and gives the
    /// `submitted` answer that follows
    /// (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change`).
    #[test]
    fn a_submit_says_each_line_before_its_answer() {
        let answer = super::super::protocol::Submitted {
            output: Output {
                stdout: "{\"id\":4}\n".into(),
                stderr: Vec::new(),
                code: 0,
                pass: None,
            },
            wait: None,
            queued: false,
        };
        let sent = answer.clone();
        let (c, host) = connected("0.72.0", move |mut theirs, request| {
            assert!(matches!(request, Request::Submit { .. }), "{request:?}");
            for since in [10, 20] {
                let line = format!(
                    "waiting: sluice host is making the submit ({since}s since it was asked)"
                );
                send(&mut theirs, &Answer::Stderr(line)).unwrap();
            }
            send(&mut theirs, &Answer::Submitted(sent)).unwrap();
        });
        let mut err = Vec::new();
        let got = c.submitted(&submit_ask("main", false), &mut err).unwrap();
        host.join().unwrap();
        assert_eq!(got, answer);
        assert_eq!(
            String::from_utf8(err).unwrap(),
            "waiting: sluice host is making the submit (10s since it was asked)\n\
             waiting: sluice host is making the submit (20s since it was asked)\n"
        );
    }

    /// A submit whose host process reads its ask and closes the connection
    /// before its answer fails as [`Unsettled`]: its submission's state is
    /// unknown, never refused, and `sluice status <branch>` reads it
    /// (`a-submit-whose-answer-is-not-read-says-its-submission-is-unknown`).
    /// A read of a submission's status, which makes nothing, fails as a
    /// read does.
    #[test]
    fn a_submit_whose_answer_is_not_read_says_its_submission_is_unknown() {
        let (c, host) = connected("0.72.0", |theirs, _| drop(theirs));
        let failed = c
            .submitted(&submit_ask("main", false), &mut std::io::sink())
            .unwrap_err();
        host.join().unwrap();
        let unsettled = failed.downcast_ref::<Unsettled>().expect("unsettled");
        assert_eq!(unsettled.settles(), "sluice status main");
        let words = failed.to_string();
        assert!(
            words.starts_with("the submission's state is unknown: sluice's host process, sluice 0.72.0 (pid 7), was asked the submit, and its answer could not be read: "),
            "{words}"
        );
        assert!(
            words.ends_with("`sluice status main` reads whether it was"),
            "{words}"
        );
        assert!(!words.contains("refused"), "{words}");

        let (c, host) = connected("0.72.0", |theirs, _| drop(theirs));
        let failed = c
            .submitted(&submit_ask("main", true), &mut std::io::sink())
            .unwrap_err();
        host.join().unwrap();
        assert!(failed.downcast_ref::<Unsettled>().is_none(), "{failed:#}");
        assert!(
            format!("{failed:#}")
                .contains("sluice's host process, sluice 0.72.0 (pid 7), ended before it answered"),
            "{failed:#}"
        );
    }

    /// A change's output whose host process sends `stderr` lines before it
    /// holds those lines first among its lines of standard error.
    #[test]
    fn a_changes_lines_before_its_output_come_first() {
        let (mut c, host) = connected("0.72.0", |mut theirs, _| {
            send(&mut theirs, &Answer::Stderr("waiting: one".into())).unwrap();
            let output = Output {
                stdout: "withdrawn\n".into(),
                stderr: vec!["its own".into()],
                code: 0,
                pass: None,
            };
            send(&mut theirs, &Answer::Output(output)).unwrap();
        });
        let ask = Request::Withdraw {
            folder: PathBuf::from("/w/a"),
            caller: Default::default(),
            id: 4,
            by: "operator".into(),
            json: false,
            branch: None,
        };
        let got = c.output(&ask, None).unwrap();
        host.join().unwrap();
        assert_eq!(got.stdout, "withdrawn\n");
        assert_eq!(got.stderr, ["waiting: one", "its own"]);
    }

    /// A session's command whose host process sends a line of its output
    /// and then closes the connection before its `output` fails, saying the
    /// host process ended before the command did, which `main` exits 3 for;
    /// what it sent is written first.
    #[test]
    fn a_command_whose_host_process_ends_before_its_output_says_so() {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let host = std::thread::spawn(move || {
            let mut theirs = theirs;
            send(&mut theirs, &Answer::Stdout("running\n".into())).unwrap();
        });
        let mut c = Connection {
            reader: BufReader::new(ours.try_clone().unwrap()),
            writer: ours,
            named: named("0.72.0", 7, "2026-11-07T00:00:00Z"),
            follows: None,
        };
        host.join().unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let failed = c.relay(&mut out, &mut err).unwrap_err();
        assert_eq!(String::from_utf8(out).unwrap(), "running\n");
        assert!(
            format!("{failed:#}").contains(
                "sluice's host process, sluice 0.72.0 (pid 7), ended before the command did"
            ),
            "{failed:#}"
        );
    }

    /// A host process of the pid `pid` that reads one request, answers it
    /// with `answers` and closes its connection; the request it read.
    fn answering(pid: u32, answers: Vec<Answer>) -> (Connection, std::thread::JoinHandle<Request>) {
        let (ours, mut theirs) = UnixStream::pair().unwrap();
        let host = std::thread::spawn(move || {
            let mut reader = BufReader::new(theirs.try_clone().unwrap());
            let request = receive::<Request>(&mut reader).unwrap();
            for answer in &answers {
                send(&mut theirs, answer).unwrap();
            }
            request
        });
        let c = Connection {
            reader: BufReader::new(ours.try_clone().unwrap()),
            writer: ours,
            named: named("0.72.0", pid, "2026-12-20T00:00:00Z"),
            follows: None,
        };
        (c, host)
    }

    fn exits(code: i32, stdout: &str) -> Answer {
        Answer::Output(Output {
            stdout: stdout.into(),
            code,
            ..Default::default()
        })
    }

    /// A drain whose host process starts afresh asks the same process
    /// again, without closing the host again, and goes on with its wait.
    #[test]
    fn a_drain_goes_on_after_a_hand_over() {
        let (first, asked) = answering(7, vec![Answer::Stdout("waiting for 1 check:\n".into())]);
        let (second, again) = answering(7, vec![exits(0, "no check is left on this host\n")]);
        let mut second = Some(second);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = drained(
            first,
            (true, false),
            &mut |pid| {
                assert_eq!(pid, 7);
                Ok(second.take())
            },
            &|| false,
            &mut out,
            &mut err,
        )
        .unwrap();
        assert_eq!(code, 0);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "waiting for 1 check:\nno check is left on this host\n"
        );
        let request = |close| Request::Drain {
            close,
            wait: true,
            json: false,
        };
        assert_eq!(asked.join().unwrap(), request(true));
        assert_eq!(again.join().unwrap(), request(false));
    }

    /// A drain whose host process ended, with another in its place or none,
    /// fails saying that its checks ended with it, and never that none is
    /// left.
    #[test]
    fn a_drain_whose_host_process_ended_never_says_none_is_left() {
        let (c, host) = answering(7, vec![Answer::Stdout("waiting for 1 check:\n".into())]);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let failed = drained(
            c,
            (true, false),
            &mut |_| Ok(None),
            &|| false,
            &mut out,
            &mut err,
        )
        .unwrap_err()
        .to_string();
        host.join().unwrap();
        assert!(failed.contains("(pid 7), ended"), "{failed}");
        assert!(failed.contains("ended with it"), "{failed}");
        let said = String::from_utf8(out).unwrap() + &failed;
        assert!(!said.contains("no check is left"), "{said}");
    }

    /// Ctrl-C on a drain ends its wait alone: it exits 130, says that the
    /// host stays drained and what opens it, and asks no host process more.
    #[test]
    fn a_drain_stopped_says_the_host_stays_drained() {
        let (c, host) = answering(7, vec![Answer::Stdout("waiting for 1 check:\n".into())]);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = drained(
            c,
            (true, false),
            &mut |_| panic!("a stopped drain asks again"),
            &|| true,
            &mut out,
            &mut err,
        )
        .unwrap();
        host.join().unwrap();
        assert_eq!(code, crate::STOPPED);
        let err = String::from_utf8(err).unwrap();
        assert!(err.contains("stays drained"), "{err}");
        assert!(err.contains("`sluice undrain` opens it"), "{err}");
    }

    /// A `sluice exec` of `main` from `/w/a`.
    fn exec_ask() -> Request {
        super::super::commands::tests::exec_request()
    }

    /// Under a service manager, a check that never started sends the same
    /// request to the next host process, however often the service
    /// restarts, says once that it waits, and exits with its result.
    #[test]
    fn a_waiting_check_asks_the_next_host_process() {
        let (first, one) = answering(7, vec![Answer::NotStarted]);
        let (second, two) = answering(8, vec![Answer::NotStarted]);
        let (third, three) = answering(9, vec![exits(1, "failed\n")]);
        let mut next = vec![third, second];
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = commanded(
            first,
            &exec_ask(),
            &mut || {
                let c = next.pop();
                Ok(Next::Waited(Box::new(move || Ok(c))))
            },
            &mut out,
            &mut err,
        )
        .unwrap();
        assert_eq!(code, 1);
        assert_eq!(String::from_utf8(out).unwrap(), "failed\n");
        assert_eq!(
            String::from_utf8(err).unwrap(),
            "sluice: the host process restarts; this check waits for the next one\n"
        );
        for host in [one, two, three] {
            assert_eq!(host.join().unwrap(), exec_ask());
        }
    }

    /// The wait for the next host process ends after three minutes where
    /// none answers, at Ctrl-C at once, and as soon as one answers.
    #[test]
    fn a_waiting_check_gives_up_after_three_minutes() {
        use std::cell::Cell;
        let at = Cell::new(Duration::from_secs(40));
        let (now, pause) = (|| at.get(), |d| at.set(at.get() + d));
        let stopped = Cell::new(false);
        let interrupted = || stopped.get();
        let looks = Looks {
            now: &now,
            pause: &pause,
            interrupted: &interrupted,
        };
        let none = || -> Result<Option<()>> { Ok(None) };
        assert_eq!(NEXT_WAIT, Duration::from_secs(180));
        assert_eq!(looked_for(none, &looks, NEXT_WAIT).unwrap(), Found::None);
        assert_eq!(at.get(), Duration::from_secs(220));
        let mut look = 0;
        let third = || {
            look += 1;
            Ok((look == 3).then_some(look))
        };
        assert_eq!(looked_for(third, &looks, NEXT_WAIT).unwrap(), Found::It(3));
        stopped.set(true);
        assert_eq!(looked_for(none, &looks, NEXT_WAIT).unwrap(), Found::Stopped);

        // What it then says names the socket and the setting.
        let (c, host) = answering(7, vec![Answer::NotStarted]);
        let failed = commanded(
            c,
            &exec_ask(),
            &mut || {
                Ok(Next::Waited(Box::new(|| {
                    bail!("answers on no socket at /s.sock")
                })))
            },
            &mut Vec::new(),
            &mut Vec::new(),
        )
        .unwrap_err();
        host.join().unwrap();
        assert_eq!(failed.to_string(), "answers on no socket at /s.sock");
    }

    /// With no service, a host process that stopped was stopped on purpose:
    /// a check that waited fails, saying that it ended, and starts none.
    #[test]
    fn a_waiting_check_with_no_service_fails() {
        crate::in_kit(|kit, _| {
            let dir = Scratch::new(kit.state(), "no-service");
            let client = Client {
                program: dir.0.join("no-such-sluice"),
                paths: paths_in(&dir.0),
                version: Version::parse("0.72.0"),
                env: vec![("XDG_CONFIG_HOME".into(), dir.0.join("config").into())],
            };
            let (c, host) = answering(7, vec![Answer::NotStarted]);
            let mut err = Vec::new();
            let failed = commanded(
                c,
                &exec_ask(),
                &mut || client.next_host_process(),
                &mut Vec::new(),
                &mut err,
            )
            .unwrap_err();
            host.join().unwrap();
            assert!(
                failed
                    .to_string()
                    .contains("(pid 7), ended before the command did"),
                "{failed}"
            );
            assert!(err.is_empty());
            assert!(!client.paths.start_lock().exists(), "it started one");
        })
    }
}
