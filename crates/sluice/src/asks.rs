//! What a command asks `sluice host`, as the binary asks it: the request
//! each read, change and session command sends, built from the command
//! line and the folder it runs in, and a read sent and its answer printed.
//! `sluice host` answers each request with the command's own output. The
//! folder, the host's settings and the way to `sluice host` are the
//! caller's: the binary's own, or a test's.

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::host_process::client::{Client, Connection, Unanswered};
use crate::{Cli, Command};

/// How long the Claude Code guard waits for `sluice host`'s judgment of a
/// Bash call. Past it the guard says so and lets the call through, as it
/// does where no host answers, so a slow host never stalls a push.
pub const GUARD_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// How long `sluice protect --list`, the session note's read, waits for
/// `sluice host`'s answer. Past it the command says so and exits 3, as
/// where no host answers, and the note says nothing, so a slow host never
/// stalls a session's start.
pub const PROTECTED_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// `path` from `folder`, with no `.` in it: the path a read sends.
pub fn from_folder(folder: &Path, path: &str) -> PathBuf {
    folder
        .join(path)
        .components()
        .filter(|c| !matches!(c, std::path::Component::CurDir))
        .collect()
}

/// The request a read command sends to sluice's host process; `None` for a
/// command that is no read, or a read that the command refuses as it is.
pub fn read_request(cli: &Cli, folder: &Path) -> Option<crate::host_process::protocol::Request> {
    use crate::host_process::protocol::Request;
    let folder_of = |path: &str| from_folder(folder, path);
    Some(match &cli.command {
        // The patterns the policy at the folder's head protects, which the
        // session start note reads.
        Some(Command::Protect {
            list: true, json, ..
        }) => Request::Protected {
            folder: folder.to_path_buf(),
            json: *json,
        },
        None => Request::Home {
            folder: folder.to_path_buf(),
            caller: crate::caller::here(),
            worktree: folder_of(&cli.worktree),
            json: cli.json,
        },
        Some(Command::Status {
            target,
            all,
            json,
            branch,
        }) => Request::Status {
            folder: folder.to_path_buf(),
            caller: crate::caller::here(),
            target: target.clone(),
            all: *all,
            json: *json,
            branch: branch.clone(),
        },
        Some(Command::Overview {
            json, watch: false, ..
        }) => Request::Overview {
            folder: folder.to_path_buf(),
            caller: crate::caller::here(),
            json: *json,
        },
        Some(Command::Submit {
            branch,
            after,
            check: true,
            head,
            worktree,
            json,
            ..
        }) if worktree.len() <= 1 => Request::Forecast {
            folder: folder.to_path_buf(),
            caller: crate::caller::here(),
            branch: branch.clone(),
            worktree: folder_of(worktree.first().map_or(".", String::as_str)),
            head: head.clone(),
            after: after.clone(),
            json: *json,
        },
        Some(Command::Inbox {
            worktree,
            json,
            confirm,
            new,
        }) => Request::Inbox {
            folder: folder.to_path_buf(),
            caller: crate::caller::here(),
            worktree: folder_of(worktree),
            json: *json,
            confirm: *confirm,
            new: *new,
        },
        Some(Command::Check {
            revision,
            checks,
            branch,
            status: true,
            json,
            ..
        }) => Request::CheckStatus {
            folder: folder.to_path_buf(),
            caller: crate::caller::here(),
            branch: branch.clone(),
            revision: revision.clone(),
            checks: checks.clone(),
            json: *json,
        },
        Some(Command::Outcomes { drive, after, json }) => Request::Outcomes {
            folder: folder.to_path_buf(),
            caller: crate::caller::here(),
            drive: drive.clone(),
            after: after.clone(),
            json: *json,
        },
        _ => return None,
    })
}

/// The request a change command sends to sluice's host process, naming
/// its caller's session and trace context; `None` for a command that is
/// no change.
pub fn change_request(cli: &Cli, folder: &Path) -> Option<crate::host_process::protocol::Request> {
    change_request_from(cli, folder, crate::caller::traced())
}

