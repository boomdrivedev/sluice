//! `sluice host` answers each read from the state that it
//! keeps (`reads-go-through-the-resident@69134e5825d7`,
//! `one-read-in-flight@e99acda774d0`).
//!
//! A read names its client's folder and its command's arguments. The
//! connection's task resolves the folder to its repository, joined by the
//! host's map of folders, and takes the state the host keeps of the
//! repository, waiting within the read's bound only for the state reads of
//! the changes made before its ask, never for a round, a pass or a remote
//! (`a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`).
//! A read notes no repository, makes no task and
//! no reading, and calls for no ask of a remote
//! (`a-read-of-sluice-changes-nothing`). Then the read is one call on the
//! pool for blocking work, joined by the repository's map of reads: the
//! call binds the folder as the host holds it, runs the command's own code
//! into a buffer, keeps what it says on standard error, and drops the
//! binding before it returns. The call never goes to the repository's
//! worker, so a round never holds it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{anyhow, Context as _, Result};

use super::ask::{Here, Holding, HostProcess};
use super::changes::{alive, STILL_MAKING};
use super::joined::Joined;
use super::pass::Report;
use super::protocol::{Named, Output, Reading, Request, RoomView};
use super::room::Shared;
use super::tasks::Tasks;
use super::Hosting;
use crate::{Cli, Command};

/// What the host process joins of the reads: a folder's repository, by the
/// folder, and each read, by the repository and the request.
pub(crate) struct Reads {
    pub folders: Joined<PathBuf, Result<PathBuf, String>>,
    pub asks: std::sync::Mutex<std::collections::BTreeMap<PathBuf, Joined<String, Output>>>,
}

impl Reads {
    pub fn new(tasks: weir_resident::tasks::Tasks) -> Reads {
        Reads {
            folders: Joined::new(tasks),
            asks: Default::default(),
        }
    }

    /// `repository`'s map of reads.
    fn of(&self, repository: &Path, tasks: &weir_resident::tasks::Tasks) -> Joined<String, Output> {
        self.asks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(repository.to_path_buf())
            .or_insert_with(|| Joined::new(tasks.clone()))
            .clone()
    }
}

/// Whether `request` is a read that `sluice host` answers with `output`.
pub fn is_read(request: &Request) -> bool {
    matches!(
        request,
        Request::Status { .. }
            | Request::Overview { .. }
            | Request::Home { .. }
            | Request::Forecast { .. }
            | Request::Inbox { .. }
            | Request::Outcomes { .. }
            | Request::Checks { .. }
            | Request::CheckStatus { .. }
    )
}

/// The folder a read names, and whether it asked for JSON.
fn folder_of(request: &Request) -> (PathBuf, bool) {
    match request {
        Request::Status { folder, json, .. }
        | Request::Overview { folder, json, .. }
        | Request::Home { folder, json, .. }
        | Request::Forecast { folder, json, .. }
        | Request::Inbox { folder, json, .. }
        | Request::Outcomes { folder, json, .. }
        | Request::CheckStatus { folder, json, .. } => (folder.clone(), *json),
        Request::Checks { folder, .. } => (folder.clone(), true),
        _ => (PathBuf::new(), false),
    }
}

/// The caller's session variables that a read names.
fn caller_of(request: &Request) -> std::collections::BTreeMap<String, String> {
    match request {
        Request::Status { caller, .. }
        | Request::Overview { caller, .. }
        | Request::Home { caller, .. }
        | Request::Forecast { caller, .. }
        | Request::Inbox { caller, .. }
        | Request::Outcomes { caller, .. }
        | Request::Checks { caller, .. }
        | Request::CheckStatus { caller, .. } => caller.clone(),
        _ => Default::default(),
    }
}

/// The repository that holds `folder`, as its common git directory, read as
/// a command bound it: the words a command gave where it could not bind it.
pub fn resolve(folder: &Path) -> Result<PathBuf, String> {
    crate::profiles::local_refs::LocalRefs::open(folder)
        .and_then(|r| r.common_dir())
        .map_err(|e| format!("{e:#}"))
}

/// The output of a command that failed itself (exit 3): its words on
/// standard error, and as a JSON document on standard output where the
/// client asked for JSON, as `main` gave them.
pub fn failed(words: &str, json: bool) -> Output {
    let doc = crate::told::document(crate::told::Kind::Internal, words, &[]);
    failed_with(words, json.then_some(doc))
}

