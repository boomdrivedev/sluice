//! `sluice host` makes each
//! change (`residents-do-the-network-and-git-work@a2d68cf95ffe`).
//!
//! A change names its client's folder, its command's arguments and its
//! caller's session and trace context. The connection's task resolves the
//! folder to its repository, as a read's is, and the change is one call on
//! the pool for blocking work: the call binds the repository as the host
//! holds it, takes the branch's lock where the command took it, runs the
//! command's own code into a buffer with the caller's variables and folder
//! in place of the host process's own, keeps what it says on standard
//! error, and drops the binding before it returns. A change is joined with
//! no other ask, and takes no slot of `[runs] max`
//! (`runs-max-counts-checks-only@2409f7ec2f4f`). Once the call ends,
//! `sluice host` tells the repository's scheduler that a change was made,
//! as `serve` told it. `sluice previews` is answered so too: its listing
//! frees each preview whose checkout is gone, which a read's binding, which
//! writes nothing, could not.
//!
//! A change waits for its repository's pass in flight and the changes
//! asked before it, then is made; on a loaded host, with a push to a
//! remote, that takes longer than a client waits for a line. So until it
//! answers, `sluice host` sends a `stderr` line every ten seconds, which
//! says where the change stands
//! (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change`).
//! A client that leaves stops nothing: the change is made, and the log says
//! its answer did not reach its client.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};

use super::protocol::{Answer, Output, Reading, Request, Submitted};
use super::reads::{answering, failed, failed_by, resolved};
use super::Hosting;
use crate::{Cli, Command};

/// Whether `request` is a change that `sluice host` makes.
pub fn is_change(request: &Request) -> bool {
    matches!(
        request,
        Request::Submit { .. }
            | Request::SubmitCommit { .. }
            | Request::Amend { .. }
            | Request::Withdraw { .. }
            | Request::Confirm { .. }
            | Request::Release { .. }
            | Request::Branch { .. }
            | Request::Protect { .. }
            | Request::Previews { .. }
            | Request::Check { .. }
            | Request::ForgeCheck { .. }
            | Request::Init { .. }
            | Request::PoolCheck { .. }
            | Request::MarkEarlier { .. }
    )
}

/// Whether `request`, which `sluice host` answers as it answers a change,
/// is a read: `sluice submit --status`, `sluice forge check` and `sluice
/// pool check`. For a read, it notes no repository in its index, tells its
/// scheduler of no change and wakes no
/// pass (`a-read-of-sluice-changes-nothing`).
pub fn is_read(request: &Request) -> bool {
    match request {
        Request::Submit { submit, .. } | Request::SubmitCommit { submit, .. } => submit.status,
        Request::ForgeCheck { .. } | Request::PoolCheck { .. } => true,
        _ => false,
    }
}

/// The folder a change names, its caller, and whether it asked for JSON.
fn parts(request: &Request) -> (PathBuf, BTreeMap<String, String>, bool) {
    match request {
        Request::Submit {
            folder,
            caller,
            submit,
        }
        | Request::SubmitCommit {
            folder,
            caller,
            submit,
        } => (folder.clone(), caller.clone(), submit.json),
        Request::Amend {
            folder,
            caller,
            json,
            ..
        }
        | Request::Withdraw {
            folder,
            caller,
            json,
            ..
        }
        | Request::Confirm {
            folder,
            caller,
            json,
            ..
        }
        | Request::Release {
            folder,
            caller,
            json,
            ..
        }
        | Request::Protect {
            folder,
            caller,
            json,
            ..
        }
        | Request::Previews {
            folder,
            caller,
            json,
        } => (folder.clone(), caller.clone(), *json),
        Request::Branch {
            folder,
            caller,
            branch,
        } => (folder.clone(), caller.clone(), branch_json(branch)),
        Request::Check {
            folder,
            caller,
            check,
        } => (folder.clone(), caller.clone(), check.json),
        Request::ForgeCheck {
            folder,
            caller,
            json,
            ..
        } => (folder.clone(), caller.clone(), *json),
        Request::Init { folder, caller, .. }
        | Request::PoolCheck { folder, caller, .. }
        | Request::MarkEarlier { folder, caller, .. } => (folder.clone(), caller.clone(), false),
        _ => (PathBuf::new(), BTreeMap::new(), false),
    }
}