/// [`change_request`] from a caller whose session and trace context are
/// `caller`.
fn change_request_from(
    cli: &Cli,
    folder: &Path,
    caller: std::collections::BTreeMap<String, String>,
) -> Option<crate::host_process::protocol::Request> {
    use crate::host_process::protocol::{Request, SubmitAsk};
    let folder = folder.to_path_buf();
    Some(match &cli.command {
        Some(Command::Submit {
            branch,
            after,
            priority,
            no_wait,
            subject,
            drive,
            check: false,
            head,
            match_head_commit,
            status,
            worktree,
            json,
            confirm,
            confirm_landing,
            launch,
        }) => Request::submitting(
            folder,
            caller,
            SubmitAsk {
                branch: branch.clone(),
                after: after.clone(),
                priority: *priority,
                no_wait: *no_wait,
                subject: subject.clone(),
                drive: drive.clone(),
                head: head.clone(),
                match_head_commit: match_head_commit.clone(),
                status: *status,
                worktree: worktree.clone(),
                json: *json,
                confirm: *confirm,
                confirm_landing: *confirm_landing,
                launch: launch.clone(),
            },
        ),
        Some(Command::Amend {
            id,
            after,
            priority,
            by,
            json,
            branch,
        }) => Request::Amend {
            folder,
            caller,
            id: *id,
            after: after.clone(),
            priority: *priority,
            by: by.clone(),
            json: *json,
            branch: branch.clone(),
        },
        Some(Command::Withdraw {
            id,
            by,
            json,
            branch,
        }) => Request::Withdraw {
            folder,
            caller,
            id: *id,
            by: by.clone(),
            json: *json,
            branch: branch.clone(),
        },
        Some(Command::Confirm {
            keys,
            who,
            worktree,
            json,
        }) => Request::Confirm {
            worktree: from_folder(&folder, worktree),
            folder,
            caller,
            keys: keys.clone(),
            who: who.clone(),
            json: *json,
        },
        Some(Command::Release {
            name: Some(name),
            accept_failure,
            json,
            ..
        }) => Request::Release {
            folder,
            caller,
            name: name.clone(),
            accept_failure: *accept_failure,
            json: *json,
        },
        Some(Command::Branch { command }) => Request::Branch {
            folder,
            caller,
            branch: command.clone(),
        },
        // Listing the previews frees each one whose checkout is gone, so
        // it is a change (`a-read-of-sluice-changes-nothing`).
        Some(Command::Previews { json }) => Request::Previews {
            folder,
            caller,
            json: *json,
        },
        Some(Command::Forge {
            command: crate::ForgeCommand::Check { branch, json },
        }) => Request::ForgeCheck {
            folder,
            caller: crate::caller::set_up(),
            branch: branch.clone(),
            json: *json,
        },
        Some(Command::Init { command }) => Request::Init {
            folder,
            caller: crate::caller::set_up(),
            init: command.clone(),
        },
        Some(Command::Pool {
            command: crate::PoolCommand::Check { branch },
        }) => Request::PoolCheck {
            folder,
            caller: crate::caller::set_up(),
            branch: branch.clone(),
        },
        Some(Command::MarkEarlier { remotes }) => Request::MarkEarlier {
            folder,
            caller,
            remotes: remotes.clone(),
        },
        Some(Command::Protect {
            remove,
            json,
            list: false,
        }) => Request::Protect {
            folder,
            caller,
            remove: *remove,
            json: *json,
        },
        // A refresh asks a remote, so it is sent as a change is, starting
        // sluice host where none answers.
        Some(Command::Refresh {
            branch,
            remote,
            json,
        }) => Request::Refresh {
            folder,
            caller,
            branch: branch.clone(),
            remote: remote.clone(),
            json: *json,
        },
        _ => return None,
    })
}

/// The request a session's command sends to sluice's host process,
/// the variables its run keeps taken from its caller; `None` for any
/// other command.
pub fn session_request(cli: &Cli, folder: &Path) -> Option<crate::host_process::protocol::Request> {
    use crate::host_process::protocol::Request;
    let caller = crate::caller::traced();
    let run_env = crate::profiles::checks::run_env_here();
    let otel = cli.choices();
    let folder_of = |path: &str| from_folder(folder, path);
    Some(match &cli.command {
        Some(Command::Exec {
            branch,
            command,
            worktree,
            json,
            release,
            ..
        }) => Request::Exec {
            folder: folder.to_path_buf(),
            caller,
            run_env,
            otel: otel.clone(),
            branch: branch.clone(),
            command: command.clone(),
            worktree: folder_of(worktree),
            json: *json,
            release: *release,
        },
        Some(Command::Preview {
            branch,
            revision,
            drive,
            wait,
            json,
        }) => Request::Preview {
            folder: folder.to_path_buf(),
            caller,
            run_env,
            otel: otel.clone(),
            branch: branch.clone(),
            revision: revision.clone(),
            drive: drive.clone(),
            wait: *wait,
            json: *json,
        },
        Some(Command::Equip { branch, at, json }) => Request::Equip {
            folder: folder.to_path_buf(),
            caller,
            run_env,
            otel: otel.clone(),
            branch: branch.clone(),
            at: at.clone(),
            json: *json,
        },
        Some(Command::Release {
            name: None,
            worktree,
            accept_failure,
            json,
        }) => Request::ReleaseWorktree {
            folder: folder.to_path_buf(),
            caller,
            run_env,
            otel: otel.clone(),
            worktree: folder_of(worktree),
            accept_failure: *accept_failure,
            json: *json,
        },
        _ => return None,
    })
}

/// The exit of a command that sluice's host process ran, or that its
/// client ran against it: the command's own where it ran; where it did
/// not, sluice failing itself, exit 3, with why given to `say` as
/// `sluice: <why>` and, where the reader asked for JSON, told on `out` as
/// the one document there.
pub fn exit_of(ran: Result<i32>, json: bool, out: &mut dyn Write, say: impl FnOnce(&str)) -> i32 {
    match ran {
        Ok(code) => code,
        Err(e) => {
            say(&format!("sluice: {e:#}"));
            tell_json_on(json, &e, out);
            3
        }
    }
}

/// sluice failing itself (exit 3), told on stdout as well when the reader
/// asked for JSON and waits for it there.
pub fn tell_json(json: bool, e: &anyhow::Error) {
    tell_json_on(json, e, &mut std::io::stdout());
}

/// sluice failing itself, told on `out` as a JSON document where the
/// reader asked for JSON.
fn tell_json_on(json: bool, e: &anyhow::Error, out: &mut dyn Write) {
    if json {
        let d = crate::told::failure(e);
        let _ = writeln!(out, "{d}");
        let _ = out.flush();
    }
}

/// Set to `record` in tests, the pauses between a run's or a wait's rounds
/// are skipped, and the clock the command reads moved on by each.
pub const ROUND_SLEEP_VAR: &str = "SLUICE_ROUND_SLEEP";

/// The clock a command reads and the pause it takes between rounds of
/// `cli`'s command: its tick, skipped where [`ROUND_SLEEP_VAR`] says so.
fn paced(cli: &Cli) -> (crate::Skipped, crate::Sleep, bool) {
    let every = crate::tick(cli.command.as_ref());
    let skipped = std::env::var(ROUND_SLEEP_VAR).as_deref() == Ok("record");
    (crate::Skipped::new(every), crate::Sleep(every), skipped)
}

