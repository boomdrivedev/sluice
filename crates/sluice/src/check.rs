//! `sluice check`: named checks run at a revision the branch holds, when
//! asked (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`).
//!
//! The ask is made in two parts, so that no round waits for a runner that
//! is asked which tasks a revision has: [`read`], with no lock held, and
//! [`write`], the change. A wait follows them by [`follow`], whose every
//! step only reads. A [`status`] says where they stand and asks for none.

use std::io::Write;

use anyhow::Result;
use sluice_core::{
    AfterMerge, Answer, AskRefusal, Asked, CheckAnswer, Clock, FailedAfterMerge, RunAnswer, Sluice,
    Stands,
};

use crate::exec::Host;
use crate::host_process::protocol::CheckAsk;
use crate::told::{self, Kind};
use crate::{Pause, CONFLICT, FAILED, LANDED, STOPPED, USAGE, WAITING};

/// Why `sluice check` asked for nothing: its words, and the commands that
/// would ask.
pub struct Refused {
    words: String,
    next: Vec<String>,
}

impl Refused {
    /// `refusal` of `ask`; each command it names is a status where `status`
    /// is, so that following one asks for nothing, and has `--again` where
    /// the ask has it.
    fn of(refusal: &AskRefusal, ask: &CheckAsk, status: bool) -> Refused {
        let branches: &[String] = match refusal {
            AskRefusal::NotHeld { held_by, .. } => held_by,
            _ => &[],
        };
        let checks: String = ask
            .checks
            .iter()
            .map(|c| format!(" --check '{c}'"))
            .collect();
        let flag = match (status, ask.again) {
            (true, _) => " --status",
            (_, true) => " --again",
            _ => "",
        };
        let next = branches
            .iter()
            .map(|b| format!("sluice check {}{checks} --branch {b}{flag}", ask.revision))
            .collect();
        Refused {
            words: format!("refused: {refusal}"),
            next,
        }
    }

    /// The refusal said on `out`, and its exit.
    pub fn say(&self, json: bool, out: &mut dyn Write) -> Result<i32> {
        told::tell(out, json, Kind::Refused, &self.words, &self.next)?;
        Ok(CONFLICT)
    }
}

/// `--again` with no `--check`, refused on `out`: it names what runs once
/// more, and a revision has no checks of its own.
pub fn unnamed(out: &mut dyn Write) -> Result<i32> {
    writeln!(
        out,
        "sluice check: --again needs --check with a name: it runs a named check once more"
    )?;
    Ok(USAGE)
}

/// The branch that `ask` names, the repository's default where it names
/// none.
fn branch_of(host: &dyn Host, ask: &CheckAsk) -> Result<std::result::Result<String, Refused>> {
    if let Some(branch) = &ask.branch {
        return Ok(Ok(branch.clone()));
    }
    let unknown = || Refused {
        words: "refused: this host knows no default branch of the repository: name the branch \
                with --branch"
            .into(),
        next: Vec::new(),
    };
    let from = host.default_branch()?;
    Ok(from.map(|from| from.branch).ok_or_else(unknown))
}

/// What `ask` names, read: its branch, its commit, and the tasks of each
/// check there. It writes nothing, and may ask the branch's remote and the
/// runner.
pub fn read(
    s: &Sluice<'_>,
    host: &dyn Host,
    ask: &CheckAsk,
) -> Result<std::result::Result<Asked, Refused>> {
    let branch = match branch_of(host, ask)? {
        Ok(branch) => branch,
        Err(refused) => return Ok(Err(refused)),
    };
    let read = s.read_ask(&branch, &ask.revision, &ask.checks)?;
    let read = read.map(|asked| Asked {
        again: ask.again,
        ..asked
    });
    Ok(read.map_err(|refusal| Refused::of(&refusal, ask, false)))
}

/// `sluice check --status`: where the checks that `ask` names stand, from
/// the records as the host holds them. It asks for none, and exits by none.
pub fn status(s: &Sluice<'_>, host: &dyn Host, ask: &CheckAsk, out: &mut dyn Write) -> Result<i32> {
    let branch = match branch_of(host, ask)? {
        Ok(branch) => branch,
        Err(refused) => return refused.say(ask.json, out),
    };
    match s.checks_status(&branch, &ask.revision, &ask.checks)? {
        Ok(answer) => {
            out.write_all(said(&answer, &ask.revision, ask.json)?.as_bytes())?;
            Ok(LANDED)
        }
        Err(refusal) => Refused::of(&refusal, ask, true).say(ask.json, out),
    }
}