/// [`failed`] of the error `e` that ended a command, its document as
/// [`crate::told::failure`] tells it.
pub fn failed_by(e: &anyhow::Error, json: bool) -> Output {
    failed_with(&format!("{e:#}"), json.then(|| crate::told::failure(e)))
}

fn failed_with(words: &str, doc: Option<serde_json::Value>) -> Output {
    Output {
        stdout: doc.map(|doc| format!("{doc}\n")).unwrap_or_default(),
        stderr: vec![format!("sluice: {words}")],
        code: crate::INTERNAL,
        pass: None,
    }
}

/// The repository that holds `folder`, joined by the host's map of
/// folders. A panic of the resolve answers its words.
pub(crate) async fn resolved(hosting: &Hosting, folder: &Path) -> Result<PathBuf, String> {
    let resolving = folder.to_path_buf();
    let tasks = hosting.connected.clone();
    hosting
        .reads
        .folders
        .ask(folder.to_path_buf(), None, None, move || async move {
            tasks
                .core_caught(move |_| resolve(&resolving))
                .await
                .unwrap_or_else(|panicked| Err(format!("resolving the folder: {panicked}")))
        })
        .await
        .unwrap_or_else(|| Err("resolving the folder ended with no answer".to_string()))
}

/// Answer the read `request` from the reading the host keeps, noting
/// nothing and starting no reading (`a-read-of-sluice-changes-nothing`).
/// A panic of the read answers its words. A read that failed or was slow is
/// said on the host's log, and one answered well is not.
pub(crate) async fn answer(hosting: &Arc<Hosting>, request: Request) -> Output {
    let (said, asked) = (request.said(), tokio::time::Instant::now());
    let (mut at, _) = folder_of(&request);
    let output = answer_in(hosting, request, &mut at).await;
    super::own_log::read_ended(&at, &said, &output, asked.elapsed());
    output
}

/// [`answer`], with `at`, the request's folder, set to the repository that
/// holds it.
async fn answer_in(hosting: &Arc<Hosting>, request: Request, at: &mut PathBuf) -> Output {
    let (folder, json) = folder_of(&request);
    let tracker = hosting.connected.clone();
    let resolved = resolved(hosting, &folder).await;
    let repository = match resolved {
        Ok(r) => r,
        Err(words) => return failed(&words, json),
    };
    at.clone_from(&repository);
    let reading = hosting
        .tasks
        .kept(&repository, super::READ_TICK, super::read_for())
        .await;
    let key = serde_json::to_string(&request).unwrap_or_default();
    let changed = hosting.tasks.told_at(&repository);
    let held = hosting.clone();
    hosting
        .reads
        .of(&repository, &tracker)
        .ask(key, changed, None, move || async move {
            let runtime = tokio::runtime::Handle::current();
            let tasks = held.connected.clone();
            tasks
                .core_caught(move |_| {
                    render(&held, &repository, &folder, request, reading, runtime)
                })
                .await
                .unwrap_or_else(|panicked| failed(&format!("the read ended: {panicked}"), json))
        })
        .await
        .unwrap_or_else(|| failed("the read ended with no answer", json))
}

/// `repository`'s overview document, as `sluice overview --json` prints it
/// in its main folder, read after a reading that ended at `after`, joined
/// with each one-shot overview of that folder, and the moment its read
/// began, which orders the documents; `None` where the read printed
/// no document.
pub(crate) async fn document(
    hosting: &Arc<Hosting>,
    repository: PathBuf,
    after: super::joined::Moment,
) -> Option<(super::joined::Moment, serde_json::Value)> {
    let folder = super::tasks::open_dir(&repository);
    let request = Request::Overview {
        folder: folder.clone(),
        caller: Default::default(),
        json: true,
    };
    let reading = hosting.tasks.last_reading(&repository);
    let key = serde_json::to_string(&request).ok()?;
    let changed = Some(
        hosting
            .tasks
            .told_at(&repository)
            .map_or(after, |t| t.max(after)),
    );
    let held = hosting.clone();
    let tracker = hosting.connected.clone();
    let (at, said, asked) = (
        repository.clone(),
        request.said(),
        tokio::time::Instant::now(),
    );
    let (began, output) = hosting
        .reads
        .of(&repository, &tracker)
        .ask_dated(key, changed, None, move || async move {
            let runtime = tokio::runtime::Handle::current();
            let tasks = held.connected.clone();
            tasks
                .core_caught(move |_| {
                    render(&held, &repository, &folder, request, reading, runtime)
                })
                .await
                .unwrap_or_else(|panicked| failed(&format!("the read ended: {panicked}"), true))
        })
        .await?;
    super::own_log::read_ended(&at, &said, &output, asked.elapsed());
    Some((began, serde_json::from_str(output.stdout.trim()).ok()?))
}

