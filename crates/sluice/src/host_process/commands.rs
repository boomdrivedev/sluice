//! `sluice host` runs a session's
//! command (`clients-never-fetch-or-start-a-tool@8aa9c57f19b2`,
//! `workers-end-with-their-owner@292e869158d6`,
//! `nothing-detached@f807c7f5fcea`).
//!
//! `sluice exec`, `sluice preview`, `sluice equip` and a worktree's
//! `sluice release` each send their folder, their arguments, their
//! caller's session and their caller's run variables. The connection's task
//! resolves the folder to its repository as a read's is resolved, and runs
//! the command's own code in one call on the pool for blocking work. The
//! call binds the folder as the host holds the repository, with the
//! host's room, and the caller's folder, session and run variables stand
//! for the host process's own on its thread. Each run that the call starts
//! is a worker of `sluice host`.
//!
//! What the command writes on standard output goes to the client as a
//! `stdout` line as it writes it, and each line it says on standard error
//! as a `stderr` line; `output` ends the answer with the exit code. A
//! client that closes its side of the connection before its `output`, as
//! its Ctrl-C does, or that ends, stops the call as Ctrl-C stopped the
//! command: a session's run ends, its slot is given back, and it is
//! recorded as stopped; a wait for a slot stops. What the command says of
//! its stop is sent while the client still reads. A host process that
//! stops ends the call the same way, and sends no `output`: its client
//! reads the closed connection, and says so.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail, Result};
use sluice_seams::RunKind;
use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use super::ask::{Here, Holding, Holds, HostProcess};
use super::pass::Report;
use super::protocol::{Answer, Named, Output, Reading, Request, RoomView};
use super::reads::failed;
use super::room::{Asked, Asker, Shared, Why};
use super::Hosting;
use crate::{Cli, Command};

/// How long `sluice exec`'s call waits between two looks at its run: how
/// soon a run's output reaches its client. Any other command pauses as it
/// paused in its own process, its tick ([`crate::tick`]).
const STREAM: Duration = Duration::from_millis(200);

/// Whether `request` is a session's command that `sluice host` runs.
pub fn is_command(request: &Request) -> bool {
    matches!(
        request,
        Request::Exec { .. }
            | Request::Preview { .. }
            | Request::Equip { .. }
            | Request::ReleaseWorktree { .. }
    )
}

/// What a command's call is given: the caller's folder, session and run
/// variables, whether it asked for JSON, whether its binding is opened from
/// the top of the worktree that holds the folder, and the command as
/// `sluice` parses it from its arguments.
struct Call {
    folder: PathBuf,
    caller: BTreeMap<String, String>,
    run_env: BTreeMap<String, String>,
    /// The command's own telemetry choices.
    otel: crate::telemetry::Choices,
    json: bool,
    /// `sluice equip` equips the worktree that holds its folder, so its
    /// binding is opened from the worktree's top.
    equip: bool,
    cli: Cli,
}

/// The call that `request` asks; `None` for a request that is no
/// session's command.
fn call_of(request: Request) -> Option<Call> {
    let path = |p: PathBuf| p.to_string_lossy().into_owned();
    let (folder, caller, run_env, otel, json, equip, command) = match request {
        Request::Exec {
            folder,
            caller,
            run_env,
            otel,
            branch,
            command,
            worktree,
            json,
            release,
        } => (
            folder,
            caller,
            run_env,
            otel,
            json,
            false,
            Command::Exec {
                branch,
                command,
                worktree: path(worktree),
                json,
                release,
            },
        ),
        Request::Preview {
            folder,
            caller,
            run_env,
            otel,
            branch,
            revision,
            drive,
            wait,
            json,
        } => (
            folder,
            caller,
            run_env,
            otel,
            json,
            false,
            Command::Preview {
                branch,
                revision,
                drive,
                wait,
                json,
            },
        ),
        Request::Equip {
            folder,
            caller,
            run_env,
            otel,
            branch,
            at,
            json,
        } => (
            folder,
            caller,
            run_env,
            otel,
            json,
            true,
            Command::Equip { branch, at, json },
        ),
        Request::ReleaseWorktree {
            folder,
            caller,
            run_env,
            otel,
            worktree,
            accept_failure,
            json,
        } => (
            folder,
            caller,
            run_env,
            otel,
            json,
            false,
            Command::Release {
                name: None,
                worktree: path(worktree),
                accept_failure,
                json,
            },
        ),
        _ => return None,
    };
    // The command's span nests in its caller's trace.
    let trace = crate::telemetry::Caller::read(caller.iter());
    Some(Call {
        folder,
        caller,
        run_env,
        otel,
        json,
        equip,
        cli: Cli {
            command: Some(command),
            json: false,
            worktree: ".".to_string(),
            otel: None,
            otel_service_name: None,
            otel_logs: None,
            otel_logs_limit: None,
            caller: trace,
        },
    })
}