/// `asked` written as `ask` asked for it, and what it says: the answer, or
/// for a wait its document, which the wait follows on from.
pub fn write(s: &Sluice<'_>, asked: &Asked, ask: &CheckAsk, out: &mut dyn Write) -> Result<i32> {
    let answer = s.ask_checks(asked)?;
    let said = said(&answer, &ask.revision, ask.json || ask.wait)?;
    out.write_all(said.as_bytes())?;
    Ok(LANDED)
}

/// What a wait asks at each of its steps: where `asked` stands, as its
/// document. It asks for nothing, so a check that failed is not run again.
pub fn stands(s: &Sluice<'_>, asked: &Asked, out: &mut dyn Write) -> Result<i32> {
    out.write_all(said(&s.answer(asked)?, "", true)?.as_bytes())?;
    Ok(LANDED)
}

/// `answer` as the command prints it: its document on one line, or each
/// check on each system, one line each, with why beneath one that waits or
/// failed. `named` is the revision as the caller named it.
pub fn said(answer: &Answer, named: &str, json: bool) -> Result<String> {
    if json {
        let doc = serde_json::to_value(answer)?;
        return Ok(format!("{}\n", crate::json::line(&doc)));
    }
    let short = answer.revision.short();
    let head = match named.is_empty() || answer.revision.as_str().starts_with(named) {
        true => format!("{short}, landed on {}\n", answer.branch),
        false => format!("{named} is {short}, landed on {}\n", answer.branch),
    };
    Ok(head + &table(&answer.checks))
}

/// Each of `checks` on each of its systems, one line each, with what is said
/// beneath it.
fn table(checks: &[CheckAnswer]) -> String {
    let rows: Vec<([String; 5], &CheckAnswer, &RunAnswer)> = checks
        .iter()
        .flat_map(|c| c.runs.iter().map(move |r| (row(c, r), c, r)))
        .collect();
    let width = |n: usize| rows.iter().map(|(r, ..)| r[n].chars().count()).max();
    let widths: Vec<usize> = (0..5).map(|n| width(n).unwrap_or(0)).collect();
    let mut text = String::new();
    for (row, check, run) in &rows {
        let cells: Vec<String> = row
            .iter()
            .zip(&widths)
            .enumerate()
            .filter(|(_, (_, width))| **width > 0)
            .map(|(n, (cell, width))| match n {
                4 => format!("{cell:>width$}"),
                _ => format!("{cell:<width$}"),
            })
            .collect();
        text += &format!("  {}\n", cells.join("  ").trim_end());
        for line in beneath(check, run) {
            text += &format!("    {line}\n");
        }
    }
    text
}

/// Where the branch's own list of checks after a merge stands, and what of it
/// failed and stands, as `sluice status <branch>` shows them.
pub fn write_after_merge(after: &AfterMerge, out: &mut dyn Write) -> Result<()> {
    if let Some(at) = &after.revision {
        writeln!(out, "after each merge, at {}:", at.short())?;
        out.write_all(table(&after.checks).as_bytes())?;
    }
    if let Some(next) = &after.next {
        if after.revision.is_none() {
            writeln!(out, "after each merge:")?;
        }
        let runs = after.checks.iter().any(|c| c.state == Stands::Running);
        let then = if runs { ", once these end" } else { "" };
        writeln!(out, "  next at {}{then}", next.short())?;
    }
    if !after.failed.is_empty() {
        writeln!(out, "failed after a merge, and not passed since:")?;
    }
    for failed in &after.failed {
        writeln!(
            out,
            "  {}  at {}  {}",
            failed.check.check,
            failed.revision.short(),
            why(failed)
        )?;
        for run in &failed.check.runs {
            let tasks = run.failed.iter().filter_map(|f| f.log.as_ref());
            let logs: std::collections::BTreeSet<&String> = tasks.chain(&run.log).collect();
            for log in logs {
                writeln!(out, "    | {log}")?;
            }
        }
    }
    Ok(())
}