/// The command a read runs, as `sluice` parses it from its client's
/// arguments; `None` for a request that is no read.
pub(crate) fn cli_of(request: Request) -> Option<Cli> {
    let path = |p: PathBuf| p.to_string_lossy().into_owned();
    let (command, json, worktree) = match request {
        // A number more than one branch holds is read on the one the
        // folder's worktree submitted it
        // to (`a-number-two-branches-hold-names-neither-alone`).
        Request::Status {
            folder,
            target,
            all,
            json,
            branch,
            ..
        } => (
            Some(Command::Status {
                target,
                all,
                json,
                branch,
            }),
            false,
            path(folder),
        ),
        Request::Overview { json, .. } => (
            Some(Command::Overview {
                json,
                watch: false,
                stdin: false,
            }),
            false,
            ".".to_string(),
        ),
        Request::Home { worktree, json, .. } => (None, json, path(worktree)),
        Request::Forecast {
            branch,
            worktree,
            head,
            after,
            json,
            ..
        } => (
            Some(Command::Submit {
                branch,
                after,
                priority: 0,
                no_wait: false,
                subject: Vec::new(),
                drive: None,
                check: true,
                head,
                match_head_commit: Vec::new(),
                status: false,
                worktree: vec![path(worktree)],
                json,
                confirm: false,
                confirm_landing: false,
                launch: None,
            }),
            false,
            ".".to_string(),
        ),
        Request::Inbox {
            worktree,
            json,
            confirm,
            new,
            ..
        } => (
            Some(Command::Inbox {
                worktree: path(worktree),
                json,
                confirm,
                new,
            }),
            false,
            ".".to_string(),
        ),
        Request::Outcomes {
            drive, after, json, ..
        } => (
            Some(Command::Outcomes { drive, after, json }),
            false,
            ".".to_string(),
        ),
        Request::CheckStatus {
            branch,
            revision,
            checks,
            json,
            ..
        } => (
            Some(Command::Check {
                revision,
                checks,
                branch,
                wait: false,
                timeout: None,
                status: true,
                again: false,
                json,
            }),
            false,
            ".".to_string(),
        ),
        _ => return None,
    };
    Some(Cli {
        command,
        json,
        worktree,
        otel: None,
        otel_service_name: None,
        otel_logs: None,
        otel_logs_limit: None,
        caller: None,
    })
}

/// A read takes no pause.
struct NoPause;

impl crate::Pause for NoPause {
    fn pause(&self) -> bool {
        false
    }
}

/// The read's one call: bind `folder` as the host holds it, run the
/// command's code with `reading` as the host process's answer, and give
/// what it printed, what it said on standard error and its exit code. The
/// binding is dropped before it returns.
fn render(
    hosting: &Hosting,
    repository: &Path,
    folder: &Path,
    request: Request,
    reading: Reading,
    runtime: tokio::runtime::Handle,
) -> Output {
    let json = folder_of(&request).1;
    let caller = caller_of(&request);
    // A step of `sluice check --wait` is no command line's.
    let asked = match &request {
        Request::Checks { asked, .. } => Some(asked.clone()),
        _ => None,
    };
    let cli = cli_of(request);
    if asked.is_none() && cli.is_none() {
        return failed("the request is no read", json);
    }
    let (ran, mut stderr) = crate::telemetry::capturing(|| -> Result<(i32, Vec<u8>)> {
        let bound = bind_read(hosting, repository, folder, reading, runtime)?;
        let clock = super::clock::TokioClock::new();
        let mut out = Vec::new();
        let code = crate::caller::as_caller(caller, || {
            if let Some(asked) = &asked {
                use crate::exec::Host as _;
                let s = sluice_core::Sluice::new(bound.seams(), &clock).as_peer(bound.peer());
                return crate::check::stands(&s, asked, &mut out);
            }
            crate::run(
                cli.expect("a read's command"),
                bound.seams(),
                &bound,
                &bound.branch,
                &*bound.pulls,
                &clock,
                &NoPause,
                &mut out,
            )
        })?;
        Ok((code, out))
    });
    match ran {
        Ok((code, out)) => Output {
            stdout: String::from_utf8_lossy(&out).into_owned(),
            stderr,
            code,
            pass: None,
        },
        Err(e) => {
            let mut output = failed(&format!("{e:#}"), json);
            stderr.append(&mut output.stderr);
            output.stderr = stderr;
            output
        }
    }
}