/// The client half of `sluice`, as the binary runs it and as `wt-submit`
/// runs it in its own process: a read, a change, a watch, a wait or a
/// session's command asked of `sluice host`, what it prints on `out` and
/// what it says on `err`, and its exit. `None` for any other command,
/// which the binary runs itself, and for a worktree's release that no
/// host process answers.
pub fn run(cli: &Cli, out: &mut dyn Write, err: &mut dyn Write) -> Option<i32> {
    // Several worktrees are one act, which neither forecasts nor reports
    // one worktree's last submission: refused before anything is asked or
    // opened.
    if let Some(Command::Submit {
        check,
        status,
        worktree,
        ..
    }) = &cli.command
    {
        if worktree.len() > 1 && (*check || *status) {
            let flag = if *check { "--check" } else { "--status" };
            let _ = writeln!(
                out,
                "sluice submit: {flag} takes one worktree; give --worktree once with it"
            );
            return Some(crate::USAGE);
        }
    }
    // A read is answered by sluice's host process: the command sends its
    // folder and prints the answer, and binds no repository
    // (`reads-go-through-the-resident`).
    if let Some(code) = asked_read(cli, out, err) {
        return Some(code);
    }
    // A change is made by sluice's host process: the command sends its
    // folder, its arguments and its caller's session, and prints the
    // answer, and binds no repository.
    if let Some(code) = asked_change(cli, out, err) {
        return Some(code);
    }
    if let Some(code) = asked_check(cli, out, err) {
        return Some(code);
    }
    // A watch follows sluice's host process on a subscription, and binds
    // no repository either.
    if let Some(code) = asked_watch(cli, out) {
        return Some(code);
    }
    // A wait follows sluice's host process, which takes each of its steps,
    // a pull request's among them, and binds no repository.
    if let Some(code) = asked_wait(cli, out, err) {
        return Some(code);
    }
    // The Claude Code guard's judgment is `sluice host`'s
    // (`the-guards-judgment-runs-in-sluice-host`).
    if let Some(Command::Guard) = &cli.command {
        return Some(guard(&mut std::io::stdin().lock(), out, err));
    }
    // A session's command runs in sluice's host process: the command sends
    // its folder and prints what the host process sends as it comes, and
    // binds no repository.
    asked_session(cli, out, err)
}

/// `sluice guard`: the Claude Code `PreToolUse` input on `input`, its
/// Bash command and the folder it runs in, judged by `sluice host`, which
/// is started where none answers; the deny document printed on `out`
/// where it refuses the call, and nothing where it lets it through or
/// cannot be asked, which lets the call through. A host that does not
/// answer within [`GUARD_WAIT`] is said on `err`, and the call goes
/// through. Its exit, 0.
pub fn guard(input: &mut dyn std::io::Read, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut text = String::new();
    if input.read_to_string(&mut text).is_err() {
        return 0;
    }
    let Ok(given) = serde_json::from_str::<serde_json::Value>(&text) else {
        return 0;
    };
    let Some(command) = given["tool_input"]["command"]
        .as_str()
        .filter(|c| !c.is_empty())
    else {
        return 0;
    };
    let folder = match given["cwd"].as_str().filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => match std::env::current_dir() {
            Ok(d) => d,
            Err(_) => return 0,
        },
    };
    let request = crate::host_process::protocol::Request::Guard {
        folder,
        command: command.to_string(),
    };
    let answered = match Client::host().and_then(|c| c.output_within(&request, GUARD_WAIT)) {
        Ok(answered) => answered,
        Err(e) => {
            if let Some(late) = e.downcast_ref::<Unanswered>() {
                let _ = writeln!(err, "sluice guard: {late}; the call goes through");
            }
            return 0;
        }
    };
    let reason = answered.stdout.trim();
    if answered.code != 0 || reason.is_empty() {
        return 0;
    }
    let doc = serde_json::json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason,
        }
    });
    let _ = writeln!(out, "{doc}");
    let _ = out.flush();
    0
}

/// `sluice drain` and `sluice undrain`, asked of sluice's host process,
/// started where none answers: the exit code; `None` for any other command.
/// Each is the host's own act, and reads no repository.
pub fn host(cli: &Cli, out: &mut dyn Write, err: &mut dyn Write) -> Option<i32> {
    use crate::host_process::protocol::Request;
    let json = cli.json();
    let wait = match &cli.command {
        Some(Command::Drain { no_wait, .. }) => Some(!no_wait),
        Some(Command::Undrain { .. }) => None,
        _ => return None,
    };
    if let Some(code) = settings_read(json, out, err) {
        return Some(code);
    }
    let ran = crate::stop_on_interrupt()
        .and_then(|()| Client::host())
        .and_then(|c| match wait {
            Some(wait) => c.drain(wait, json, out, err),
            None => c.command_to(&Request::Undrain { json }, out, err),
        });
    Some(match ran {
        Ok(code) => code,
        Err(e) => failed(&e, json, out, err),
    })
}

/// `e`, sluice failing itself: said on `err`, and told on `out` where the
/// reader asked for JSON.
fn failed(e: &anyhow::Error, json: bool, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let _ = writeln!(err, "sluice: {e:#}");
    tracing::error!("sluice: {e:#}");
    tell_json_on(json, e, out);
    3
}

/// A read's connection to `sluice host`: the host process that answers,
/// an older one handed over once; or, where none answers, the words that
/// say so. It starts no host process and makes no folder of the host's
/// state (`a-read-of-sluice-changes-nothing`).
fn running() -> Result<std::result::Result<Connection, String>> {
    let Some(client) = Client::found()? else {
        return Ok(Err(crate::host_process::client::none_runs_here()));
    };
    Ok(client.reach_running()?.ok_or_else(|| client.none_runs()))
}