/// Why `failed` failed, on one line.
pub fn why(failed: &FailedAfterMerge) -> String {
    let why = failed.check.why.as_deref().unwrap_or("it failed");
    why.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A check on one system: its name, the system, the machine, where it
/// stands and how long it took.
fn row(check: &CheckAnswer, run: &RunAnswer) -> [String; 5] {
    let took = run.took_ms.map(|ms| {
        let seconds = i64::try_from(ms / 1000).unwrap_or(i64::MAX);
        sluice_core::overview::duration(seconds)
    });
    [
        check.check.clone(),
        run.system.clone().unwrap_or_default(),
        machine(run).unwrap_or_default(),
        match (run.flaky, run.replayed) {
            (true, _) => format!("{}, flaky", run.state.word()),
            (_, true) => format!("{}, replayed", run.state.word()),
            _ => run.state.word().to_string(),
        },
        took.unwrap_or_default(),
    ]
}

/// The pool or the host that has `run`, or ran it.
fn machine(run: &RunAnswer) -> Option<String> {
    let pool = run.pool.as_ref().map(|p| format!("pool {p}"));
    pool.or_else(|| run.host.as_ref().map(|h| format!("host {h}")))
}

/// Why a run waits or failed, or why its check was not asked for, which commit
/// ran in place of one passed over, and where what it printed is kept.
fn beneath(check: &CheckAnswer, run: &RunAnswer) -> Vec<String> {
    let of_check = check.why.as_ref().filter(|_| run.state == Stands::NotAsked);
    let mut lines: Vec<String> = run.why.iter().chain(of_check).cloned().collect();
    if let Some(at) = &check.ran_at {
        lines.push(format!("{} runs in its place", at.short()));
    }
    let logs = run.failed.iter().filter_map(|f| {
        let log = f.log.as_ref()?;
        Some(format!("{}: {log}", f.task))
    });
    lines.extend(logs);
    lines.extend(run.log.iter().map(|log| format!("its log: {log}")));
    lines
}

/// The lines a wait says of each run of `now` that stands otherwise than in
/// `before`.
fn changed(before: Option<&Answer>, now: &Answer) -> Vec<String> {
    let mut lines = Vec::new();
    for (n, check) in now.checks.iter().enumerate() {
        let was = before.and_then(|b| b.checks.get(n));
        for run in &check.runs {
            let same = |r: &&RunAnswer| r.system == run.system;
            let was = was.and_then(|c| c.runs.iter().find(same));
            if was.is_some_and(|w| w.state == run.state && w.why == run.why) {
                continue;
            }
            let on = run.system.as_ref().map(|s| format!(" on {s}"));
            let by = machine(run).map(|m| format!(", {m}"));
            let why = run.why.as_ref().map(|w| format!(": {w}"));
            lines.push(format!(
                "{}{} is {}{}{}",
                check.check,
                on.unwrap_or_default(),
                run.state.word(),
                by.unwrap_or_default(),
                why.unwrap_or_default()
            ));
        }
    }
    lines
}

/// How a wait goes on: until when, by which clock, and with which pause
/// between two steps.
pub struct Waits<'a> {
    pub deadline: Option<chrono::DateTime<chrono::Utc>>,
    pub clock: &'a dyn Clock,
    pub pause: &'a dyn Pause,
}

/// Follow the checks of `answer`, by `step`, which reads where they stand,
/// until each has ended or the wait runs out, `say` given a line for each
/// change; then the answer on `out`, as `ask` asked for it, and the wait's
/// exit. A step that fails is tried again, until none succeeded for
/// [`crate::UNANSWERED_FOR`]; what it could not read decides nothing.
pub fn follow(
    ask: &CheckAsk,
    mut answer: Answer,
    waits: &Waits<'_>,
    step: &mut dyn FnMut() -> Result<Answer>,
    say: &mut dyn FnMut(&str),
    out: &mut dyn Write,
) -> Result<i32> {
    let mut before: Option<Answer> = None;
    let mut unread: Option<chrono::DateTime<chrono::Utc>> = None;
    let code = loop {
        for line in changed(before.as_ref(), &answer) {
            say(&line);
        }
        let failed = |c: &CheckAnswer| c.state == Stands::Failed;
        if answer.checks.iter().all(CheckAnswer::ended) {
            break match answer.checks.iter().any(failed) {
                true => FAILED,
                false => LANDED,
            };
        }
        if waits.deadline.is_some_and(|d| waits.clock.now() >= d) {
            break WAITING;
        }
        if !waits.pause.pause() {
            break STOPPED;
        }
        before = Some(answer.clone());
        match step() {
            Ok(now) => {
                answer = now;
                unread = None;
            }
            Err(e) => {
                let now = waits.clock.now();
                if now - *unread.get_or_insert(now) >= crate::UNANSWERED_FOR {
                    return Err(e);
                }
            }
        }
    };
    out.write_all(said(&answer, &ask.revision, ask.json)?.as_bytes())?;
    out.flush()?;
    Ok(code)
}