/// The binding a read's call reads `folder` with, as the host holds the
/// repository: the host's settings as the file holds them now, the results
/// from the host process's index, what the last ask read as last fetched,
/// and the host process as the read takes it.
fn bind_read(
    hosting: &Hosting,
    repository: &Path,
    folder: &Path,
    reading: Reading,
    runtime: tokio::runtime::Handle,
) -> Result<crate::profiles::Bound> {
    bind_read_with(
        hosting,
        repository,
        folder,
        reading,
        runtime,
        crate::retry::Policy::command(),
    )
}

/// [`bind_read`], every call to a remote under `policy`.
fn bind_read_with(
    hosting: &Hosting,
    repository: &Path,
    folder: &Path,
    reading: Reading,
    runtime: tokio::runtime::Handle,
    policy: crate::retry::Policy,
) -> Result<crate::profiles::Bound> {
    // A read reads the host's settings as its command read them as it
    // started; a round takes a change up only between rounds.
    let settings =
        crate::instance::Instance::read().unwrap_or_else(|_| hosting.settings.instance());
    let bound = crate::profiles::Bound::open_holding(
        folder,
        std::env::current_exe()?,
        settings,
        Arc::new(policy.recording_where_set()),
        &hosting.tokens,
        Some(&hosting.stores),
        &hosting.programs,
    )?;
    bound.git.seed(reading.stale.clone());
    bound.git.reads();
    let bound = crate::profiles::Bound {
        host_process: answering(hosting, repository, reading, runtime),
        ..bound
    };
    Ok(bound)
}

/// The host process as a call of `sluice host` on `repository` asks it:
/// `reading`, a reading afresh where a forecast asks one, and the room as
/// it holds it; nothing it is told, and no socket of its own.
pub(crate) fn answering(
    hosting: &Hosting,
    repository: &Path,
    reading: Reading,
    runtime: tokio::runtime::Handle,
) -> Box<dyn HostProcess> {
    Box::new(Answering {
        room: hosting.room.clone(),
        named: hosting.named.clone(),
        reading,
        tasks: hosting.tasks.clone(),
        repository: repository.to_path_buf(),
        runtime,
    })
}

/// Take the wait's step `ask` and send its answer on `writer`, with a
/// `stderr` line every [`STILL_MAKING`] until then, as a change's client
/// gets
/// (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change`),
/// so a client that bounds its wait for each line waits while the step
/// lasts. A client that leaves stops nothing: the step is taken, and the
/// error says its answer did not reach its client.
pub(crate) async fn wait_on(
    hosting: &Arc<Hosting>,
    folder: PathBuf,
    caller: std::collections::BTreeMap<String, String>,
    ask: super::protocol::WaitAsk,
    writer: &mut (impl tokio::io::AsyncWrite + Unpin),
) -> Result<()> {
    use super::protocol::{Answer, WaitStep};
    let taking = async {
        let at = folder.clone();
        let answer = wait(hosting, folder, caller, ask).await;
        if let Answer::Waited(WaitStep::Ended(output)) = &answer {
            // A step waits as long as it is asked to: none is slow.
            super::own_log::read_ended(&at, "a wait's step", output, Default::default());
        }
        answer
    };
    alive(writer, taking, STILL_MAKING, still_waiting)
        .await
        .context("the wait's step was taken, and its answer did not reach its client")
}

/// The line that says a wait's step still reads, `since` after it was asked.
fn still_waiting(since: std::time::Duration) -> String {
    format!(
        "waiting: sluice host is reading what the wait follows ({}s since it was asked)",
        since.as_secs()
    )
}