/// Answer the session's command `request` on its connection: the lines it
/// writes as they come, then its `output`; nothing more where the client
/// closed the connection or the host process stops. A panic of the command
/// answers its words.
pub(crate) async fn answer(
    hosting: &Arc<Hosting>,
    request: Request,
    lines: &mut super::Lines,
    writer: &mut tokio::net::unix::OwnedWriteHalf,
) -> Result<()> {
    let said = serde_json::to_string(&request).unwrap_or_default();
    let Some(call) = call_of(request) else {
        return Ok(());
    };
    let json = call.json;
    // `sluice equip` equips the worktree that holds its folder, from any
    // folder of it: its binding is opened from the worktree's top.
    let dir = match call.equip {
        true => {
            let folder = call.folder.clone();
            hosting
                .connected
                .core_caught(move || {
                    crate::profiles::worktree_top(&folder).map_or(folder, PathBuf::from)
                })
                .await
                .unwrap_or_else(|_| call.folder.clone())
        }
        false => call.folder.clone(),
    };
    let repository = match super::reads::resolved(hosting, &dir).await {
        Ok(r) => r,
        Err(words) => return super::send(writer, &Answer::Output(failed(&words, json))).await,
    };
    super::note(hosting, &repository);
    super::log(&format!(
        "sluice host: {}: runs {said}",
        repository.display()
    ));
    // The command's stop token, a child of its connection's: the client's
    // close cancels it, and the host's stop cancels the connection's.
    let stopped = hosting.connected.token().child_token();
    let (sender, sent) = mpsc::unbounded_channel::<Answer>();
    let running = {
        let (held, stopped) = (hosting.clone(), stopped.clone());
        let runtime = tokio::runtime::Handle::current();
        let tasks = hosting.connected.clone();
        hosting.connected.spawn(move |_| async move {
            tasks
                .core_caught(move || run(&held, &repository, &dir, call, sender, stopped, runtime))
                .await
                .unwrap_or_else(|panicked| failed(&format!("the command ended: {panicked}"), json))
        })
    };
    relay(
        writer,
        sent,
        running,
        super::closed(lines),
        hosting.connected.token(),
        &stopped,
        json,
    )
    .await
}

/// Send the command's answers to its client as they come, then its
/// `output`. Where the client closed its side, as its Ctrl-C does, the
/// command's token `stopped` is cancelled, and what it says of its stop
/// still reaches the client with its `output`. Where the client is gone, or
/// the host process stops (`stop`, the parent of `stopped`), the command is
/// stopped and no `output` is sent.
async fn relay(
    writer: &mut (impl tokio::io::AsyncWrite + Unpin),
    mut sent: mpsc::UnboundedReceiver<Answer>,
    mut running: tokio::task::JoinHandle<Output>,
    closed: impl std::future::Future<Output = ()>,
    stop: &CancellationToken,
    stopped: &CancellationToken,
    json: bool,
) -> Result<()> {
    tokio::pin!(closed);
    // Whether the client closed its side, whether it reads no more, and
    // whether the host process stops.
    let (mut shut, mut gone, mut stopping, mut drained) = (false, false, false, false);
    let ran = loop {
        tokio::select! {
            answer = sent.recv(), if !drained => match answer {
                Some(answer) => {
                    if !gone && super::send(writer, &answer).await.is_err() {
                        gone = true;
                        stopped.cancel();
                    }
                }
                None => drained = true,
            },
            ran = &mut running => break ran,
            () = &mut closed, if !shut => {
                shut = true;
                stopped.cancel();
            }
            () = stop.cancelled(), if !stopping => {
                stopping = true;
            }
        }
    };
    if gone || stopping {
        return Ok(());
    }
    while let Ok(answer) = sent.try_recv() {
        super::send(writer, &answer).await?;
    }
    let output = ran.unwrap_or_else(|e| failed(&format!("the command ended: {e}"), json));
    super::send(writer, &Answer::Output(output)).await
}

