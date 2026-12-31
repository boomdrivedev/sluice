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
//!
//! A host process that hands over passes each `sluice exec` on
//! (`sluices-runs-end-with-its-host-process@8c04415934c9`): at its next
//! pause the call stops where it had got, its run going on, and what it
//! wrote is sent to its client. Its client's connection, kept open across
//! the start afresh, and where it had got go to the image started afresh,
//! which follows the run on from there on the same connection
//! ([`take_up`]). Its client reads on as though nothing happened. A start
//! afresh that fails follows each on in place.

use std::collections::BTreeMap;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use sluice_seams::RunKind;
use tokio::sync::{mpsc, watch};
use tokio::time::Instant;
use tokio_util::codec::{FramedRead, LinesCodec};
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

/// The `sluice exec`s the host process runs, which a hand-over passes on:
/// whether it hands over, the execs that have not yet stopped where they
/// had got or ended, and those that have, each with its client's
/// connection.
pub(crate) struct Execs {
    /// Whether the host process hands over: each exec stops where it had
    /// got at its next pause.
    handing: watch::Sender<bool>,
    /// The execs that run and have not yet stopped where they had got.
    running: watch::Sender<usize>,
    /// The execs that stopped where they had got, for the image started
    /// afresh.
    passed: Mutex<Vec<Passed>>,
    /// The commands whose run started and whose client is not answered.
    unanswered: Arc<AtomicUsize>,
}

/// Where a `sluice exec` or a `sluice preview` is with its run, as its call
/// moves it and its connection reads it.
#[derive(Clone, Default)]
pub(crate) struct Stage(Arc<Mutex<At>>);

#[derive(Default)]
enum At {
    /// It asked for no room yet, or its client is answered.
    #[default]
    Apart,
    /// Its run waits for room.
    Waiting,
    /// Its run started, and its client is not answered.
    Started { _unanswered: UnansweredRun },
}

/// A command counted in [`Execs`] from its run's start until its client is
/// answered. Its end says that the room changed, which a drain waits on.
struct UnansweredRun {
    count: Arc<AtomicUsize>,
    room: Shared,
}

impl Drop for UnansweredRun {
    fn drop(&mut self) {
        self.count.fetch_sub(1, Ordering::SeqCst);
        self.room.changed();
    }
}

impl Stage {
    /// Moved to `at`, what it was dropped once the lock is let go.
    fn to(&self, at: At) {
        let was = std::mem::replace(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()), at);
        drop(was);
    }

    /// Its run waits for room, and has not started.
    fn waits(&self) -> bool {
        matches!(
            *self.0.lock().unwrap_or_else(|e| e.into_inner()),
            At::Waiting
        )
    }
}

/// A `sluice exec` that stopped where it had got, as a hand-over passes it
/// on: its client's connection, held open apart from its task, and the
/// document of its request and where it had got.
pub(crate) struct Passed {
    pub connection: OwnedFd,
    pub doc: PassedDoc,
}

/// What the image started afresh reads of a `sluice exec` passed on, beside
/// its connection's descriptor: its request as its client sent it, and
/// where it had got.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct PassedDoc {
    pub request: Request,
    pub carried: crate::exec::Carried,
}

/// An exec counted running until it ends or stops where it had got.
pub(crate) struct RunningExec(Arc<Execs>);

impl Drop for RunningExec {
    fn drop(&mut self) {
        self.0.running.send_modify(|n| *n -= 1);
    }
}

impl Execs {
    pub fn new() -> Self {
        Execs {
            handing: watch::Sender::new(false),
            running: watch::Sender::new(0),
            passed: Mutex::new(Vec::new()),
            unanswered: Arc::default(),
        }
    }

    /// The command at `stage` holds the room its run starts in.
    fn started(&self, stage: &Stage, room: &Shared) {
        self.unanswered.fetch_add(1, Ordering::SeqCst);
        stage.to(At::Started {
            _unanswered: UnansweredRun {
                count: self.unanswered.clone(),
                room: room.clone(),
            },
        });
    }

    /// How many commands wait for their answer whose run started: a check
    /// whose run ended gives its result only once its client is answered.
    pub fn unanswered(&self) -> usize {
        self.unanswered.load(Ordering::SeqCst)
    }

    /// One more exec, counted running until the guard drops.
    fn hold(self: &Arc<Self>) -> RunningExec {
        self.running.send_modify(|n| *n += 1);
        RunningExec(self.clone())
    }

    /// The host process hands over: each exec stops where it had got at
    /// its next pause.
    pub fn hand_over(&self) {
        self.handing.send_replace(true);
    }

    /// Once no exec runs that has not stopped where it had got.
    pub async fn settled(&self) {
        let mut seen = self.running.subscribe();
        // The sender is `self`, so the wait ends only on a count of 0.
        let _ = seen.wait_for(|n| *n == 0).await;
    }