/// Answer a wait's step: the folder resolved and the repository read as a
/// read's are, then one core call that binds the folder and takes the step.
/// A panic of the step ends the wait with its words.
async fn wait(
    hosting: &Arc<Hosting>,
    folder: PathBuf,
    caller: std::collections::BTreeMap<String, String>,
    ask: super::protocol::WaitAsk,
) -> super::protocol::Answer {
    use super::protocol::{Answer, WaitStep};
    let json = ask.json;
    let repository = match resolved(hosting, &folder).await {
        Ok(r) => r,
        Err(words) => return Answer::Waited(WaitStep::Ended(failed(&words, json))),
    };
    super::note(hosting, &repository);
    let reading = hosting
        .tasks
        .read(&repository, super::READ_TICK, super::read_for(), false)
        .await;
    let held = hosting.clone();
    let settles = repository.clone();
    let runtime = tokio::runtime::Handle::current();
    // A forge read of a pull request's step is tried again until the
    // wait's own time runs out, as the wait tried
    // it (`every-call-to-a-remote-runs-under-one-retry-policy`).
    let until = ask
        .deadline
        .as_deref()
        .and_then(|d| d.parse::<chrono::DateTime<chrono::Utc>>().ok())
        .map(|d| {
            let left = (d - chrono::Utc::now()).to_std().unwrap_or_default();
            std::time::Instant::now() + left
        });
    // Where passes are taken only when asked, the step is at the wait's own
    // time, as its passes are.
    let at = hosting.named.asked_only.then_some(ask.at);
    let tasks = held.connected.clone();
    let stepped = tasks
        .core_caught(move |_| {
            let (ran, stderr) = crate::telemetry::capturing(|| {
                let within = Some(folder.clone());
                crate::caller::in_folder(
                    caller,
                    within,
                    || -> Result<(crate::WaitStepped, Vec<u8>)> {
                        let policy = crate::retry::Policy::waiting(until);
                        let bound =
                            bind_read_with(&held, &repository, &folder, reading, runtime, policy)?;
                        // The requests the waits on the repository follow,
                        // as the last step left what GitHub said of them.
                        bound.pulls.remember(held.followed(&repository));
                        let real = super::clock::TokioClock::new();
                        let asked = crate::Skipped::new(std::time::Duration::ZERO);
                        let clock: &dyn sluice_core::Clock = match at {
                            Some(at) => {
                                asked.set(at);
                                &asked
                            }
                            None => &real,
                        };
                        let s = sluice_core::Sluice::new(bound.seams(), clock)
                            .as_peer(crate::exec::Host::peer(&bound))
                            .holding();
                        let mut out = Vec::new();
                        // The spent allowance the wait has said already,
                        // which this step says no more.
                        let told = ask
                            .pull
                            .as_ref()
                            .and_then(|p| p.told)
                            .or(ask.pulls.as_ref().and_then(|p| p.told));
                        let ask = past_its_time(ask, clock.now());
                        let (stepped, told) = crate::caller::telling(told, || {
                            crate::wait_step(&s, &bound, &*bound.pulls, clock, &ask, &mut out)
                        });
                        held.keep_followed(&repository, bound.pulls.remembered());
                        let stepped = match stepped? {
                            crate::WaitStepped::Pull(mut p) => {
                                p.told = told;
                                crate::WaitStepped::Pull(p)
                            }
                            crate::WaitStepped::Pulls(mut p) => {
                                p.told = told;
                                crate::WaitStepped::Pulls(p)
                            }
                            other => other,
                        };
                        Ok((stepped, out))
                    },
                )
            });
            (ran, stderr)
        })
        .await;
    let (ran, mut stderr) = match stepped {
        Ok(stepped) => stepped,
        Err(panicked) => {
            return Answer::Waited(WaitStep::Ended(failed(
                &format!("the wait ended: {panicked}"),
                json,
            )))
        }
    };
    match ran {
        // A step that ends the wait may have read the records in the middle
        // of a pass, its landing written and what follows it, its
        // checkout's release, not yet: it names the last pass reported once
        // that pass ends, and the wait says its report first.
        Ok((crate::WaitStepped::Ended(code), out)) => {
            let pass = hosting.tasks.settled(&settles, super::read_for()).await;
            Answer::Waited(WaitStep::Ended(Output {
                stdout: String::from_utf8_lossy(&out).into_owned(),
                stderr,
                code,
                pass,
            }))
        }
        Ok((crate::WaitStepped::Follow(own, follows), out)) => Answer::Waited(WaitStep::Follow {
            own,
            follows,
            said: String::from_utf8_lossy(&out).into_owned(),
            stderr,
        }),
        Ok((crate::WaitStepped::Pull(pull), out)) => Answer::Waited(WaitStep::Pull {
            pull: Box::new(pull),
            said: String::from_utf8_lossy(&out).into_owned(),
            stderr,
        }),
        Ok((crate::WaitStepped::Pulls(pulls), out)) => Answer::Waited(WaitStep::Pulls {
            pulls: Box::new(pulls),
            said: String::from_utf8_lossy(&out).into_owned(),
            stderr,
        }),
        Err(e) => {
            let mut output = failed(&format!("{e:#}"), json);
            stderr.append(&mut output.stderr);
            output.stderr = stderr;
            Answer::Waited(WaitStep::Ended(output))
        }
    }
}