/// The command's one call: bind the folder as the host holds the
/// repository, and run the command's code with the caller's folder, session
/// and run variables standing for the host process's own, each line it
/// writes sent as it comes. The binding is dropped before it returns.
fn run(
    hosting: &Arc<Hosting>,
    repository: &Path,
    dir: &Path,
    call: Call,
    sender: mpsc::UnboundedSender<Answer>,
    stopped: CancellationToken,
    runtime: tokio::runtime::Handle,
) -> Output {
    let Call {
        folder,
        caller,
        run_env,
        otel,
        json,
        cli,
        ..
    } = call;
    let said = sender.clone();
    let say: Box<dyn FnMut(&str)> = Box::new(move |line| {
        let _ = said.send(Answer::Stderr(line.to_string()));
    });
    let mut out = Streamed {
        sender,
        held: Vec::new(),
    };
    // A command's own telemetry choices choose for it alone; where it chose
    // nothing, the host's telemetry
    // holds (`sluices-telemetry-is-the-hosts-own-setting`).
    let telemetry = (!otel.is_empty()).then(|| {
        let settings =
            crate::instance::Instance::read().unwrap_or_else(|_| hosting.settings.instance());
        crate::telemetry::Settings::choose(
            otel,
            settings.telemetry.as_ref(),
            &crate::profiles::checks::hostname(),
            std::env::vars(),
        )
    });
    let traced = |f: &mut dyn FnMut() -> Result<i32>| match &telemetry {
        Some(settings) => crate::telemetry::scoped(settings, f),
        None => f(),
    };
    let mut call = Some((caller, run_env, cli, runtime, stopped));
    let ran = crate::telemetry::streaming(say, || {
        traced(&mut || {
            let (caller, run_env, cli, runtime, stopped) =
                call.take().expect("the command runs once");
            crate::caller::in_folder(caller, Some(folder.clone()), || {
                crate::profiles::checks::with_run_env(run_env, || -> Result<i32> {
                    let bound = bind(hosting, repository, dir, runtime.clone(), stopped.clone())?;
                    let every = match &cli.command {
                        Some(Command::Exec { .. }) => STREAM,
                        command => crate::tick(command.as_ref()),
                    };
                    let pause = Stopping {
                        stopped,
                        every,
                        runtime,
                    };
                    crate::run(
                        cli,
                        bound.seams(),
                        &bound,
                        &bound.branch,
                        &*bound.pulls,
                        &sluice_core::SystemClock,
                        &pause,
                        &mut out,
                    )
                })
            })
        })
    });
    let _ = out.flush();
    match ran {
        Ok(code) => Output {
            stdout: String::new(),
            stderr: Vec::new(),
            code,
            pass: None,
        },
        Err(e) => failed(&format!("{e:#}"), json),
    }
}

/// Takes `open`, the cloud's ask of a preview of `repository`, as `sluice
/// preview <branch> <revision> --drive <drive>` runs there: on a call on
/// the pool for blocking work apart from the repository's passes, bound as
/// a command's call is, so its wait for room in the host's bound takes
/// turns with sessions' runs and never holds a round. Its pause ends where
/// the host stops, the ask's stop is in the store, or its lease's end
/// passes. Its answer, a refusal with its words among it, goes to the
/// asks.
pub(crate) fn take_ask(hosting: &Arc<Hosting>, repository: PathBuf, open: super::asks::Open) {
    super::log(&format!(
        "sluice host: {}: takes the preview asked as {} of {} at {}",
        repository.display(),
        open.ask.preview,
        open.ask.branch,
        open.ask.revision
    ));
    let held = hosting.clone();
    let tasks = hosting.connected.clone();
    let stopped = hosting.connected.token().child_token();
    let runtime = tokio::runtime::Handle::current();
    hosting.connected.spawn(move |_| async move {
        let (calling, at, asked) = (held.clone(), repository.clone(), open.clone());
        let ran = tasks
            .core_caught(move || take(&calling, &at, &asked, stopped, runtime))
            .await
            .unwrap_or_else(|panicked| Err(format!("the call ended: {panicked}")));
        // A decline commits to the drive's store, which blocks.
        let _ = tasks
            .core_caught(move || held.asks.answered(&repository, &open, ran))
            .await;
    });
}