fn branch_json(command: &crate::BranchCommand) -> bool {
    match command {
        crate::BranchCommand::Create { json, .. }
        | crate::BranchCommand::Delete { json, .. }
        | crate::BranchCommand::SetAside { json, .. }
        | crate::BranchCommand::Accept { json, .. }
        | crate::BranchCommand::Lead { json, .. } => *json,
    }
}

/// The answer `output` makes of a change: a submit's is `submitted`,
/// which names no wait where it ended.
fn answered(submit: bool, output: Output) -> Answer {
    match submit {
        true => Answer::Submitted(Submitted {
            output,
            wait: None,
            queued: false,
        }),
        false => Answer::Output(output),
    }
}

/// How often `sluice host` tells a change's client that the change is
/// still being made, until it answers: a sixth of the 60 seconds that flume
/// waits for each line, so a client that bounds its wait for each line
/// waits while the host works
/// (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change`).
pub(crate) const STILL_MAKING: Duration = Duration::from_secs(10);

/// Where a change stands, as its lines to its client say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Standing {
    /// Asked, and waiting for its repository's pass in flight and the
    /// changes asked before it.
    Waiting = 0,
    /// Being made.
    Making = 1,
}

/// A change's standing, which its call moves on and its lines read.
#[derive(Clone, Default)]
pub(crate) struct Stands(Arc<AtomicU8>);

impl Stands {
    fn now(&self) -> Standing {
        match self.0.load(Ordering::SeqCst) {
            0 => Standing::Waiting,
            _ => Standing::Making,
        }
    }

    fn set(&self, standing: Standing) {
        self.0.store(standing as u8, Ordering::SeqCst);
    }
}

/// What a change is called in the lines that say it is still being made.
fn called(request: &Request) -> &'static str {
    match request {
        Request::Submit { submit, .. } | Request::SubmitCommit { submit, .. } => {
            match submit.status {
                true => "read of the submission",
                false => "submit",
            }
        }
        Request::Amend { .. } => "amend",
        Request::Withdraw { .. } => "withdrawal",
        Request::Confirm { .. } => "confirmation",
        Request::Release { .. } => "release",
        Request::Branch { .. } => "branch change",
        Request::Protect { .. } => "protection",
        Request::Previews { .. } => "listing of previews",
        Request::Check { .. } => "ask for checks",
        Request::ForgeCheck { .. } => "forge check",
        Request::Init { .. } => "init",
        Request::PoolCheck { .. } => "pool check",
        Request::MarkEarlier { .. } => "marking of earlier records",
        _ => "change",
    }
}

/// The line that says the change `called` still stands as `standing`,
/// `since` after it was asked.
fn still(called: &str, standing: Standing, since: Duration) -> String {
    let since = since.as_secs();
    match standing {
        Standing::Waiting => format!(
            "waiting: sluice host makes the {called} once the pass in flight and the changes \
             asked before it on this repository end ({since}s since it was asked)"
        ),
        Standing::Making => {
            format!("waiting: sluice host is making the {called} ({since}s since it was asked)")
        }
    }
}

/// Make the change `request` and send its answer on `writer`, with a
/// `stderr` line every [`STILL_MAKING`] until then that says where it
/// stands (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change`).
/// A client that leaves stops nothing: the change is made, and the error
/// says its answer did not reach its client.
pub(crate) async fn answer_on(
    hosting: &Arc<Hosting>,
    request: Request,
    kernel: &impl super::claims::Kernel,
    writer: &mut (impl tokio::io::AsyncWrite + Unpin),
) -> Result<()> {
    let called = called(&request);
    let stands = Stands::default();
    let making = answer(hosting, request, kernel, stands.clone());
    alive(writer, making, STILL_MAKING, |since| {
        still(called, stands.now(), since)
    })
    .await
    .with_context(|| format!("the {called} was made, and its answer did not reach its client"))
}