/// A wait asks the forge nothing past its own time. A pull request's step
/// that reaches `sluice host` once the wait's deadline has passed, its
/// bound and its reading waited for, is its last: it says the request as it
/// stands and exits as out of time, reading no forge, so a wait's reads of
/// its request fit within its `--timeout` however long a step took
/// to arrive.
fn past_its_time(
    mut ask: super::protocol::WaitAsk,
    now: chrono::DateTime<chrono::Utc>,
) -> super::protocol::WaitAsk {
    let deadline = ask
        .deadline
        .as_deref()
        .and_then(|d| d.parse::<chrono::DateTime<chrono::Utc>>().ok());
    if ask.stopped.is_none() && ask.pull.is_some() && deadline.is_some_and(|d| now >= d) {
        ask.stopped = Some(crate::WAITING);
    }
    ask
}

/// The host process as a read's call asks it: the reading the connection's
/// task took, the reading kept now where a forecast asks one afresh, and
/// the room as it holds it.
struct Answering {
    room: Shared,
    named: Named,
    reading: Reading,
    tasks: Tasks,
    repository: PathBuf,
    runtime: tokio::runtime::Handle,
}

impl HostProcess for Answering {
    fn asked_only(&self) -> bool {
        self.named.asked_only
    }

    fn note(&self, _: &Here<'_, '_>) -> Result<()> {
        Ok(())
    }

    fn serve(&self, _: &Here<'_, '_>) -> Result<()> {
        Ok(())
    }

    fn reach(&self, _: &Here<'_, '_>) -> Result<()> {
        Ok(())
    }

    fn step(&self, _: &Here<'_, '_>, _: &str) -> Result<serde_json::Value> {
        Err(anyhow!("a read runs no round"))
    }

    fn pass(&self, _: &Here<'_, '_>) -> Result<Report> {
        Err(anyhow!("a read runs no pass"))
    }

    /// The reading the read took; with `afresh`, a forecast's second ask,
    /// the reading the host keeps now, since a read starts no reading and
    /// calls for no ask of a remote (`a-read-of-sluice-changes-nothing`).
    fn read(&self, _: &Here<'_, '_>, afresh: bool) -> Result<Reading> {
        if !afresh {
            return Ok(self.reading.clone());
        }
        Ok(self.runtime.block_on(self.tasks.kept(
            &self.repository,
            super::READ_TICK,
            super::read_for(),
        )))
    }