/// The ask's one call: bind the repository as the host holds it, from its
/// own folder, and run `sluice preview`'s code for the ask, its words kept
/// in a buffer. The binding is dropped before it returns.
fn take(
    hosting: &Arc<Hosting>,
    repository: &Path,
    open: &super::asks::Open,
    stopped: CancellationToken,
    runtime: tokio::runtime::Handle,
) -> std::result::Result<crate::preview::Ran, String> {
    let dir = super::tasks::open_dir(repository);
    crate::caller::in_folder(BTreeMap::new(), Some(dir.clone()), || {
        let bound = bind(hosting, repository, &dir, runtime.clone(), stopped.clone())
            .map_err(|e| format!("{e:#}"))?;
        let pause = Asking {
            stopped,
            every: crate::tick(None),
            runtime,
            asks: hosting.asks.clone(),
            preview: open.ask.preview.clone(),
        };
        let clock = sluice_core::SystemClock;
        let s = sluice_core::Sluice::new(bound.seams(), &clock)
            .as_peer(crate::exec::Host::peer(&bound));
        let mut said: Vec<u8> = Vec::new();
        crate::preview::Ask {
            branch: open.ask.branch.clone(),
            revision: open.ask.revision.clone(),
            drive: Some(open.drive.id().to_owned()),
            asked: Some(open.asked()),
            wait: false,
            json: false,
            host: &bound,
            clock: &clock,
            pause: &pause,
        }
        .take(&s, &mut said)
        .map_err(|e| format!("{e:#}"))
    })
}

/// An ask's call's pause of `every`, ended at once where the host process
/// stops, and ended where the ask's stop is in the store or its lease's
/// end passed.
struct Asking {
    stopped: CancellationToken,
    every: Duration,
    runtime: tokio::runtime::Handle,
    asks: Arc<super::asks::Asks>,
    preview: String,
}

impl crate::Pause for Asking {
    fn pause(&self) -> bool {
        if self.asks.halts(&self.preview) {
            return false;
        }
        let (stopped, every) = (self.stopped.clone(), self.every);
        let ran = self.runtime.block_on(async move {
            tokio::select! {
                biased;
                () = stopped.cancelled() => false,
                () = tokio::time::sleep(every) => !stopped.is_cancelled(),
            }
        });
        ran && !self.asks.halts(&self.preview)
    }
}

/// The binding a command's call runs in: the host's settings as the file
/// holds them now, its runs' parts held of the host's room, its results
/// from the host process's index, and the host process as the call asks it.
fn bind(
    hosting: &Arc<Hosting>,
    repository: &Path,
    dir: &Path,
    runtime: tokio::runtime::Handle,
    stopped: CancellationToken,
) -> Result<crate::profiles::Bound> {
    // A command reads the host's settings as its command read them as
    // it started.
    let settings =
        crate::instance::Instance::read().unwrap_or_else(|_| hosting.settings.instance());
    let bound = crate::profiles::Bound::open_holding(
        dir,
        std::env::current_exe()?,
        settings,
        Arc::new(crate::retry::Policy::command().recording_where_set()),
        &hosting.tokens,
        Some(&hosting.stores),
        &hosting.programs,
    )?;
    Ok(crate::profiles::Bound {
        tests: bound
            .tests
            .with_room(crate::profiles::checks::RoomHandle::Here(
                hosting.room.clone(),
            )),
        state: bound
            .state
            .map(|records| records.reading_results(crate::profiles::records::ResultsFrom::Indexed)),
        host_process: Box::new(Running {
            hosting: hosting.clone(),
            repository: repository.to_path_buf(),
            runtime,
            stopped,
        }),
        ..bound
    })
}

/// What a command writes on standard output, sent to its client a line
/// at a time, and what is left of a line when it flushes.
struct Streamed {
    sender: mpsc::UnboundedSender<Answer>,
    held: Vec<u8>,
}