/// `making`'s answer sent on `writer` once it comes, and until then a
/// `stderr` line of `said` at each `every` since the ask; an answer that
/// comes as a line is due is sent alone. Once a line cannot
/// reach the client, nothing more is sent, `making` is still awaited to its
/// end, and the first failure is the error.
pub(crate) async fn alive(
    writer: &mut (impl tokio::io::AsyncWrite + Unpin),
    making: impl std::future::Future<Output = Answer>,
    every: Duration,
    said: impl Fn(Duration) -> String,
) -> Result<()> {
    let asked = tokio::time::Instant::now();
    let mut ticks = tokio::time::interval_at(asked + every, every);
    let mut gone = None;
    tokio::pin!(making);
    let answer = loop {
        // An answer ready with a line due is sent alone.
        tokio::select! {
            biased;
            answer = &mut making => break answer,
            _ = ticks.tick(), if gone.is_none() => {
                let line = Answer::Stderr(said(asked.elapsed()));
                if let Err(e) = super::send(writer, &line).await {
                    gone = Some(e);
                }
            }
        }
    };
    match gone {
        Some(e) => Err(e),
        None => super::send(writer, &answer).await,
    }
}

/// Make the change `request`, sent by `kernel`'s sender. A submit that no
/// `--status` reads is checked against the claims of worktrees first: one
/// that names a claimed worktree or branch and does not come from its
/// submitter runs nothing and is answered with the refusal, with no wait
/// (`a-worktree-names-its-one-submitter`). A panic of the change answers
/// its words. Each change made is one line of the host's log, and each that
/// failed or was refused is one with its reason, then a count; a read that
/// was answered is none.
pub(crate) async fn answer(
    hosting: &Arc<Hosting>,
    request: Request,
    kernel: &impl super::claims::Kernel,
    stands: Stands,
) -> Answer {
    let (mut at, _, _) = parts(&request);
    let said = request.said();
    let reads = is_read(&request) || matches!(request, Request::Previews { .. });
    let answer = answer_in(hosting, request, kernel, stands, &mut at).await;
    let output = match &answer {
        Answer::Output(output) | Answer::Submitted(Submitted { output, .. }) => output,
        _ => return answer,
    };
    if reads {
        super::own_log::read_ended(&at, &said, output, Duration::ZERO);
        return answer;
    }
    let line = format!("sluice host: {}: change {said}", at.display());
    match output.code {
        crate::LANDED | crate::WITHDRAWN | crate::WAITING => super::log(&line),
        code => super::log_again(&format!(
            "{line}, exit {code}: {}",
            super::own_log::words_of(output)
        )),
    }
    answer
}

/// [`answer`], with `at`, the request's folder, set to the repository that
/// holds it.
async fn answer_in(
    hosting: &Arc<Hosting>,
    request: Request,
    kernel: &impl super::claims::Kernel,
    stands: Stands,
    at: &mut PathBuf,
) -> Answer {
    let (folder, _, json) = parts(&request);
    let submit = request.submit().is_some();
    let reads = is_read(&request);
    let repository = match resolved(hosting, &folder).await {
        Ok(r) => r,
        Err(words) => return answered(submit, failed(&words, json)),
    };
    at.clone_from(&repository);
    if let Some(asked) = request.submit() {
        if !asked.status {
            if let Some(refused) = claimed(hosting, kernel, &folder, asked).await {
                return answered(true, refused);
            }
        }
    }
    // What an ask for checks names is read before the change is made, with
    // no lock held: the runner can take minutes to say which tasks a
    // revision has, and no round waits for it.
    let mut asked = None;
    if let Request::Check { check, .. } = &request {
        stands.set(Standing::Making);
        let (held, read_in, check) = (hosting.clone(), repository.clone(), check.clone());
        let (folder, caller, _) = parts(&request);
        let runtime = tokio::runtime::Handle::current();
        let read = hosting
            .connected
            .core_caught(move |_| read_check(&held, &read_in, folder, caller, &check, runtime))
            .await
            .unwrap_or_else(|panicked| Err(failed(&format!("the ask ended: {panicked}"), json)));
        match read {
            Ok(read) => asked = Some(read),
            Err(output) => return Answer::Output(output),
        }
        stands.set(Standing::Waiting);
    }
    let held = hosting.clone();
    let made_in = repository.clone();
    let runtime = tokio::runtime::Handle::current();
    let changing = hosting.tasks.changing(&repository);
    let made = hosting
        .connected
        .core_caught(move |_| {
            // The repository's pass in flight ends first, and none begins
            // until the change is made.
            let _whole = changing.write().unwrap_or_else(|e| e.into_inner());
            stands.set(Standing::Making);
            make(&held, &made_in, request, asked, runtime)
        })
        .await
        .unwrap_or_else(|panicked| {
            answered(
                submit,
                failed(&format!("the change ended: {panicked}"), json),
            )
        });
    // A read changed nothing: the repository is noted nowhere and its
    // scheduler is told nothing (`a-read-of-sluice-changes-nothing`).
    if reads {
        return made;
    }
    // In place of `serve`: the repository noted, once the change is made,
    // so the watch that takes it in reads it after the change; no reading
    // begun before the change is current; and the repository is passed at
    // once, or held for the next ask where passes are taken only when
    // asked.
    super::note(hosting, &repository);
    hosting.tasks.told(&repository);
    let task = hosting.tasks.handle(&repository);
    if !hosting.named.asked_only {
        task.wake();
    }
    made
}