    fn hold<'a>(
        &'a self,
        _: &Here<'a, '_>,
        _: &super::protocol::PartAsk,
    ) -> Result<Box<dyn Holding + 'a>> {
        Err(anyhow!("a read holds no room"))
    }

    fn room(&self, _: &Here<'_, '_>) -> Result<Option<(Named, RoomView)>> {
        Ok(Some((self.named.clone(), super::view_of(&self.room)?)))
    }

    fn subscribe<'a>(
        &'a self,
        _: Option<&'a Here<'a, 'a>>,
        _: Vec<super::protocol::Added>,
    ) -> Result<Box<dyn super::ask::Subscription + 'a>> {
        Err(anyhow!("a read subscribes to nothing"))
    }

    fn pass_of(
        &self,
        _: Option<&Here<'_, '_>>,
        _: &Path,
        _: &dyn sluice_core::Clock,
    ) -> Result<Report> {
        Err(anyhow!("a read runs no pass"))
    }

    fn wait(
        &self,
        _: Option<&Here<'_, '_>>,
        _: &Path,
        _: &super::protocol::WaitAsk,
    ) -> Result<super::protocol::WaitStep> {
        Err(anyhow!("a read asks no wait"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_process::protocol::{PullWait, WaitAsk};

    /// A pull request's step that reaches `sluice host` past its wait's
    /// deadline reads no forge, and one within it, or a wait's first step,
    /// steps as asked.
    #[test]
    fn a_pull_step_past_its_waits_time_reads_no_forge() {
        crate::in_kit(|kit, _| {
            let now = crate::kit_now(&kit);
            let ask = |deadline: chrono::DateTime<chrono::Utc>, pull: bool| WaitAsk {
                pull: pull.then(|| Box::new(PullWait::default())),
                deadline: Some(deadline.to_rfc3339()),
                ..Default::default()
            };
            let late = past_its_time(ask(now - chrono::TimeDelta::seconds(1), true), now);
            assert_eq!(late.stopped, Some(crate::WAITING));
            let within = past_its_time(ask(now + chrono::TimeDelta::seconds(1), true), now);
            assert_eq!(within.stopped, None);
            let first = past_its_time(ask(now - chrono::TimeDelta::seconds(1), false), now);
            assert_eq!(
                first.stopped, None,
                "a wait's first step is taken whatever its time"
            );
            let stopped = WaitAsk {
                stopped: Some(crate::STOPPED),
                ..ask(now - chrono::TimeDelta::seconds(1), true)
            };
            assert_eq!(past_its_time(stopped, now).stopped, Some(crate::STOPPED));
        })
    }

    /// branch-reads' "A wait of an hour": a wait's step that lasts gives its
    /// client a line every ten seconds, each saying since when, and then its
    /// answer; one answered as its first line is due sends its answer alone.
    #[tokio::test(flavor = "current_thread", start_paused = true)]
    async fn a_wait_that_lasts_gives_a_line_every_ten_seconds() {
        use crate::host_process::protocol::{Answer, WaitStep};
        use std::time::Duration;
        use tokio::io::AsyncBufReadExt;
        let ended = || {
            Answer::Waited(WaitStep::Ended(Output {
                stdout: "#7 landed\n".into(),
                stderr: Vec::new(),
                code: 0,
                pass: None,
            }))
        };
        for (lasts, lines) in [(10, 0), (25, 2), (3600, 359)] {
            let (client, mut host) = tokio::io::duplex(1 << 16);
            let taking = async move {
                tokio::time::sleep(Duration::from_secs(lasts)).await;
                ended()
            };
            let host =
                tokio::spawn(
                    async move { alive(&mut host, taking, STILL_MAKING, still_waiting).await },
                );
            let mut read = tokio::io::BufReader::new(client).lines();
            let mut said = Vec::new();
            let answer = loop {
                let line = tokio::time::timeout(Duration::from_secs(11), read.next_line())
                    .await
                    .expect("a line every ten seconds")
                    .unwrap()
                    .expect("a line");
                match serde_json::from_str::<Answer>(&line).unwrap() {
                    Answer::Stderr(words) => said.push(words),
                    other => break other,
                }
            };
            host.await.unwrap().expect("answered");
            assert_eq!(answer, ended());
            assert_eq!(said.len(), lines, "{lasts}s");
            for (n, line) in said.iter().enumerate() {
                let since = format!("({}s since it was asked)", 10 * (n + 1));
                assert!(line.contains(&since), "{line}");
            }
        }
    }

    /// A status of a number is run as from the folder its client ran in, so
    /// a number more than one branch holds is read on the one that folder's
    /// worktree submitted it to.
    #[test]
    fn a_status_runs_as_from_its_clients_folder() {
        let cli = cli_of(Request::Status {
            folder: "/w/feat".into(),
            caller: Default::default(),
            target: Some("26".into()),
            all: false,
            json: true,
            branch: None,
        })
        .expect("a status is a read");
        assert_eq!(cli.worktree, "/w/feat");
    }
}