impl Streamed {
    fn send(&mut self, upto: usize) {
        let text: Vec<u8> = self.held.drain(..upto).collect();
        if !text.is_empty() {
            let _ = self
                .sender
                .send(Answer::Stdout(String::from_utf8_lossy(&text).into_owned()));
        }
    }
}

impl Write for Streamed {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.held.extend_from_slice(buf);
        if let Some(at) = self.held.iter().rposition(|b| *b == b'\n') {
            self.send(at + 1);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.send(self.held.len());
        Ok(())
    }
}

/// A command's pause of `every`, ended at once where its client closed the
/// connection or the host process stops, as Ctrl-C ended the command's own:
/// the command's stop token, and the runtime its pause waits through.
struct Stopping {
    stopped: CancellationToken,
    every: Duration,
    runtime: tokio::runtime::Handle,
}

impl crate::Pause for Stopping {
    /// Waits, through the runtime, for the first of tokio's sleep of
    /// `every` and the stop token's cancel: true where the pause ran its
    /// course, false where the command stops.
    fn pause(&self) -> bool {
        let (stopped, every) = (self.stopped.clone(), self.every);
        self.runtime.block_on(async move {
            tokio::select! {
                biased;
                () = stopped.cancelled() => false,
                () = tokio::time::sleep(every) => !stopped.is_cancelled(),
            }
        })
    }
}

/// The host process as a command's call asks it: a slot of its own room,
/// and the repository's scheduler told of a change.
struct Running {
    hosting: Arc<Hosting>,
    repository: PathBuf,
    runtime: tokio::runtime::Handle,
    stopped: CancellationToken,
}

impl HostProcess for Running {
    fn asked_only(&self) -> bool {
        self.hosting.named.asked_only
    }

    fn note(&self, _: &Here<'_, '_>) -> Result<()> {
        Ok(())
    }

    /// The repository's scheduler told of the change, in place of the
    /// `serve` that the command sent.
    fn serve(&self, _: &Here<'_, '_>) -> Result<()> {
        let _entered = self.runtime.enter();
        super::note(&self.hosting, &self.repository);
        self.hosting.tasks.told(&self.repository);
        let task = self.hosting.tasks.handle(&self.repository);
        if !self.hosting.named.asked_only {
            task.wake();
        }
        Ok(())
    }

    fn reach(&self, _: &Here<'_, '_>) -> Result<()> {
        Ok(())
    }

    fn step(&self, _: &Here<'_, '_>, _: &str) -> Result<serde_json::Value> {
        Err(anyhow!("a session's command runs no round"))
    }

    fn pass(&self, _: &Here<'_, '_>) -> Result<Report> {
        Err(anyhow!("a session's command runs no pass"))
    }

    fn read(&self, _: &Here<'_, '_>, _: bool) -> Result<Reading> {
        Err(anyhow!("a session's command asks no reading"))
    }

    /// A slot of the host's own room, in the order of the run bound: its
    /// wait counted from this ask, and let go where it is held, or where
    /// the call stops.
    fn hold<'a>(
        &'a self,
        _: &Here<'a, '_>,
        _: RunKind,
        _: &str,
        branch: &str,
    ) -> Result<Box<dyn Holding + 'a>> {
        let room = self.hosting.room.clone();
        let waiter = room.lock().wait(&self.repository, Some(branch));
        let changed = room.subscribe();
        Ok(Box::new(Waiting {
            room,
            repository: self.repository.clone(),
            branch: branch.to_string(),
            waiter: Some(waiter),
            said: None,
            changed,
            runtime: self.runtime.clone(),
            stopped: self.stopped.clone(),
        }))
    }

    fn room(&self, _: &Here<'_, '_>) -> Result<Option<(Named, RoomView)>> {
        Ok(Some((
            self.hosting.named.clone(),
            super::view_of(&self.hosting.room)?,
        )))
    }

    fn subscribe<'a>(
        &'a self,
        _: Option<&'a Here<'a, 'a>>,
        _: Vec<super::protocol::Added>,
    ) -> Result<Box<dyn super::ask::Subscription + 'a>> {
        Err(anyhow!("a session's command subscribes to nothing"))
    }

    fn pass_of(
        &self,
        _: Option<&Here<'_, '_>>,
        _: &Path,
        _: &dyn sluice_core::Clock,
    ) -> Result<Report> {
        Err(anyhow!("a session's command runs no pass"))
    }

    fn wait(
        &self,
        _: Option<&Here<'_, '_>>,
        _: &Path,
        _: &super::protocol::WaitAsk,
    ) -> Result<super::protocol::WaitStep> {
        Err(anyhow!("a session's command asks no wait"))
    }
}