/// What a submit whose answer could not be read says: on `err` as
/// sluice's, and on `out` as the error document, naming the status that
/// says whether the submission was made, where the reader asked for JSON.
/// Its exit, 3, never a refusal's.
fn unknown(
    unsettled: &crate::host_process::client::Unsettled,
    json: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let _ = writeln!(err, "sluice: {unsettled}");
    tracing::error!("sluice: {unsettled}");
    if json {
        let d = crate::told::document(
            crate::told::Kind::Internal,
            &unsettled.to_string(),
            &[unsettled.settles()],
        );
        let _ = writeln!(out, "{d}");
        let _ = out.flush();
    }
    crate::INTERNAL
}

/// What a read that no host process answered says, in `words`: on `err`
/// as sluice's, and on `out` as the error document, naming `sluice
/// daemon`, where the reader asked for JSON. Its exit, 3.
fn none_runs(words: &str, json: bool, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let _ = writeln!(err, "sluice: {words}");
    if json {
        let d = crate::told::document(
            crate::told::Kind::Internal,
            words,
            &["sluice daemon".to_string()],
        );
        let _ = writeln!(out, "{d}");
        let _ = out.flush();
    }
    crate::INTERNAL
}

/// `output`, a read's answer, printed: its standard output on `out`, its
/// lines of standard error on `err`; its exit code.
fn printed(
    output: &crate::host_process::protocol::Output,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let _ = out.write_all(output.stdout.as_bytes());
    let _ = out.flush();
    for line in &output.stderr {
        let _ = writeln!(err, "{line}");
    }
    output.code
}

/// The folder the command runs in, or why it cannot be read.
fn here(cli: &Cli, out: &mut dyn Write, err: &mut dyn Write) -> std::result::Result<PathBuf, i32> {
    std::env::current_dir().map_err(|e| failed(&anyhow::Error::from(e), cli.json(), out, err))
}

/// A command still reads the host's settings in full, and refuses a field
/// it does not know, naming the file and the field.
fn settings_read(json: bool, out: &mut dyn Write, err: &mut dyn Write) -> Option<i32> {
    crate::instance::Instance::read()
        .err()
        .map(|e| failed(&e, json, out, err))
}

/// A change, made by sluice's host process, started where none answers:
/// its output printed, and its exit code; `None` for a command that is no
/// change. A waiting submit then follows the wait `sluice host` names, and
/// `sluice step` prints the round `sluice host` took. Where no host process
/// answers, the command says so and exits 3, and changes nothing itself.
fn asked_change(cli: &Cli, out: &mut dyn Write, err: &mut dyn Write) -> Option<i32> {
    use crate::host_process::protocol::Request;
    let step = match &cli.command {
        Some(Command::Step { branch, json }) => Some((branch.clone(), *json)),
        _ => None,
    };
    let folder = std::env::current_dir().ok();
    let request = match step {
        Some(_) => None,
        None => Some(change_request(
            cli,
            folder.as_deref().unwrap_or(Path::new(".")),
        )?),
    };
    let Some(folder) = folder else {
        return Some(here(cli, out, err).err().unwrap_or(3));
    };
    if let Some(code) = settings_read(cli.json(), out, err) {
        return Some(code);
    }
    let did_not = |e: anyhow::Error, out: &mut dyn Write, err: &mut dyn Write| {
        let e = e.context("sluice's host process did not answer");
        Some(failed(&e, cli.json(), out, err))
    };
    // `sluice submit --status`, `sluice forge check` and `sluice pool
    // check` are reads: each asks only a `sluice host` that answers, and
    // starts none (`a-read-of-sluice-changes-nothing`).
    let reads = matches!(
        &request,
        Some(Request::ForgeCheck { .. } | Request::PoolCheck { .. })
    ) || (request.as_ref())
        .and_then(Request::submit)
        .is_some_and(|submit| submit.status);
    if let (true, Some(request)) = (reads, &request) {
        let answered = running().and_then(|r| match r {
            Err(words) => Ok(Err(words)),
            Ok(mut c) => match request.submit() {
                Some(_) => c.submitted(request, &mut *err).map(|s| Ok(s.output)),
                None => c.read_output(request, None).map(Ok),
            },
        });
        return Some(match answered {
            Ok(Ok(output)) => printed(&output, out, err),
            Ok(Err(words)) => none_runs(&words, cli.json(), out, err),
            Err(e) => return did_not(e, out, err),
        });
    }
    let client = match Client::host() {
        Ok(c) => c,
        Err(e) => return did_not(e, out, err),
    };
    if let Some((branch, json)) = step {
        return match client.step(&folder, &branch) {
            Ok(stepped) => match crate::say_step(&stepped, json, out) {
                Ok(code) => Some(code),
                Err(e) => did_not(e, out, err),
            },
            Err(e) => did_not(e, out, err),
        };
    }
    let request = request?;
    let Some(submit) = request.submit() else {
        return match client.output(&request) {
            Ok(output) => Some(printed(&output, out, err)),
            Err(e) => did_not(e, out, err),
        };
    };
    // A submit that waits follows `sluice host` before it submits, so
    // each pass that its submission starts reports to it, what the pass
    // released among it, however soon the pass ends.
    let waits = !submit.no_wait && !submit.status;
    let process = crate::host_process::Socketed::over(client.clone());
    let mut waiter = crate::subscriber::Waiter::new(&process, None, folder.clone());
    if waits {
        waiter.served(crate::host_process::read_for());
    }
    let submitted = match client.submitted(&request, &mut *err) {
        Ok(s) => s,
        // Asked and not answered: the submission may have been made, and
        // its branch's status says whether
        // (`a-submit-whose-answer-is-not-read-says-its-submission-is-unknown`).
        Err(e) => match e.downcast_ref::<crate::host_process::client::Unsettled>() {
            Some(unsettled) => return Some(unknown(unsettled, cli.json(), out, err)),
            None => return did_not(e, out, err),
        },
    };
    printed(&submitted.output, out, err);
    let Some(ask) = submitted.wait else {
        return Some(submitted.output.code);
    };
    // The waiting submit follows `sluice host`, which takes each step of
    // its wait.
    let (skipped, sleep, skip) = paced(cli);
    let (clock, pause): (&dyn sluice_core::Clock, &dyn crate::Pause) = match skip {
        true => (&skipped, &skipped),
        false => (&sluice_core::SystemClock, &sleep),
    };
    let followed = crate::stop_on_interrupt().and_then(|()| {
        crate::follow_waiting(
            waiter,
            &process,
            None,
            folder,
            ask,
            submitted
                .queued
                .then_some(sluice_core::records::State::Queued),
            None,
            clock,
            pause,
            out,
        )
    });
    Some(followed.unwrap_or_else(|e| failed(&e, cli.json(), out, err)))
}