/// The refusal of the submit `asked` from `folder`, sent by `kernel`'s
/// sender, where it names a claim whose submitter did not send it, as
/// [`super::claims::refusal`] gives it; none where it names no claim or
/// its submitter sent it. The claims are read on the pool for blocking
/// work; where they cannot be read, the submit is refused with the cause,
/// since none can be checked.
async fn claimed(
    hosting: &Arc<Hosting>,
    kernel: &impl super::claims::Kernel,
    folder: &Path,
    asked: &super::protocol::SubmitAsk,
) -> Option<Output> {
    let (claims, at, named) = (hosting.claims.clone(), folder.to_path_buf(), asked.clone());
    let gathered = hosting
        .connected
        .core(move |_| {
            claims
                .standing_now()
                .map(|standing| super::claims::gathered(&standing, &at, &named))
        })
        .await;
    match gathered {
        Ok(gathered) => {
            super::claims::refusal(kernel, &gathered, asked.worktree.len() > 1, asked.json).await
        }
        Err(e) => Some(failed(
            &format!("reading the claims of worktrees failed, so nothing was submitted: {e:#}"),
            asked.json,
        )),
    }
}

/// What `check` names, read from `folder`: the ask to write, or what the
/// command prints where it is refused or could not be read.
fn read_check(
    hosting: &Hosting,
    repository: &Path,
    folder: PathBuf,
    caller: BTreeMap<String, String>,
    check: &super::protocol::CheckAsk,
    runtime: tokio::runtime::Handle,
) -> std::result::Result<(sluice_core::Asked, Vec<String>), Output> {
    use crate::exec::Host as _;
    let within = Some(folder.clone());
    let (ran, mut stderr) = crate::telemetry::capturing(|| {
        crate::caller::in_folder(caller, within, || {
            let policy = crate::retry::Policy::command();
            let bound = bind(hosting, repository, &folder, policy, runtime)?;
            let clock = super::clock::TokioClock::new();
            let s = sluice_core::Sluice::new(bound.seams(), &clock).as_peer(bound.peer());
            crate::check::read(&s, &bound, check)
        })
    });
    let refused = match ran {
        Ok(Ok(asked)) => return Ok((asked, stderr)),
        Ok(Err(refused)) => refused,
        Err(e) => {
            let mut output = failed(&format!("{e:#}"), check.json);
            stderr.append(&mut output.stderr);
            output.stderr = stderr;
            return Err(output);
        }
    };
    let mut out = Vec::new();
    let code = refused.say(check.json, &mut out);
    Err(Output {
        stdout: String::from_utf8_lossy(&out).into_owned(),
        stderr,
        code: code.unwrap_or(crate::INTERNAL),
        pass: None,
    })
}

/// The binding a change is made over: `folder` as the host holds
/// `repository`, each call to a remote under `policy`.
fn bind(
    hosting: &Hosting,
    repository: &Path,
    folder: &Path,
    policy: crate::retry::Policy,
    runtime: tokio::runtime::Handle,
) -> Result<crate::profiles::Bound> {
    let bound = crate::profiles::Bound::open_holding(
        folder,
        std::env::current_exe()?,
        // A change reads the host's settings as its command read
        // them as it started; a round takes a change up only
        // between rounds.
        crate::instance::Instance::read().unwrap_or_else(|_| hosting.settings.instance()),
        Arc::new(policy.recording_where_set()),
        &hosting.tokens,
        Some(&hosting.stores),
        &hosting.programs,
    )?;
    Ok(crate::profiles::Bound {
        host_process: answering(hosting, repository, Reading::default(), runtime),
        ..bound
    })
}