    /// The execs that stopped where they had got, each taken.
    pub fn passed(&self) -> Vec<Passed> {
        std::mem::take(&mut *self.passed.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// The hand-over did not happen: each exec runs on, and those that
    /// stopped where they had got, taken, follow on in place.
    pub fn held(&self) -> Vec<Passed> {
        let mut passed = self.passed.lock().unwrap_or_else(|e| e.into_inner());
        self.handing.send_replace(false);
        std::mem::take(&mut *passed)
    }

    /// `passed` kept for the image started afresh; given back where the
    /// host process no longer hands over, to follow on in place.
    fn pass(&self, passed: Passed) -> Option<Passed> {
        let mut kept = self.passed.lock().unwrap_or_else(|e| e.into_inner());
        if !*self.handing.borrow() {
            return Some(passed);
        }
        kept.push(passed);
        None
    }
}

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
                carried: None,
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
/// closed the connection or the host process stops. `sender` is the process
/// that sent it, where the kernel names one. A panic of the command
/// answers its words. A `sluice exec` is counted running from before its
/// connection is no longer counted `asking`, so a hand-over waits for it.
pub(crate) async fn answer(
    hosting: &Arc<Hosting>,
    request: Request,
    sender: Option<i32>,
    asking: super::Asking,
    lines: super::Lines,
    writer: tokio::net::unix::OwnedWriteHalf,
) -> Result<()> {
    let running = matches!(request, Request::Exec { .. }).then(|| hosting.execs.hold());
    drop(asking);
    called(
        hosting,
        request,
        sender,
        None,
        running,
        Stage::default(),
        lines,
        writer,
    )
    .await
}

/// Take up a `sluice exec` that a host process before this image passed
/// on: its client's connection, and `doc`, its request and where it had
/// got, which it follows on from there on a task of its own, its
/// connection counted open. Where `doc` cannot be read, its client is told
/// so and its connection closed.
pub(crate) fn take_up(
    hosting: &Arc<Hosting>,
    connection: OwnedFd,
    doc: std::result::Result<PassedDoc, String>,
) {
    let open = hosting.connections.open();
    let running = hosting.execs.hold();
    // A run it follows on started before: its client is still to be
    // answered, from before the host process answers any drain.
    let stage = Stage::default();
    if let Ok(PassedDoc { carried, .. }) = &doc {
        if let crate::exec::At::Running(_) = carried.at {
            hosting.execs.started(&stage, &hosting.room);
        }
    }
    let held = hosting.clone();
    hosting.connected.spawn(move |_| async move {
        let _open = open;
        if let Err(e) = taken_up(&held, connection, doc, running, stage).await {
            super::log(&format!("sluice host: an exec passed on: {e:#}"));
        }
    });
}

async fn taken_up(
    hosting: &Arc<Hosting>,
    connection: OwnedFd,
    doc: std::result::Result<PassedDoc, String>,
    running: RunningExec,
    stage: Stage,
) -> Result<()> {
    let stream = std::os::unix::net::UnixStream::from(connection);
    stream.set_nonblocking(true)?;
    let stream = tokio::net::UnixStream::from_std(stream)?;
    let sender = super::claims::Kernel::sender(&super::claims::Connection::of(&stream));
    let (reader, mut writer) = stream.into_split();
    let lines = FramedRead::new(reader, LinesCodec::new_with_max_length(super::LINE_MAX));
    let doc = match doc {
        Ok(doc) => doc,
        Err(why) => {
            let words = format!(
                "sluice's host process, sluice {} (pid {}), could not take up the run that the \
                 host process before it passed on: {why}",
                hosting.named.version, hosting.named.pid
            );
            super::log(&format!("sluice host: {words}"));
            return super::send(&mut writer, &Answer::Output(failed(&words, false))).await;
        }
    };
    called(
        hosting,
        doc.request,
        sender,
        Some(doc.carried),
        Some(running),
        stage,
        lines,
        writer,
    )
    .await
}

/// [`answer`], or where `carried` names where a `sluice exec` passed on had
/// got, its run followed on from there. A `sluice exec` that stops where
/// it had got, as the host process hands over, is passed on with its
/// client's connection, whole and not shut down: no `output` is sent.
#[allow(clippy::too_many_arguments)]
async fn called(
    hosting: &Arc<Hosting>,
    request: Request,
    sent_by: Option<i32>,
    carried: Option<crate::exec::Carried>,
    running: Option<RunningExec>,
    stage: Stage,
    mut lines: super::Lines,
    mut writer: tokio::net::unix::OwnedWriteHalf,
) -> Result<()> {
    let said = request.said();
    let asked = request.clone();
    let Some(mut call) = call_of(request) else {
        return Ok(());
    };
    let taken_up = carried.is_some();
    if let Some(Command::Exec { carried: slot, .. }) = &mut call.cli.command {
        *slot = carried.map(Box::new);
    }
    let json = call.json;
    // `sluice equip` equips the worktree that holds its folder, from any
    // folder of it: its binding is opened from the worktree's top.
    let dir = match call.equip {
        true => {
            let folder = call.folder.clone();
            hosting
                .connected
                .core_caught(move |_| {
                    crate::profiles::worktree_top(&folder).map_or(folder, PathBuf::from)
                })
                .await
                .unwrap_or_else(|_| call.folder.clone())
        }
        false => call.folder.clone(),
    };
    let repository = match super::reads::resolved(hosting, &dir).await {
        Ok(r) => r,
        Err(words) => return super::send(&mut writer, &Answer::Output(failed(&words, json))).await,
    };
    super::note(hosting, &repository);
    super::log(&format!(
        "sluice host: {}: {} {said}",
        repository.display(),
        if taken_up {
            "takes up, where it had got,"
        } else {
            "runs"
        }
    ));
    // The command's stop token, a child of its connection's: the client's
    // close cancels it, and the host's stop cancels the connection's.
    let stopped = hosting.connected.token().child_token();
    let (sender, sent) = mpsc::unbounded_channel::<Answer>();
    // Only a `sluice exec` stops where it had got as the host process
    // hands over.
    let handing = running.is_some().then(|| hosting.execs.handing.subscribe());
    let parting = Parting::default();
    let call_running = {
        let (held, stopped, stage) = (hosting.clone(), stopped.clone(), stage.clone());
        let parting = parting.clone();
        let runtime = tokio::runtime::Handle::current();
        let tasks = hosting.connected.clone();
        let ran_in = repository.clone();
        hosting.connected.spawn(move |_| async move {
            let ran = tasks
                .core_caught(move |_| {
                    run(
                        &held,
                        &repository,
                        &dir,
                        call,
                        sent_by,
                        sender,
                        stopped,
                        handing,
                        stage,
                        parting,
                        runtime,
                    )
                })
                .await
                .unwrap_or_else(|panicked| {
                    Ran::Output(failed(&format!("the command ended: {panicked}"), json))
                });
            // What it says as it runs went to its client: its own words
            // alone are its reason, never what a run printed.
            if let Ran::Output(output) = &ran {
                if matches!(
                    output.code,
                    crate::INTERNAL | crate::REFUSED | crate::CLAIMED | crate::USAGE
                ) {
                    super::log_again(&format!(
                        "sluice host: {}: {said} ended, exit {}: {}",
                        ran_in.display(),
                        output.code,
                        output.stderr.join(" ")
                    ));
                }
            }
            ran
        })
    };
    let relayed = relay(
        &mut writer,
        sent,
        call_running,
        super::closed(&mut lines),
        hosting.connected.token(),
        &stopped,
        &stage,
        &parting,
        json,
    )
    .await;
    // Its client is answered, or gone.
    stage.to(At::Apart);
    let relayed = relayed?;
    let carried = match relayed {
        Relayed::HandedOver(carried) => carried,
        Relayed::Done => return Ok(()),
        Relayed::Parted(call) => {
            // Its client is let go. The call is counted running until it
            // ends, as while its client waited.
            drop((lines, writer));
            let _ = call.await;
            return Ok(());
        }
    };
    // Its client's connection, whole: a write half dropped would shut the
    // connection's writing down, which its client reads as its end.
    let connection = OwnedFd::from(lines.into_inner().reunite(writer)?.into_std()?);
    let passed = Passed {
        connection,
        doc: PassedDoc {
            request: asked,
            carried: *carried,
        },
    };
    if let Some(passed) = hosting.execs.pass(passed) {
        // The host process no longer hands over: it follows on in place.
        take_up(hosting, passed.connection, Ok(passed.doc));
    }
    drop(running);
    Ok(())
}

/// The answer of a command that told what it found and waits for what may
/// never come: whether its call takes it back or its relay gives it is one
/// step, so its caller hears one answer.
#[derive(Clone, Default)]
struct Parting(Arc<(Mutex<Parts>, tokio::sync::Notify)>);

#[derive(Default)]
enum Parts {
    /// The command does not wait so.
    #[default]
    No,
    May(Output),
    Did,
}

impl Parting {
    fn set(&self, to: Parts) -> Parts {
        let mut parts = self.0 .0.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::replace(&mut *parts, to)
    }

    fn may(&self, answer: Output) {
        self.set(Parts::May(answer));
        self.0 .1.notify_one();
    }

    /// The wait is over: whether the caller was answered meanwhile.
    fn did(&self) -> bool {
        matches!(self.set(Parts::No), Parts::Did)
    }

    /// The answer, once there is one, for the caller that stopped.
    async fn given(&self) -> Output {
        loop {
            {
                let mut parts = self.0 .0.lock().unwrap_or_else(|e| e.into_inner());
                if let Parts::May(answer) = &mut *parts {
                    let answer = std::mem::take(answer);
                    *parts = Parts::Did;
                    return answer;
                }
            }
            self.0 .1.notified().await;
        }
    }
}

/// How a command's call ended: with its `output`, or, a `sluice exec`
/// whose host process hands over, where it had got.
#[derive(Debug)]
enum Ran {
    Output(Output),
    HandedOver(Box<crate::exec::Carried>),
}

/// What the relay of a command's answers came to: its client answered or
/// gone, or, a `sluice exec` whose host process hands over, where it had
/// got, everything it wrote sent and no `output`.
#[derive(Debug)]
enum Relayed {
    Done,
    /// Its client stopped and was answered, and the call goes on.
    Parted(tokio::task::JoinHandle<Ran>),
    HandedOver(Box<crate::exec::Carried>),
}

/// Send the command's answers to its client as they come, then its
/// `output`. Where the client closed its side, as its Ctrl-C does, the
/// command's token `stopped` is cancelled, and what it says of its stop
/// still reaches the client with its `output`. Where the client is gone, or
/// the host process stops (`stop`, the parent of `stopped`), the command is
/// stopped and no `output` is sent. A command whose run waited for room as
/// the host process stops, at `stage`, is answered [`Answer::NotStarted`]
/// alone, so its client may ask the next host process. Where the command
/// stopped where it had got as the host process hands over, what it wrote
/// is sent, and no `output`. A command that waits as [`crate::Pause::may_part`]
/// says is not waited for once its client stopped: `parting` is its answer.
#[allow(clippy::too_many_arguments)]
async fn relay(
    writer: &mut (impl tokio::io::AsyncWrite + Unpin),
    mut sent: mpsc::UnboundedReceiver<Answer>,
    mut running: tokio::task::JoinHandle<Ran>,
    closed: impl std::future::Future<Output = ()>,
    stop: &CancellationToken,
    stopped: &CancellationToken,
    stage: &Stage,
    parting: &Parting,
    json: bool,
) -> Result<Relayed> {
    tokio::pin!(closed);
    // Whether the client closed its side, whether it reads no more, and
    // whether the host process stops.
    let (mut shut, mut gone, mut stopping, mut drained) = (false, false, false, false);
    let ran = loop {
        tokio::select! {
            answer = sent.recv(), if !drained => match answer {
                // What a wait that the host process's stop ended says of
                // that stop is not its client's: it asks again.
                Some(_) if stop.is_cancelled() && stage.waits() => {}
                Some(answer) => {
                    if !gone && super::send(writer, &answer).await.is_err() {
                        gone = true;
                        stopped.cancel();
                    }
                }
                None => drained = true,
            },
            ran = &mut running => break ran,
            answer = parting.given(), if (shut || gone) && !stopping => {
                // A client that is gone hears nothing, and the call goes on.
                while let Ok(before) = sent.try_recv() {
                    let _ = super::send(writer, &before).await;
                }
                let _ = super::send(writer, &Answer::Output(answer)).await;
                return Ok(Relayed::Parted(running));
            }
            () = &mut closed, if !shut => {
                shut = true;
                stopped.cancel();
            }
            () = stop.cancelled(), if !stopping => {
                stopping = true;
            }
        }
    };
    if stop.is_cancelled() && stage.waits() && !gone && !shut {
        super::send(writer, &Answer::NotStarted).await?;
        return Ok(Relayed::Done);
    }
    if gone || stopping {
        return Ok(Relayed::Done);
    }
    while let Ok(answer) = sent.try_recv() {
        super::send(writer, &answer).await?;
    }
    let output = match ran {
        Ok(Ran::HandedOver(carried)) => return Ok(Relayed::HandedOver(carried)),
        Ok(Ran::Output(output)) => output,
        Err(e) => failed(&format!("the command ended: {e}"), json),
    };
    super::send(writer, &Answer::Output(output)).await?;
    Ok(Relayed::Done)
}

/// The command's one call: bind the folder as the host holds the
/// repository, and run the command's code with the caller's folder, session
/// and run variables standing for the host process's own, each line it
/// writes sent as it comes. The binding is dropped before it returns. A
/// `sluice exec`, given `handing`, stops where it had got as the host
/// process hands over.
#[allow(clippy::too_many_arguments)]
fn run(
    hosting: &Arc<Hosting>,
    repository: &Path,
    dir: &Path,
    call: Call,
    sent_by: Option<i32>,
    sender: mpsc::UnboundedSender<Answer>,
    stopped: CancellationToken,
    handing: Option<watch::Receiver<bool>>,
    stage: Stage,
    parting: Parting,
    runtime: tokio::runtime::Handle,
) -> Ran {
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
    let mut call = Some((caller, run_env, cli, runtime, stopped, handing, parting));
    let ran = crate::telemetry::streaming(say, || {
        traced(&mut || {
            let (caller, run_env, cli, runtime, stopped, handing, parting) =
                call.take().expect("the command runs once");
            crate::caller::in_folder(caller, Some(folder.clone()), || {
                crate::profiles::checks::with_run_env(run_env, || -> Result<i32> {
                    let bound = bind(
                        hosting,
                        repository,
                        dir,
                        runtime.clone(),
                        stopped.clone(),
                        stage.clone(),
                    )?;
                    let every = match &cli.command {
                        Some(Command::Exec { .. }) => STREAM,
                        command => crate::tick(command.as_ref()),
                    };
                    let pause = Stopping {
                        stopped,
                        every,
                        runtime,
                        handing,
                        parting,
                    };
                    crate::caller::sent_by(sent_by, || {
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
        })
    });
    let _ = out.flush();
    match ran {
        Ok(code) => Ran::Output(Output {
            stdout: String::new(),
            stderr: Vec::new(),
            code,
            pass: None,
        }),
        Err(e) => match e.downcast::<crate::exec::HandedOver>() {
            Ok(handed) => Ran::HandedOver(handed.0),
            Err(e) => Ran::Output(failed(&format!("{e:#}"), json)),
        },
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
            .core_caught(move |_| take(&calling, &at, &asked, stopped, runtime))
            .await
            .unwrap_or_else(|panicked| Err(format!("the call ended: {panicked}")));
        // A decline commits to the drive's store, which blocks.
        let _ = tasks
            .core_caught(move |_| held.asks.answered(&repository, &open, ran))
            .await;
    });
}

/// Acts on the asks of `repository`, which left its drive while a preview
/// the host made for one stands there: on a call on the pool for blocking
/// work, bound as an ask's call is, since the repository has no pass any
/// more ([`super::pass::release_left`]). One call runs at a time for the
/// repository, which acts once more where it was woken meanwhile; what one
/// leaves, its branch's lock held or a release refused, the next minute's
/// reading of the asks wakes again.
pub(crate) fn release_left(hosting: &Arc<Hosting>, repository: PathBuf) {
    if !hosting.asks.begin_apart(&repository) {
        return;
    }
    let held = hosting.clone();
    let tasks = hosting.connected.clone();
    let stopped = hosting.connected.token().child_token();
    let runtime = tokio::runtime::Handle::current();
    hosting.connected.spawn(move |_| async move {
        loop {
            let (calling, at) = (held.clone(), repository.clone());
            let (stopped, runtime) = (stopped.clone(), runtime.clone());
            let said = tasks
                .core_caught(move |_| left(&calling, &at, stopped, runtime))
                .await
                .unwrap_or_else(|panicked| Err(format!("the call ended: {panicked}")))
                .unwrap_or_else(|words| {
                    vec![format!(
                        "the previews asked for there could not be acted on, and are again \
                         within a minute: {words}"
                    )]
                });
            for line in said {
                super::log_again(&format!("sluice host: {}: {line}", repository.display()));
            }
            if !held.asks.again_apart(&repository) {
                break;
            }
        }
    });
}

/// The one call of [`release_left`]: what it says. The binding is dropped
/// before it returns.
fn left(
    hosting: &Arc<Hosting>,
    repository: &Path,
    stopped: CancellationToken,
    runtime: tokio::runtime::Handle,
) -> std::result::Result<Vec<String>, String> {
    let dir = super::tasks::open_dir(repository);
    crate::caller::in_folder(BTreeMap::new(), Some(dir.clone()), || {
        let bound = bind(
            hosting,
            repository,
            &dir,
            runtime,
            stopped,
            Stage::default(),
        )
        .map_err(|e| format!("{e:#}"))?;
        let clock = sluice_core::SystemClock;
        let s = sluice_core::Sluice::new(bound.seams(), &clock)
            .as_peer(crate::exec::Host::peer(&bound));
        let released = super::pass::release_left(
            &s,
            super::pass::Answered {
                asks: &hosting.asks,
                repository,
                answered: bound.branch.holds_back().is_none(),
            },
        );
        let mut said: Vec<u8> = Vec::new();
        crate::preview::tell_dropped(&mut said, false, &released.previews)
            .map_err(|e| format!("{e:#}"))?;
        let said = String::from_utf8_lossy(&said);
        Ok(said
            .lines()
            .map(str::to_owned)
            .chain(released.refused)
            .collect())
    })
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
        let bound = bind(
            hosting,
            repository,
            &dir,
            runtime.clone(),
            stopped.clone(),
            Stage::default(),
        )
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
    stage: Stage,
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
        host_process: Box::new(Running {
            hosting: hosting.clone(),
            repository: repository.to_path_buf(),
            runtime,
            stopped,
            stage,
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
/// the command's stop token, and the runtime its pause waits through. A
/// `sluice exec`'s ends too as the host process hands over, which it is
/// told of through `handing`.
struct Stopping {
    stopped: CancellationToken,
    every: Duration,
    runtime: tokio::runtime::Handle,
    handing: Option<watch::Receiver<bool>>,
    parting: Parting,
}

impl crate::Pause for Stopping {
    /// Waits, through the runtime, for the first of tokio's sleep of
    /// `every`, the stop token's cancel and a hand-over: true where the
    /// pause ran its course or the host process hands over, false where the
    /// command stops.
    fn pause(&self) -> bool {
        let (stopped, every, handing) = (self.stopped.clone(), self.every, self.handing.clone());
        self.runtime.block_on(async move {
            let handed = async move {
                match handing {
                    Some(mut handing) => {
                        let _ = handing.wait_for(|h| *h).await;
                    }
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                biased;
                () = stopped.cancelled() => false,
                () = handed => !stopped.is_cancelled(),
                () = tokio::time::sleep(every) => !stopped.is_cancelled(),
            }
        })
    }

    fn handing_over(&self) -> bool {
        self.handing.as_ref().is_some_and(|h| *h.borrow())
    }

    fn may_part(&self, answer: Output) {
        self.parting.may(answer);
    }

    fn parted(&self) -> bool {
        self.parting.did()
    }
}

/// The host process as a command's call asks it: a slot of its own room,
/// and the repository's scheduler told of a change.
struct Running {
    hosting: Arc<Hosting>,
    repository: PathBuf,
    runtime: tokio::runtime::Handle,
    stopped: CancellationToken,
    /// Where the command is with its run.
    stage: Stage,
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

    /// A slot of the host's own room, in the order of the host's line: its
    /// wait counted from this ask, and let go once its run has started, or
    /// where the call stops.
    fn hold<'a>(
        &'a self,
        _: &Here<'a, '_>,
        ask: &super::protocol::PartAsk,
    ) -> Result<Box<dyn Holding + 'a>> {
        let room = self.hosting.room.clone();
        let waiter = room
            .lock()
            .wait(&self.repository, &ask.place, Some(&ask.branch));
        let changed = room.subscribe();
        self.stage.to(At::Waiting);
        Ok(Box::new(Waiting {
            execs: self.hosting.execs.clone(),
            stage: self.stage.clone(),
            room,
            repository: self.repository.clone(),
            branch: ask.branch.clone(),
            cost: ask.cost,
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
/// the room again each time the room changes, and says why it waits once for
/// each change. It keeps its wait past the slot it holds, so a slot given
/// back is asked for again in its place, and lets it go when it is dropped.
struct Waiting {
    execs: Arc<Execs>,
    stage: Stage,
    room: Shared,
    repository: PathBuf,
    branch: String,
    /// What the run's checks declare.
    cost: sluice_seams::DeclaredCost,
    /// Its wait in the room, until it is let go.
    waiter: Option<u64>,
    said: Option<Why>,
    changed: tokio::sync::watch::Receiver<u64>,
    runtime: tokio::runtime::Handle,
    stopped: CancellationToken,
}

impl Waiting {
    fn let_go(&mut self) {
        if let Some(waiter) = self.waiter.take() {
            self.room.let_go(waiter);
        }
    }
}

impl Holding for Waiting {
    fn next(&mut self, wait: Duration) -> Result<Option<Holds>> {
        let Some(waiter) = self.waiter else {
            bail!("the wait for the slot was let go");
        };
        // Asked again after a slot it held was given back, its run has not
        // started after all.
        self.stage.to(At::Waiting);
        if self.stopped.is_cancelled() {
            self.let_go();
            return Ok(None);
        }
        self.changed.borrow_and_update();
        let asked = self.room.lock().ask(
            &Asker::Session(waiter),
            &self.repository,
            Some(&self.branch),
            &self.cost,
            Instant::now(),
        );
        match asked {
            Ok(Asked::Held(id)) => {
                self.execs.started(&self.stage, &self.room);
                self.said = None;
                // Another wait is first in the line now.
                self.room.a_sessions_wait_ended();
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
        let (mut changed, stopped) = (self.changed.clone(), self.stopped.clone());
        self.runtime.block_on(async {
            tokio::select! {
                _ = tokio::time::timeout(wait, changed.changed()) => {}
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
pub(crate) mod tests {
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
    ) -> tokio::task::JoinHandle<Ran> {
        tokio::spawn(async move {
            let _ = sender.send(Answer::Stdout("checking\n".into()));
            stopped.cancelled().await;
            let _ = sender.send(Answer::Stderr(
                "stopped: the run was ended; nothing recorded".into(),
            ));
            Ran::Output(Output {
                stdout: String::new(),
                stderr: Vec::new(),
                code: crate::STOPPED,
                pass: None,
            })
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
        relay(
            &mut host,
            sent,
            running,
            async {},
            &stop,
            &stopped,
            &Stage::default(),
            &Parting::default(),
            false,
        )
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

    /// A command that told what it found waits for a store that never answers.
    /// Its client's Ctrl-C, before that wait or in it, is answered at once,
    /// with what the command left for it, and the command goes on.
    #[tokio::test(flavor = "current_thread", start_paused = true)]
    async fn a_client_that_stops_a_wait_for_the_store_is_answered_at_once() {
        for (stops, waits) in [(1, 0), (0, 1)] {
            let (client, mut host) = tokio::io::duplex(1 << 16);
            let (sender, sent) = mpsc::unbounded_channel();
            let stop = CancellationToken::new();
            let stopped = stop.child_token();
            let parting = Parting::default();
            let answer = Output {
                stdout: "not recorded yet\n".into(),
                code: crate::FAILED,
                ..Output::default()
            };
            let (left, given) = (parting.clone(), answer.clone());
            let stage = Stage::default();
            let running = tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(waits)).await;
                let _ = sender.send(Answer::Stdout("failed: a:test\n".into()));
                left.may(given);
                std::future::pending().await
            });
            let relayed = relay(
                &mut host,
                sent,
                running,
                tokio::time::sleep(Duration::from_secs(stops)),
                &stop,
                &stopped,
                &stage,
                &parting,
                false,
            );
            let relayed = tokio::time::timeout(Duration::from_secs(5), relayed).await;
            let relayed = relayed.expect("its client hangs").expect("relayed");
            let Relayed::Parted(call) = relayed else {
                panic!("{relayed:?}");
            };
            assert!(!call.is_finished(), "the command goes on");
            call.abort();
            assert!(parting.did(), "the command knows that nobody hears it");
            drop(host);
            let told = Answer::Stdout("failed: a:test\n".into());
            assert_eq!(read_all(client).await, [told, Answer::Output(answer)]);
        }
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
            &Stage::default(),
            &Parting::default(),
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
            &Stage::default(),
            &Parting::default(),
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

    /// A check that waited for room as the host process stopped is told that
    /// it never started, and none of what it says of its stop; one whose run
    /// started is sent no such answer, and is counted unanswered until its
    /// connection ends.
    #[tokio::test(flavor = "current_thread", start_paused = true)]
    async fn a_waiting_check_is_told_it_never_started() {
        let room = Shared::new(super::super::room::Room::new(
            sluice_seams::Cost {
                cores: 4,
                memory: 0,
            },
            1,
            0,
        ));
        let execs = Execs::new();
        for started in [false, true] {
            let (client, mut host) = tokio::io::duplex(1 << 16);
            let (sender, sent) = mpsc::unbounded_channel();
            let stop = CancellationToken::new();
            let stopped = stop.child_token();
            let stage = Stage::default();
            stage.to(At::Waiting);
            if started {
                execs.started(&stage, &room);
                assert_eq!(execs.unanswered(), 1);
            }
            let running = command(sender, stopped.clone());
            stop.cancel();
            relay(
                &mut host,
                sent,
                running,
                std::future::pending(),
                &stop,
                &stopped,
                &stage,
                &Parting::default(),
                false,
            )
            .await
            .expect("relayed");
            drop(host);
            let got = read_all(client).await;
            match started {
                false => assert_eq!(got, [Answer::NotStarted]),
                true => assert!(!got.contains(&Answer::NotStarted), "{got:?}"),
            }
            assert!(
                got.iter().all(|a| !matches!(a, Answer::Output(_))),
                "{got:?}"
            );
            stage.to(At::Apart);
            assert_eq!(execs.unanswered(), 0);
        }
    }

    /// Where a `sluice exec` of `unit/a` had got: following its run, part
    /// of its output sent, its branch read from this host's copy of
    /// `origin`.
    pub(crate) fn carried() -> crate::exec::Carried {
        use sluice_seams::{Place, Rev, RunHandle, Session};
        crate::exec::Carried {
            worktree: "/w/a".into(),
            base: Rev("b".repeat(40)),
            session: Session {
                head: Rev("a".repeat(40)),
                from: serde_json::from_value(serde_json::json!({
                    "agent": "a",
                    "worktree": "unit/a",
                }))
                .unwrap(),
                dirty: vec!["?? new.txt".into()],
                detached: false,
            },
            work: sluice_core::session::SessionWork::Command("sh run.sh".into()),
            since: None,
            forecast: Some(serde_json::json!({"forms": true})),
            copy: Some(crate::profiles::fetches::CopyAge {
                remote: "origin".into(),
                began: Some("2026-12-12T09:58:02Z".into()),
                ended: Some("2026-12-12T09:58:04Z".into()),
                refused: None,
            }),
            first: None,
            left_out: Vec::new(),
            at: crate::exec::At::Running(crate::exec::Following {
                place: Place {
                    name: "s-a".into(),
                    path: "/w/a".into(),
                    tmp: "/t/s-a".into(),
                    env: BTreeMap::from([("SLUICE_PORT_WEB".into(), "4100".into())]),
                },
                run: RunHandle("/r/.runs/s-a".into()),
                shown: 7,
                held: "half a li".into(),
                tasks: Vec::new(),
            }),
        }
    }

    /// A `sluice exec`'s request from `/w/a`.
    pub(crate) fn exec_request() -> Request {
        Request::Exec {
            folder: "/w/a".into(),
            caller: BTreeMap::new(),
            run_env: BTreeMap::new(),
            otel: Default::default(),
            branch: "main".into(),
            command: vec!["sh".into(), "run.sh".into()],
            worktree: "/w/a".into(),
            json: false,
            release: false,
        }
    }

    /// Where an exec had got, and its request, read back as the image that
    /// passed it on wrote them, the copy its branch was read from among
    /// it, so the run followed on gives the `copy` it started under. One an
    /// older image wrote, which kept no copy, reads back with none.
    #[test]
    fn where_an_exec_had_got_reads_back_as_written() {
        let doc = PassedDoc {
            request: exec_request(),
            carried: carried(),
        };
        let written = serde_json::to_value(&doc).unwrap();
        assert_eq!(written["carried"]["copy"]["remote"], "origin", "{written}");
        let read: PassedDoc = serde_json::from_value(written.clone()).unwrap();
        assert_eq!(read.carried, doc.carried);
        assert_eq!(
            serde_json::to_value(&read.request).unwrap(),
            serde_json::to_value(&doc.request).unwrap()
        );
        let mut older = written;
        older["carried"].as_object_mut().unwrap().remove("copy");
        let read: PassedDoc = serde_json::from_value(older).unwrap();
        assert_eq!(read.carried.copy, None);
        assert_eq!(
            read.carried,
            crate::exec::Carried {
                copy: None,
                ..carried()
            }
        );
    }

    /// A command that stopped where it had got as its host process hands
    /// over has what it wrote sent and no `output`, and the relay gives
    /// where it had got.
    #[tokio::test(flavor = "current_thread", start_paused = true)]
    async fn a_command_handed_over_has_what_it_wrote_sent_and_no_output() {
        let (client, mut host) = tokio::io::duplex(1 << 16);
        let (sender, sent) = mpsc::unbounded_channel();
        let stop = CancellationToken::new();
        let stopped = stop.child_token();
        let running = tokio::spawn(async move {
            let _ = sender.send(Answer::Stdout("before\n".into()));
            Ran::HandedOver(Box::new(carried()))
        });
        let relayed = relay(
            &mut host,
            sent,
            running,
            std::future::pending(),
            &stop,
            &stopped,
            &Stage::default(),
            &Parting::default(),
            false,
        )
        .await
        .expect("relayed");
        assert!(
            matches!(&relayed, Relayed::HandedOver(c) if **c == carried()),
            "{relayed:?}"
        );
        assert!(!stopped.is_cancelled(), "the command was not stopped");
        drop(host);
        let got = read_all(client).await;
        assert_eq!(got, [Answer::Stdout("before\n".into())]);
    }

    /// The execs a hand-over passes on: a hand-over waits until each exec
    /// that runs has stopped where it had got or ended; each that stopped
    /// is kept for the image started afresh while the host process hands
    /// over, and given back to follow on in place once it no longer does,
    /// as are those kept, once its start fails.
    #[test]
    fn a_hand_over_waits_for_each_exec_and_keeps_where_it_had_got() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let execs = Arc::new(Execs::new());
            let within = |d| tokio::time::timeout(Duration::from_secs(d), execs.settled());
            within(1).await.expect("none runs");
            let passed = || {
                let (one, _other) = std::os::unix::net::UnixStream::pair().unwrap();
                Passed {
                    connection: OwnedFd::from(one),
                    doc: PassedDoc {
                        request: exec_request(),
                        carried: carried(),
                    },
                }
            };
            let first = execs.hold();
            let second = execs.hold();
            assert!(execs.pass(passed()).is_some(), "no hand-over keeps nothing");
            execs.hand_over();
            assert!(execs.pass(passed()).is_none(), "kept for the next image");
            drop(first);
            within(1).await.expect_err("one exec runs");
            drop(second);
            within(1).await.expect("each stopped or ended");
            assert!(execs.pass(passed()).is_none());
            assert_eq!(execs.held().len(), 2, "given back to follow on in place");
            assert!(execs.pass(passed()).is_some(), "it no longer hands over");
            assert!(execs.passed().is_empty());
        });
    }

    /// A wait for a slot of `room`, asked from `worktree`.
    fn waiting(room: &Shared, worktree: &str) -> Waiting {
        let repository = PathBuf::from("/host/r.git");
        let waiter = room.lock().wait(&repository, worktree, Some("main"));
        Waiting {
            execs: Arc::new(Execs::new()),
            stage: Stage::default(),
            room: room.clone(),
            repository,
            branch: "main".into(),
            cost: sluice_seams::DeclaredCost::EVEN_SHARE,
            waiter: Some(waiter),
            said: None,
            changed: room.subscribe(),
            runtime: tokio::runtime::Handle::current(),
            stopped: CancellationToken::new(),
        }
    }

    /// A room of one run.
    fn room_of_one() -> Shared {
        Shared::new(super::super::room::Room::new(
            sluice_seams::Cost {
                cores: 4,
                memory: 0,
            },
            1,
            0,
        ))
    }

    /// A slot whose run's start was refused is asked for again by the same
    /// wait, where it stood: another worktree's wait, asking between the
    /// two, is refused. Its command waits again meanwhile, and its wait goes
    /// with it.
    #[test]
    fn a_slot_given_back_is_asked_for_again_in_its_place() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let room = room_of_one();
            let mut first = waiting(&room, "/w/a");
            let mut second = waiting(&room, "/w/b");
            let mut changed = room.subscribe();
            let Ok(Some(Holds::Held(part))) = first.next(Duration::ZERO) else {
                panic!("the first in the line holds the slot");
            };
            assert!(changed.has_changed().unwrap(), "another is first now");
            changed.borrow_and_update();
            assert!(!first.stage.waits());
            assert_eq!(first.execs.unanswered(), 1);
            drop(part);
            assert!(matches!(
                second.next(Duration::ZERO),
                Ok(Some(Holds::Waiting(Why::Full)))
            ));
            // Refused, it waits as it did before it held the slot.
            room.drain("2026-12-20T09:00:00Z".into());
            assert!(matches!(
                first.next(Duration::ZERO),
                Ok(Some(Holds::Waiting(Why::Drained)))
            ));
            assert!(first.stage.waits());
            assert_eq!(first.execs.unanswered(), 0);
            room.open();
            let Ok(Some(Holds::Held(_part))) = first.next(Duration::ZERO) else {
                panic!("it holds the slot again");
            };
            assert_eq!(room.lock().waiting().sessions, 1);
            drop(first);
            assert_eq!(room.lock().waiting().sessions, 1, "the second's alone");
            drop(second);
            assert_eq!(room.lock().waiting().sessions, 0);
        });
    }

    /// A session's wait for a slot whose client stopped it lets its wait go
    /// at its next look, so it is counted nowhere.
    #[test]
    fn a_stopped_wait_for_a_slot_lets_its_wait_go() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let room = room_of_one();
            let mut waiting = waiting(&room, "/w/a");
            assert_eq!(room.lock().waiting().sessions, 1);
            waiting.stopped.cancel();
            assert!(matches!(waiting.next(Duration::ZERO), Ok(None)));
            assert_eq!(room.lock().waiting().sessions, 0, "counted nowhere");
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
                handing: None,
                parting: Parting::default(),
            };
            let (paused, ()) = tokio::join!(kit.tasks().core(move |_| pause.pause()), async {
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