/// `sluice check`, asked of sluice's host process, started where none
/// answers: its answer printed, and its exit; `None` for any other
/// command, and for `--status`, a read ([`asked_read`]). With `--wait`,
/// each step then asks where the checks stand, which asks for none of them
/// again.
fn asked_check(cli: &Cli, out: &mut dyn Write, err: &mut dyn Write) -> Option<i32> {
    use crate::host_process::protocol::{CheckAsk, Request};
    let Some(Command::Check {
        revision,
        checks,
        branch,
        wait,
        timeout,
        status: false,
        again,
        json,
    }) = &cli.command
    else {
        return None;
    };
    if checks.is_empty() {
        return Some(crate::check::unnamed(out).unwrap_or(crate::USAGE));
    }
    if let Some(code) = settings_read(*json, out, err) {
        return Some(code);
    }
    let ask = CheckAsk {
        revision: revision.clone(),
        checks: checks.clone(),
        branch: branch.clone(),
        wait: *wait,
        json: *json,
        again: *again,
    };
    let (skipped, sleep, skip) = paced(cli);
    let (clock, pause): (&dyn sluice_core::Clock, &dyn crate::Pause) = match skip {
        true => (&skipped, &skipped),
        false => (&sluice_core::SystemClock, &sleep),
    };
    let deadline = crate::deadline(clock, *timeout);
    let folder = match here(cli, out, err) {
        Ok(folder) => folder,
        Err(code) => return Some(code),
    };
    let caller = crate::caller::traced();
    let said = Client::host().and_then(|client| {
        let asked = client.output(&Request::Check {
            folder: folder.clone(),
            caller: caller.clone(),
            check: ask.clone(),
        })?;
        Ok((client, asked))
    });
    let (client, output) = match said {
        Ok(said) => said,
        Err(e) => {
            let e = e.context("sluice's host process did not answer");
            return Some(failed(&e, *json, out, err));
        }
    };
    if !*wait || output.code != 0 {
        return Some(printed(&output, out, err));
    }
    for line in &output.stderr {
        let _ = writeln!(err, "{line}");
    }
    let followed = crate::stop_on_interrupt().and_then(|()| {
        let answer: sluice_core::Answer = serde_json::from_str(output.stdout.trim())?;
        let step = Request::Checks {
            folder,
            caller,
            asked: answer.asked(),
        };
        let mut step = || {
            let output = client.output(&step)?;
            anyhow::ensure!(output.code == 0, "{}", output.stderr.join("; "));
            Ok(serde_json::from_str(output.stdout.trim())?)
        };
        let waits = crate::check::Waits {
            deadline,
            clock,
            pause,
        };
        let mut say = |line: &str| {
            let _ = writeln!(err, "{line}");
        };
        crate::check::follow(&ask, answer, &waits, &mut step, &mut say, out)
    });
    Some(followed.unwrap_or_else(|e| failed(&e, *json, out, err)))
}

/// A read, asked of sluice's host process where one answers: its output
/// printed, and its exit code; `None` for a command that is no read. Where
/// no host process answers, the command starts none, says so and exits 3,
/// and reads nothing itself (`a-read-of-sluice-changes-nothing`).
fn asked_read(cli: &Cli, out: &mut dyn Write, err: &mut dyn Write) -> Option<i32> {
    let folder = std::env::current_dir().ok();
    let request = read_request(cli, folder.as_deref().unwrap_or(Path::new(".")))?;
    if folder.is_none() {
        return Some(here(cli, out, err).err().unwrap_or(3));
    }
    if let Some(code) = settings_read(cli.json(), out, err) {
        return Some(code);
    }
    // The session note's read has a deadline of its own.
    let within = matches!(
        request,
        crate::host_process::protocol::Request::Protected { .. }
    )
    .then_some(PROTECTED_WAIT);
    // A read asks only a `sluice host` that answers, and starts none
    // (`a-read-of-sluice-changes-nothing`).
    let answered = running().and_then(|r| match r {
        Err(words) => Ok(Err(words)),
        Ok(mut c) => c.read_output(&request, within).map(Ok),
    });
    Some(match answered {
        Ok(Ok(output)) => printed(&output, out, err),
        Ok(Err(words)) => none_runs(&words, cli.json(), out, err),
        Err(e) => failed(
            &e.context("sluice's host process did not answer"),
            cli.json(),
            out,
            err,
        ),
    })
}