/// What a change's call made.
enum Made {
    Code(i32),
    Submitted(crate::Submitted),
}

/// The change's one call: bind the folder as the host holds the repository,
/// run the command's code with the caller's variables and folder, and give
/// what it printed, what it said on standard error and its exit code. The
/// binding is dropped before it returns.
fn make(
    hosting: &Hosting,
    repository: &Path,
    request: Request,
    asked: Option<(sluice_core::Asked, Vec<String>)>,
    runtime: tokio::runtime::Handle,
) -> Answer {
    let (folder, caller, json) = parts(&request);
    let submit = request.submit().is_some();
    // The trace context the command was started under, which its span
    // nests in and its submission keeps
    // (`a-command-nests-its-span-under-its-callers-trace-context`,
    // `a-round-links-to-each-submissions-trace-context`).
    let traced = crate::telemetry::Caller::read(caller.iter());
    let within = Some(folder.clone());
    let (ran, mut stderr) = crate::telemetry::capturing(|| {
        crate::caller::in_folder(caller, within, || -> Result<(Made, Vec<u8>)> {
            // The retry policy its command ran under
            // (`every-call-to-a-remote-runs-under-one-retry-policy`): a
            // waiting submit waits out a spent allowance, and one that does
            // not wait stops on it at once.
            let policy = match request.submit() {
                Some(submit) if submit.no_wait => crate::retry::Policy::command().unpaused(),
                Some(submit) if !submit.status => crate::retry::Policy::waiting(None),
                _ => crate::retry::Policy::command(),
            };
            let bound = bind(hosting, repository, &folder, policy, runtime)?;
            let clock = super::clock::TokioClock::new();
            let mut out = Vec::new();
            if let (Request::Check { check, .. }, Some((asked, said))) = (&request, &asked) {
                use crate::exec::Host as _;
                said.iter().for_each(|line| crate::telemetry::say(line));
                let s = sluice_core::Sluice::new(bound.seams(), &clock).as_peer(bound.peer());
                let code = crate::telemetry::command(traced.as_ref(), "sluice check", || {
                    crate::check::write(&s, asked, check, &mut out)
                })?;
                return Ok((Made::Code(code), out));
            }
            let cli = Cli {
                caller: traced,
                ..cli_of(request)
            };
            let made = match submit {
                true => {
                    // A submit's own read of its request is what its
                    // wait's first step follows on from. `--status` reads
                    // the forge afresh, as its own command did.
                    let status = matches!(cli.command, Some(Command::Submit { status: true, .. }));
                    if !status {
                        bound.pulls.remember(hosting.followed(repository));
                    }
                    // A spent allowance the submit said is said by none of
                    // its wait's steps again.
                    let (made, told) = crate::caller::telling(None, || {
                        crate::submit_run(
                            cli,
                            bound.seams(),
                            &bound,
                            &bound.branch,
                            &*bound.pulls,
                            &clock,
                            &mut out,
                        )
                    });
                    let made = made.map(|m| match m {
                        crate::Submitted::Wait { mut ask, queued } => {
                            if let Some(p) = ask.pull.as_mut() {
                                p.told = told;
                            }
                            if let Some(p) = ask.pulls.as_mut() {
                                p.told = told;
                            }
                            crate::Submitted::Wait { ask, queued }
                        }
                        done => done,
                    });
                    if !status {
                        hosting.keep_followed(repository, bound.pulls.remembered());
                    }
                    Made::Submitted(made?)
                }
                false => Made::Code(crate::run(
                    cli,
                    bound.seams(),
                    &bound,
                    &bound.branch,
                    &*bound.pulls,
                    &clock,
                    &NoPause,
                    &mut out,
                )?),
            };
            Ok((made, out))
        })
    });
    let (made, out) = match ran {
        Ok(ran) => ran,
        Err(e) => {
            let mut output = failed_by(&e, json);
            stderr.append(&mut output.stderr);
            output.stderr = stderr;
            return answered(submit, output);
        }
    };
    let stdout = String::from_utf8_lossy(&out).into_owned();
    match made {
        Made::Code(code) => Answer::Output(Output {
            stdout,
            stderr,
            code,
            pass: None,
        }),
        Made::Submitted(crate::Submitted::Done(code)) => answered(
            true,
            Output {
                stdout,
                stderr,
                code,
                pass: None,
            },
        ),
        Made::Submitted(crate::Submitted::Wait { ask, queued }) => Answer::Submitted(Submitted {
            output: Output {
                stdout,
                stderr,
                code: 0,
                pass: None,
            },
            wait: Some(ask),
            queued,
        }),
    }
}