/// A session's or a preview's wait for a slot of the host's room: it asks
/// the room again each time the room changes and when a combination's wait
/// lapses, says why it waits once for each change, and lets its wait go
/// when it is held or dropped.
struct Waiting {
    room: Shared,
    repository: PathBuf,
    branch: String,
    /// Its wait in the room, until it is held.
    waiter: Option<u64>,
    said: Option<Why>,
    changed: tokio::sync::watch::Receiver<u64>,
    runtime: tokio::runtime::Handle,
    stopped: CancellationToken,
}

impl Waiting {
    fn let_go(&mut self) {
        if let Some(waiter) = self.waiter.take() {
            self.room.lock().let_go(waiter);
            self.room.changed();
        }
    }
}

impl Holding for Waiting {
    fn next(&mut self, wait: Duration) -> Result<Option<Holds>> {
        let Some(waiter) = self.waiter else {
            bail!("the slot was held already");
        };
        if self.stopped.is_cancelled() {
            self.let_go();
            return Ok(None);
        }
        self.changed.borrow_and_update();
        let asked = self.room.lock().ask(
            &Asker::Session(waiter),
            &self.repository,
            Some(&self.branch),
            Instant::now(),
        );
        match asked {
            Ok(Asked::Held(id)) => {
                self.let_go();
                return Ok(Some(Holds::Held(self.room.part(RunKind::Session, id))));
            }
            Ok(Asked::Refused(why)) => {
                if self.said != Some(why) {
                    self.said = Some(why);
                    return Ok(Some(Holds::Waiting(why)));
                }
            }
            Err(e) => {
                self.let_go();
                return Err(e);
            }
        }
        let lapse = self.room.lock().next_lapse();
        let now = Instant::now();
        let until = lapse.map_or(wait, |l| wait.min(l.saturating_duration_since(now)));
        let (mut changed, stopped) = (self.changed.clone(), self.stopped.clone());
        self.runtime.block_on(async {
            tokio::select! {
                _ = tokio::time::timeout(until, changed.changed()) => {}
                () = stopped.cancelled() => {}
            }
        });
        Ok(None)
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.let_go();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncBufReadExt;

    /// The answers a client reads until the host's side ends.
    async fn read_all(client: tokio::io::DuplexStream) -> Vec<Answer> {
        let mut lines = tokio::io::BufReader::new(client).lines();
        let mut got = Vec::new();
        while let Ok(Some(line)) = lines.next_line().await {
            got.push(serde_json::from_str(&line).unwrap());
        }
        got
    }

    /// A session's command that says it checks, runs until it is stopped,
    /// looking at its stop as its pause does, on the paused clock, then
    /// says it was stopped and ends with Ctrl-C's exit.
    fn command(
        sender: mpsc::UnboundedSender<Answer>,
        stopped: CancellationToken,
    ) -> tokio::task::JoinHandle<Output> {
        tokio::spawn(async move {
            let _ = sender.send(Answer::Stdout("checking\n".into()));
            stopped.cancelled().await;
            let _ = sender.send(Answer::Stderr(
                "stopped: the run was ended; nothing recorded".into(),
            ));
            Output {
                stdout: String::new(),
                stderr: Vec::new(),
                code: crate::STOPPED,
                pass: None,
            }
        })
    }

    /// A client that closes its side of the connection, as its Ctrl-C does,
    /// stops its command, and still hears what the command says of its stop
    /// and its `output`.
    #[tokio::test(flavor = "current_thread", start_paused = true)]
    async fn a_client_that_closes_its_side_stops_the_command_and_still_hears_it() {
        let (client, mut host) = tokio::io::duplex(1 << 16);
        let (sender, sent) = mpsc::unbounded_channel();
        let stop = CancellationToken::new();
        let stopped = stop.child_token();
        let running = command(sender, stopped.clone());
        relay(&mut host, sent, running, async {}, &stop, &stopped, false)
            .await
            .expect("relayed");
        drop(host);
        assert!(stopped.is_cancelled());
        let got = read_all(client).await;
        assert_eq!(got.len(), 3, "{got:?}");
        assert_eq!(got[0], Answer::Stdout("checking\n".into()));
        assert_eq!(
            got[1],
            Answer::Stderr("stopped: the run was ended; nothing recorded".into())
        );
        assert!(
            matches!(&got[2], Answer::Output(o) if o.code == crate::STOPPED),
            "{got:?}"
        );
    }

    /// A client that is gone, its connection read by none, stops its
    /// command at the first answer that cannot reach it, and is sent
    /// nothing more.
    #[tokio::test(flavor = "current_thread", start_paused = true)]
    async fn a_client_that_is_gone_stops_the_command() {
        let (client, mut host) = tokio::io::duplex(1 << 16);
        drop(client);
        let (sender, sent) = mpsc::unbounded_channel();
        let stop = CancellationToken::new();
        let stopped = stop.child_token();
        let running = command(sender, stopped.clone());
        relay(
            &mut host,
            sent,
            running,
            std::future::pending(),
            &stop,
            &stopped,
            false,
        )
        .await
        .expect("relayed");
        assert!(stopped.is_cancelled());
    }

    /// A host process that stops stops a session's command and sends it no
    /// `output` (`workers-end-with-their-owner@292e869158d6`): its client
    /// reads the connection closed after what came before, and says so
    /// (`a_command_whose_host_process_ends_before_its_output_says_so`).
    #[tokio::test(flavor = "current_thread", start_paused = true)]
    async fn a_host_process_that_stops_stops_the_command_and_sends_no_output() {
        let (client, mut host) = tokio::io::duplex(1 << 16);
        let (sender, sent) = mpsc::unbounded_channel();
        let stop = CancellationToken::new();
        let stopped = stop.child_token();
        let running = command(sender, stopped.clone());
        stop.cancel();
        relay(
            &mut host,
            sent,
            running,
            std::future::pending(),
            &stop,
            &stopped,
            false,
        )
        .await
        .expect("relayed");
        drop(host);
        assert!(stopped.is_cancelled());
        let got = read_all(client).await;
        assert!(
            got.iter().all(|a| !matches!(a, Answer::Output(_))),
            "{got:?}"
        );
    }

    /// A session's wait for a slot whose client stopped it lets its wait go
    /// at its next look, so it is counted nowhere.
    #[test]
    fn a_stopped_wait_for_a_slot_lets_its_wait_go() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let room = Shared::new(super::super::room::Room::new(1, 0));
            let repository = PathBuf::from("/host/r.git");
            let waiter = room.lock().wait(&repository, Some("main"));
            assert_eq!(room.lock().waiting(Instant::now()).sessions, 1);
            let mut waiting = Waiting {
                room: room.clone(),
                repository: repository.clone(),
                branch: "main".into(),
                waiter: Some(waiter),
                said: None,
                changed: room.subscribe(),
                runtime: tokio::runtime::Handle::current(),
                stopped: {
                    let stopped = CancellationToken::new();
                    stopped.cancel();
                    stopped
                },
            };
            assert!(matches!(waiting.next(Duration::ZERO), Ok(None)));
            assert_eq!(
                room.lock().waiting(Instant::now()).sessions,
                0,
                "counted nowhere"
            );
            assert!(waiting.next(Duration::ZERO).is_err(), "its wait is gone");
        });
    }

    /// A command's pause ends at once at its stop, waiting on the stop
    /// token, not on a look again and again: a pause of an hour whose token
    /// is cancelled returns false with no hour passed on the kit's clock.
    #[test]
    fn a_commands_pause_ends_at_its_stop() {
        use crate::Pause as _;
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let stopped = CancellationToken::new();
            let pause = Stopping {
                stopped: stopped.clone(),
                every: Duration::from_secs(60 * 60),
                runtime: tokio::runtime::Handle::current(),
            };
            let (paused, ()) = tokio::join!(kit.tasks().core(move || pause.pause()), async {
                stopped.cancel()
            });
            assert!(!paused, "the pause says that the command stops");
            assert!(
                kit.clock().elapsed() < Duration::from_secs(60 * 60),
                "{:?} passed",
                kit.clock().elapsed()
            );
        });
    }
}