/// A session's command, run by sluice's host process, started where none
/// answers: what it writes printed as it comes, and its exit code; `None`
/// for any other command. A host process that ends before the command
/// does is said, and the command exits 3.
fn asked_session(cli: &Cli, out: &mut dyn Write, err: &mut dyn Write) -> Option<i32> {
    use crate::host_process::protocol::Request;
    let folder = std::env::current_dir().ok();
    let request = session_request(cli, folder.as_deref().unwrap_or(Path::new(".")))?;
    if folder.is_none() {
        return Some(here(cli, out, err).err().unwrap_or(3));
    }
    if let Some(code) = settings_read(cli.json(), out, err) {
        return Some(code);
    }
    // A worktree's release asks sluice's host process only where one
    // answers, and starts none; where none answers, it frees nothing, says
    // so, and exits 0
    // (`a-worktrees-release-with-no-sluice-host-answering-frees-nothing-and-succeeds`).
    let released = match &request {
        Request::ReleaseWorktree { worktree, .. } => Some(worktree.clone()),
        _ => None,
    };
    if let Err(e) = crate::stop_on_interrupt() {
        return Some(failed(&e, cli.json(), out, err));
    }
    let ran = match released {
        Some(worktree) => {
            let answered = match Client::found() {
                Ok(Some(c)) => c.command_if_answering(&request, out, err),
                Ok(None) | Err(_) => Ok(None),
            };
            match answered {
                Ok(None) => return Some(no_host_released(&worktree, cli.json(), out)),
                ran => ran.map(|code| code.unwrap_or(0)),
            }
        }
        None => Client::host().and_then(|c| c.command_to(&request, out, err)),
    };
    Some(match ran {
        Ok(code) => code,
        Err(e) => failed(&e, cli.json(), out, err),
    })
}

/// What a worktree's release that no `sluice host` answered says: that it
/// released nothing, as words or, for a reader of JSON, as the release's
/// document with `released` false and why; its exit, 0.
fn no_host_released(worktree: &Path, json: bool, out: &mut dyn Write) -> i32 {
    const WHY: &str = "no sluice host answers: nothing was released";
    let said = match json {
        true => writeln!(
            out,
            "{}",
            crate::json::line(&serde_json::json!({
                "worktree": worktree,
                "released": false,
                "reason": WHY,
            }))
        ),
        false => writeln!(out, "{WHY}"),
    };
    let _ = said.and_then(|()| out.flush());
    0
}

/// `sluice overview --json --watch`, with `--stdin` or without, as a
/// client of a subscription to sluice's host process: its exit; `None` for
/// any other command.
fn asked_watch(cli: &Cli, out: &mut dyn Write) -> Option<i32> {
    let Some(Command::Overview {
        watch: true, stdin, ..
    }) = &cli.command
    else {
        return None;
    };
    let (skipped, sleep, skip) = paced(cli);
    let (clock, pause): (&dyn sluice_core::Clock, &dyn crate::Pause) = match skip {
        true => (&skipped, &skipped),
        false => (&sluice_core::SystemClock, &sleep),
    };
    let watched = crate::stop_on_interrupt()
        .and_then(|()| Ok(std::env::current_dir()?))
        .and_then(|folder| match stdin {
            true => crate::subscriber::watch_input(&folder, out),
            // A watch is a read: it reaches only a `sluice host` that
            // answers, through a way that makes no folder
            // (`a-read-of-sluice-changes-nothing`).
            false => match Client::found()? {
                Some(client) => crate::subscriber::watch(
                    &crate::host_process::Socketed::over(client),
                    None,
                    folder,
                    clock,
                    pause,
                    out,
                ),
                None => Err(crate::host_process::client::NoneRuns(
                    crate::host_process::client::none_runs_here(),
                )
                .into()),
            },
        });
    Some(exit_of(watched, true, out, crate::telemetry::error))
}