/// A change takes no pause.
struct NoPause;

impl crate::Pause for NoPause {
    fn pause(&self) -> bool {
        false
    }
}

/// The command a change runs, as `sluice` parses it from its client's
/// arguments.
fn cli_of(request: Request) -> Cli {
    // An amend or a withdrawal of a number more than one branch holds
    // takes the one the folder's worktree submitted it
    // to (`a-number-two-branches-hold-names-neither-alone`).
    let worktree = match &request {
        Request::Amend { folder, .. } | Request::Withdraw { folder, .. } => {
            folder.to_string_lossy().into_owned()
        }
        _ => ".".into(),
    };
    let command = match request {
        Request::Submit { submit, .. } | Request::SubmitCommit { submit, .. } => {
            Some(Command::Submit {
                branch: submit.branch,
                after: submit.after,
                priority: submit.priority,
                no_wait: submit.no_wait,
                subject: submit.subject,
                drive: submit.drive,
                check: false,
                head: submit.head,
                match_head_commit: submit.match_head_commit,
                status: submit.status,
                worktree: submit.worktree,
                json: submit.json,
                confirm: submit.confirm,
                confirm_landing: submit.confirm_landing,
                launch: submit.launch,
            })
        }
        Request::Amend {
            id,
            after,
            priority,
            by,
            json,
            branch,
            ..
        } => Some(Command::Amend {
            id,
            after,
            priority,
            by,
            json,
            branch,
        }),
        Request::Withdraw {
            id,
            by,
            json,
            branch,
            ..
        } => Some(Command::Withdraw {
            id,
            by,
            json,
            branch,
        }),
        Request::Confirm {
            keys,
            who,
            worktree,
            json,
            ..
        } => Some(Command::Confirm {
            keys,
            who,
            worktree: worktree.to_string_lossy().into_owned(),
            json,
        }),
        Request::Release {
            name,
            accept_failure,
            json,
            ..
        } => Some(Command::Release {
            name: Some(name),
            worktree: ".".into(),
            accept_failure,
            json,
        }),
        Request::Branch { branch, .. } => Some(Command::Branch { command: branch }),
        Request::ForgeCheck { branch, json, .. } => Some(Command::Forge {
            command: crate::ForgeCommand::Check { branch, json },
        }),
        Request::Init { init, .. } => Some(Command::Init { command: init }),
        Request::PoolCheck { branch, .. } => Some(Command::Pool {
            command: crate::PoolCommand::Check { branch },
        }),
        Request::Protect { remove, json, .. } => Some(Command::Protect {
            remove,
            json,
            list: false,
        }),
        Request::Previews { json, .. } => Some(Command::Previews { json }),
        Request::MarkEarlier { remotes, .. } => Some(Command::MarkEarlier { remotes }),
        _ => None,
    };
    Cli {
        command,
        json: false,
        worktree,
        otel: None,
        otel_service_name: None,
        otel_logs: None,
        otel_logs_limit: None,
        caller: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncBufReadExt;

    /// The answer a submit's change makes, with the submission's number.
    fn submitted(id: u64) -> Answer {
        answered(
            true,
            Output {
                stdout: format!("{{\"id\":{id},\"branch\":\"main\"}}\n"),
                stderr: Vec::new(),
                code: 0,
                pass: None,
            },
        )
    }

    /// A change that takes 175 seconds is answered to a client that
    /// waits 60 seconds at most for each line, as flume does: it reads a
    /// `stderr` line within each 60 seconds, each saying where the change
    /// stands and since when, and then the answer
    /// (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change`).
    #[tokio::test(flavor = "current_thread", start_paused = true)]
    async fn a_change_slower_than_its_clients_bound_for_a_line_is_answered() {
        let (client, mut host) = tokio::io::duplex(1 << 16);
        let stands = Stands::default();
        let moved = stands.clone();
        let making = async move {
            tokio::time::sleep(Duration::from_secs(65)).await;
            moved.set(Standing::Making);
            tokio::time::sleep(Duration::from_secs(110)).await;
            submitted(4)
        };
        let host = tokio::spawn(async move {
            alive(&mut host, making, STILL_MAKING, |since| {
                still("submit", stands.now(), since)
            })
            .await
        });
        let mut lines = tokio::io::BufReader::new(client).lines();
        let mut said = Vec::new();
        let answer = loop {
            let line = tokio::time::timeout(Duration::from_secs(60), lines.next_line())
                .await
                .expect("a line within 60 seconds")
                .unwrap()
                .expect("a line");
            match serde_json::from_str::<Answer>(&line).unwrap() {
                Answer::Stderr(words) => said.push(words),
                other => break other,
            }
        };
        host.await.unwrap().expect("answered");
        assert_eq!(answer, submitted(4));
        assert_eq!(said.len(), 17, "{said:#?}");
        assert!(said[5].starts_with("waiting: sluice host makes the submit once"));
        assert!(said[6].starts_with("waiting: sluice host is making the submit (70s"));
        assert_eq!(
            said[0],
            "waiting: sluice host makes the submit once the pass in flight and the changes \
             asked before it on this repository end (10s since it was asked)"
        );
        assert_eq!(
            said[16],
            "waiting: sluice host is making the submit (170s since it was asked)"
        );
    }

    /// A change answered within ten seconds, or as its first line is due,
    /// sends its answer alone.
    #[tokio::test(flavor = "current_thread", start_paused = true)]
    async fn a_change_answered_at_once_sends_its_answer_alone() {
        for took in [9, 10] {
            answered_alone(Duration::from_secs(took)).await;
        }
    }

    /// A change that `took` sends its answer alone.
    async fn answered_alone(took: Duration) {
        let (client, mut host) = tokio::io::duplex(1 << 16);
        let making = async move {
            tokio::time::sleep(took).await;
            submitted(4)
        };
        alive(&mut host, making, STILL_MAKING, |_| "still".into())
            .await
            .expect("answered");
        drop(host);
        let mut lines = tokio::io::BufReader::new(client).lines();
        let line = lines.next_line().await.unwrap().expect("the answer");
        assert_eq!(serde_json::from_str::<Answer>(&line).unwrap(), submitted(4));
        assert_eq!(lines.next_line().await.unwrap(), None);
    }

    /// A client that leaves stops no change: the change is made to its
    /// end, nothing more is sent, and the error says the answer did not
    /// reach its client.
    #[tokio::test(flavor = "current_thread", start_paused = true)]
    async fn a_client_that_leaves_stops_no_change() {
        let (client, mut host) = tokio::io::duplex(1 << 16);
        drop(client);
        let made = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let marked = made.clone();
        let making = async move {
            tokio::time::sleep(Duration::from_secs(45)).await;
            marked.store(true, Ordering::SeqCst);
            submitted(4)
        };
        let failed = alive(&mut host, making, STILL_MAKING, |_| "still".into())
            .await
            .unwrap_err();
        assert!(made.load(Ordering::SeqCst), "the change was made");
        assert!(format!("{failed:#}").contains("pipe"), "{failed:#}");
    }

    /// An amend and a withdrawal are run as from the folder their client
    /// ran in, so a number more than one branch holds is taken on the one
    /// that folder's worktree submitted it to; another change is run as
    /// from `.`.
    #[test]
    fn an_amend_and_a_withdrawal_run_as_from_their_clients_folder() {
        let amend = cli_of(Request::Amend {
            folder: "/w/feat".into(),
            caller: Default::default(),
            id: 26,
            after: None,
            priority: Some(5),
            by: "operator".into(),
            json: false,
            branch: None,
        });
        assert_eq!(amend.worktree, "/w/feat");
        let withdraw = cli_of(Request::Withdraw {
            folder: "/w/feat".into(),
            caller: Default::default(),
            id: 26,
            by: "operator".into(),
            json: false,
            branch: None,
        });
        assert_eq!(withdraw.worktree, "/w/feat");
        let previews = cli_of(Request::Previews {
            folder: "/w/feat".into(),
            caller: Default::default(),
            json: false,
        });
        assert_eq!(previews.worktree, ".");
    }
}