/// `sluice wait` as a client of sluice's host process: its exit; `None` for
/// any other command.
fn asked_wait(cli: &Cli, out: &mut dyn Write, err: &mut dyn Write) -> Option<i32> {
    let Some(Command::Wait {
        target,
        timeout,
        worktree,
        json,
        confirm,
        confirm_landing,
        branch,
        pull_request,
    }) = &cli.command
    else {
        return None;
    };
    if let Some(code) = settings_read(*json, out, err) {
        return Some(code);
    }
    let (skipped, sleep, skip) = paced(cli);
    let (clock, pause): (&dyn sluice_core::Clock, &dyn crate::Pause) = match skip {
        true => (&skipped, &skipped),
        false => (&sluice_core::SystemClock, &sleep),
    };
    let deadline = timeout
        .map(|t| clock.now() + chrono::Duration::from_std(t).unwrap_or(chrono::Duration::MAX));
    let process = crate::host_process::Socketed::default();
    let followed = crate::stop_on_interrupt()
        .and_then(|()| Ok(std::env::current_dir()?))
        .and_then(|folder| {
            let ask = crate::host_process::protocol::WaitAsk {
                target: target.clone(),
                branch: branch.clone(),
                pull_request: *pull_request,
                worktree: Some(from_folder(&folder, worktree).display().to_string()),
                json: *json,
                confirm: *confirm,
                confirm_landing: *confirm_landing,
                ..Default::default()
            };
            crate::follow_wait(
                &process, None, folder, ask, None, deadline, clock, pause, out,
            )
        });
    Some(followed.unwrap_or_else(|e| failed(&e, *json, out, err)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_process::protocol::Request;
    use clap::Parser as _;

    /// A read whose host process ended before it answered, or that none
    /// answered, exits 3 saying that sluice's host process did not answer,
    /// with what the client found. Where the reader asked for JSON, that is
    /// the one document on its output; else its output holds nothing.
    #[test]
    fn a_read_no_host_process_answers_exits_3_saying_so() {
        let ended = || {
            anyhow::anyhow!(
                "sluice's host process, sluice 0.72.0 (pid 7), ended before it answered: early eof"
            )
            .context("sluice's host process did not answer")
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(failed(&ended(), true, &mut out, &mut err), 3);
        let told: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(told["error"]["kind"], "internal", "{told}");
        let words = "sluice's host process did not answer: sluice's host process, sluice 0.72.0 \
                     (pid 7), ended before it answered: early eof";
        assert_eq!(told["error"]["message"], words, "{told}");
        assert_eq!(
            String::from_utf8(err).unwrap(),
            format!("sluice: {words}\n")
        );
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(failed(&ended(), false, &mut out, &mut err), 3);
        assert!(out.is_empty(), "{}", String::from_utf8_lossy(&out));
    }

    /// A session's command, or a watch, whose host process ended before it
    /// did exits 3, saying why once and, for a reader of JSON, in one
    /// document on its output; one that ran exits as it did, and nothing
    /// more is said.
    #[test]
    fn a_command_its_host_process_left_exits_3_saying_why() {
        let said = std::cell::RefCell::new(Vec::new());
        let say = |line: &str| said.borrow_mut().push(line.to_string());
        let mut out = Vec::new();
        let ended = anyhow::anyhow!("sluice's host process ended before the command did");
        assert_eq!(exit_of(Err(ended), true, &mut out, say), 3);
        assert_eq!(
            said.borrow().as_slice(),
            ["sluice: sluice's host process ended before the command did"]
        );
        let told: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(told["error"]["kind"], "internal", "{told}");

        let mut out = Vec::new();
        let said = std::cell::RefCell::new(Vec::new());
        let say = |line: &str| said.borrow_mut().push(line.to_string());
        assert_eq!(exit_of(Ok(1), true, &mut out, say), 1);
        assert!(out.is_empty() && said.borrow().is_empty());
    }

    fn cli(args: &[&str]) -> Cli {
        Cli::try_parse_from(std::iter::once("sluice").chain(args.iter().copied())).unwrap()
    }

    /// A path a read sends is its folder's, with no `.` in it.
    #[test]
    fn a_path_from_the_folder_holds_no_dot() {
        let folder = Path::new("/work/repo");
        assert_eq!(from_folder(folder, "."), PathBuf::from("/work/repo"));
        assert_eq!(
            from_folder(folder, "./a/./b"),
            PathBuf::from("/work/repo/a/b")
        );
    }

    /// A status asks `sluice host` for the folder it runs in, as its
    /// command line gives it; a command that is no read asks no read, and
    /// a forecast of several worktrees is no read either.
    #[test]
    fn a_read_asks_for_its_folder_and_a_change_asks_no_read() {
        let folder = Path::new("/work/repo");
        match read_request(&cli(&["status", "main", "--all", "--json"]), folder) {
            Some(Request::Status {
                folder: f,
                target,
                all,
                json,
                ..
            }) => {
                assert_eq!(f, folder);
                assert_eq!(target.as_deref(), Some("main"));
                assert!(all && json);
            }
            other => panic!("{other:?}"),
        }
        assert!(read_request(&cli(&["withdraw", "3"]), folder).is_none());
        let several = cli(&[
            "submit",
            "main",
            "--check",
            "--worktree",
            "a",
            "--worktree",
            "b",
        ]);
        assert!(read_request(&several, folder).is_none());
        assert!(change_request(&cli(&["withdraw", "3"]), folder).is_some());
        assert!(session_request(&cli(&["status"]), folder).is_none());
    }

    /// Each command that a person or a session runs in a repository is a
    /// request to `sluice host`, a read, a change or a session's command,
    /// so the command binds no repository and runs no git of its own:
    /// `main` sends each request it is given and binds nothing
    /// (`clients-never-fetch-or-start-a-tool`).
    #[test]
    fn each_command_of_a_repository_is_a_request_to_sluice_host() {
        let folder = Path::new("/work/repo");
        let lines: [&[&str]; 21] = [
            &[],
            &["submit", "main", "--no-wait"],
            &["submit", "main", "--status"],
            &["submit", "main", "--check"],
            &["amend", "2", "--priority", "3"],
            &["withdraw", "2"],
            &["confirm", "1:landed"],
            &["release", "sluice/try/main/99"],
            &["release", "0000000"],
            &["branch", "create", "bolt/x", "--from", "main"],
            &["branch", "delete", "bolt/x", "--into", "main"],
            &["protect", "--json"],
            &["previews", "--json"],
            &["status", "main"],
            &["overview", "--json"],
            &["refresh", "main", "--json"],
            &["inbox"],
            &["exec", "main", "--", "true"],
            &["equip", "main"],
            &["preview", "main", "0000000", "--json"],
            &["release"],
        ];
        for line in lines {
            let c = cli(line);
            let asked = read_request(&c, folder)
                .or_else(|| change_request(&c, folder))
                .or_else(|| session_request(&c, folder));
            assert!(asked.is_some(), "{line:?} asks sluice host nothing");
        }
    }

    /// `sluice refresh` asks `sluice host` with its folder, its caller and
    /// its arguments, as a change is sent, so it starts sluice host where
    /// none answers; it is no read and no session's command, its request
    /// reads back as it was sent, and its telemetry names it `sluice
    /// refresh` (spec remote-refresh, "A refresh fetches each remote of the
    /// repository").
    #[test]
    fn refresh_asks_sluice_host_with_its_folder_and_arguments() {
        let folder = Path::new("/work/repo");
        let caller =
            std::collections::BTreeMap::from([("SLUICE_AGENT".to_string(), "a".to_string())]);
        let line = cli(&["refresh", "main", "--remote", "origin", "--json"]);
        assert_eq!(line.words(), "sluice refresh");
        assert!(line.json());
        assert!(read_request(&line, folder).is_none(), "no read");
        assert!(session_request(&line, folder).is_none());
        let asked = change_request_from(&line, folder, caller.clone()).unwrap();
        assert_eq!(
            asked,
            Request::Refresh {
                folder: folder.into(),
                caller,
                branch: Some("main".into()),
                remote: Some("origin".into()),
                json: true,
            }
        );
        let sent = serde_json::to_string(&asked).unwrap();
        assert_eq!(serde_json::from_str::<Request>(&sent).unwrap(), asked);
        let bare = change_request_from(&cli(&["refresh"]), folder, Default::default());
        assert_eq!(
            bare,
            Some(Request::Refresh {
                folder: folder.into(),
                caller: Default::default(),
                branch: None,
                remote: None,
                json: false,
            })
        );
        assert_eq!(
            serde_json::from_str::<Request>(
                r#"{"ask":"refresh","folder":"/work/repo","branch":"main","json":true}"#
            )
            .unwrap(),
            Request::Refresh {
                folder: folder.into(),
                caller: Default::default(),
                branch: Some("main".into()),
                remote: None,
                json: true,
            }
        );
    }

    /// satisfies: `a-read-of-sluice-changes-nothing`: `sluice check
    /// --status` is sent as a read of its own, which starts no `sluice host`
    /// and which one that does not know it refuses, asking for no check; it
    /// reads back as it was sent. `sluice check` without it is no read, and
    /// its ask is written as it was.
    #[test]
    fn a_status_of_checks_is_sent_as_a_read() {
        let folder = Path::new("/work/repo");
        let line = cli(&[
            "check",
            "v0.42.0",
            "--check",
            "cli:e2e",
            "--check",
            "#check-e2e",
            "--branch",
            "main",
            "--status",
            "--json",
        ]);
        let asked = read_request(&line, folder).expect("a read");
        assert_eq!(
            asked,
            Request::CheckStatus {
                folder: folder.into(),
                caller: crate::caller::here(),
                branch: Some("main".into()),
                revision: "v0.42.0".into(),
                checks: vec!["cli:e2e".into(), "#check-e2e".into()],
                json: true,
            }
        );
        assert!(crate::host_process::reads::is_read(&asked));
        assert!(!crate::host_process::changes::is_change(&asked));
        assert!(change_request(&line, folder).is_none(), "no change");
        assert!(session_request(&line, folder).is_none());
        let sent = serde_json::to_value(&asked).unwrap();
        assert_eq!(sent["ask"], "check-status");
        assert_eq!(serde_json::from_value::<Request>(sent).unwrap(), asked);
        // The command that `sluice host` runs for it is the one given.
        let run = crate::host_process::reads::cli_of(asked).expect("a command");
        assert_eq!(format!("{:?}", run.command), format!("{:?}", line.command),);

        let ask = cli(&["check", "v0.42.0", "--check", "cli:e2e"]);
        assert!(read_request(&ask, folder).is_none(), "an ask is no read");
        let sent = Request::Check {
            folder: folder.into(),
            caller: Default::default(),
            check: crate::host_process::protocol::CheckAsk {
                revision: "v0.42.0".into(),
                checks: vec!["cli:e2e".into()],
                ..Default::default()
            },
        };
        assert_eq!(
            serde_json::to_value(sent).unwrap(),
            serde_json::json!({
                "ask": "check",
                "folder": "/work/repo",
                "check": { "revision": "v0.42.0", "checks": ["cli:e2e"] },
            })
        );
    }

    /// A submit that names a commit is a request of its own. So a `sluice
    /// host` of before it, which reads a submit and passes over each field
    /// that it does not know, reads none, and answers with an error in place
    /// of a submission of another commit. A submit that names none is asked
    /// as it was.
    #[test]
    fn an_older_host_process_refuses_a_submit_that_names_a_commit() {
        /// The submit as a host process of before the option reads it.
        #[derive(serde::Deserialize)]
        #[serde(tag = "ask", rename_all = "kebab-case")]
        enum Older {
            Submit { branch: String },
        }
        let folder = Path::new("/work/repo");
        for status in [&[][..], &["--status"]] {
            let sent = |more: &[&str]| {
                let line = [&["submit", "main"], status, more].concat();
                let asked = change_request_from(&cli(&line), folder, Default::default()).unwrap();
                assert!(crate::host_process::changes::is_change(&asked));
                assert_eq!(
                    crate::host_process::changes::is_read(&asked),
                    !status.is_empty()
                );
                let sent = serde_json::to_value(&asked).unwrap();
                let read = serde_json::from_value::<crate::host_process::protocol::Request>;
                assert_eq!(read(sent.clone()).unwrap(), asked);
                sent
            };
            let named = sent(&["--match-head-commit", "4f1c9ae"]);
            assert_eq!(named["ask"], "submit-commit");
            assert_eq!(
                named["match_head_commit"],
                serde_json::json!(["4f1c9ae"]),
                "{named}"
            );
            let refused = serde_json::from_value::<Older>(named).map(|_| ());
            let why = refused.unwrap_err().to_string();
            assert!(why.contains("unknown variant `submit-commit`"), "{why}");
            let Older::Submit { branch } = serde_json::from_value(sent(&[])).unwrap();
            assert_eq!(branch, "main");
        }
    }

    /// A submit sends `sluice host` its caller's session and trace context,
    /// `TRACEPARENT` among them, with the folder it runs in
    /// (`a-round-links-to-each-submissions-trace-context`).
    #[test]
    fn a_submit_sends_its_callers_trace() {
        use crate::host_process::protocol::Request;
        let traceparent = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
        let caller = std::collections::BTreeMap::from([
            ("TRACEPARENT".to_string(), traceparent.to_string()),
            ("SLUICE_AGENT".to_string(), "agent-a".to_string()),
        ]);
        let folder = Path::new("/work/repo");
        let asked = change_request_from(
            &cli(&["submit", "main", "--no-wait"]),
            folder,
            caller.clone(),
        );
        match asked {
            Some(Request::Submit {
                folder: f,
                caller: sent,
                submit,
            }) => {
                assert_eq!(f, folder);
                assert_eq!(sent, caller);
                assert_eq!(submit.branch, "main");
            }
            other => panic!("{other:?}"),
        }
    }
}
