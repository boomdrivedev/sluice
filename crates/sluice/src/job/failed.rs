//! What each failed check of a job's run printed last, the end of the job's
//! log: whoever opens a red job reads there why it is red. Anyone may read
//! that log, so each output is cleaned as a pull request's report cleans it,
//! by [`Scrub::here`] and whole before it is cut, and one that nothing can
//! clean is left out, its line saying so
//! (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).

use std::collections::BTreeSet;

use sluice_seams::{Outcome, RunLogs, RunReport};

use crate::scrub::{last_lines, plain, Scrub, NOT_SHOWN, TOOLCHAIN_UNKNOWN};

/// The most lines of one output.
const EACH: usize = 80;
/// The most lines in all, those that name the checks among them; more only
/// where the names alone are more.
const ALL: usize = 400;

/// The tasks of `report` whose output says why it is red: those that failed,
/// those that failed a check which depends on them, and, in a run that its
/// time limit ended, those left without a result.
pub fn tasks(report: &RunReport) -> Vec<String> {
    named(report).into_iter().map(|(task, _)| task).collect()
}

/// [`tasks`], each with the line that names it.
fn named(report: &RunReport) -> Vec<(String, String)> {
    let ran = report.tasks.iter().chain(&report.dependencies);
    let mut seen = BTreeSet::new();
    let mut named: Vec<(String, String)> = ran
        .filter(|t| t.outcome == Outcome::Fail && seen.insert(&t.task))
        .map(|t| (t.task.clone(), format!("failed: {}", t.task)))
        .collect();
    if report.timed_out {
        let cut = report.missing.iter();
        named.extend(
            cut.filter(|t| !report.kept_out.contains(t))
                .map(|t| (t.clone(), format!("ended by the time limit: {t}"))),
        );
    }
    named
}

/// An output as the log shows it.
enum Printed {
    /// Cleaned, and not cut yet.
    Text(String),
    /// Why there is none.
    Not(&'static str),
}

/// `text`, cleaned by `scrub`; `None` for an output that is gone, and for a
/// host whose settings do not read.
fn printed(text: Option<&String>, scrub: Option<&Scrub>) -> Printed {
    let Some(text) = text else {
        return Printed::Not("What it printed could not be read.");
    };
    let Some(scrub) = scrub else {
        return Printed::Not(NOT_SHOWN);
    };
    let text = scrub.scrub(text);
    if text == TOOLCHAIN_UNKNOWN {
        return Printed::Not(TOOLCHAIN_UNKNOWN);
    }
    let text = plain(&text.replace("\r\n", "\n"));
    match text.trim_end() {
        "" => Printed::Not("It printed nothing."),
        text => Printed::Text(text.into()),
    }
}

/// `line` as GitHub's runner only shows it: it obeys a line that begins with
/// `::`, and one that holds `##[`, whoever printed it.
fn inert(line: &str) -> String {
    let line = line.replace("##[", "# #[");
    match line.trim_start().strip_prefix("::") {
        Some(rest) => format!(": :{rest}"),
        None => line,
    }
}

/// The most lines of each output, at most [`EACH`], with which outputs of
/// `lengths` lines take no more than `room`.
fn share(lengths: &[usize], room: usize) -> usize {
    (0..=EACH)
        .rev()
        .find(|most| lengths.iter().map(|l| l.min(most)).sum::<usize>() <= room)
        .unwrap_or(0)
}

/// Why `report` is red, by what its run printed, `logs`, as `scrub` cleans
/// it: each failed check's name, and the last lines of its output under it.
/// Checks with no output of their own stand together over the run's. `None`
/// where nothing failed. `logs` is `None` where they could not be read, and
/// `scrub` where the host's settings do not read.
pub fn words(report: &RunReport, logs: Option<&RunLogs>, scrub: Option<&Scrub>) -> Option<String> {
    let named = named(report);
    let own = |task: &str| logs.and_then(|l| l.tasks.iter().find(|l| l.task == task));
    let (with, without): (Vec<_>, Vec<_>) =
        named.into_iter().partition(|(task, _)| own(task).is_some());
    let mut outputs: Vec<(Vec<String>, &str, Printed)> = with
        .into_iter()
        .map(|(task, line)| {
            let text = own(&task).map(|l| &l.text);
            (vec![line], "it", printed(text, scrub))
        })
        .collect();
    let mut without: Vec<String> = without.into_iter().map(|(_, line)| line).collect();
    if report.timed_out && outputs.is_empty() && without.is_empty() {
        // A run of one command names no check that the limit ended.
        without.push("ended by the time limit: the run".into());
    }
    if !without.is_empty() {
        let run = logs.and_then(|l| l.run.as_ref());
        outputs.push((without, "the run", printed(run, scrub)));
    }
    if outputs.is_empty() {
        return None;
    }

    let mut said = vec!["Why the run is red, by what each failed check printed last:".to_string()];
    if let Some(left) = scrub.and_then(Scrub::left) {
        said.extend(left.lines().map(String::from));
    }
    said.extend(report.failed_by.iter().map(|f| {
        let by = f.by.join(", ");
        format!("failed: {}, by what it depends on: {by}", f.task)
    }));
    let names: usize = outputs.iter().map(|(names, ..)| names.len()).sum();
    let lengths: Vec<usize> = outputs
        .iter()
        .filter_map(|(_, _, printed)| match printed {
            Printed::Text(text) => Some(text.lines().count()),
            Printed::Not(_) => None,
        })
        .collect();
    let most = share(&lengths, ALL.saturating_sub(said.len() + names));
    for (mut names, who, printed) in outputs {
        let text = match printed {
            Printed::Text(text) if most > 0 => text,
            Printed::Text(_) => {
                said.extend(names.iter().map(|n| {
                    format!("{n}. What {who} printed is left out: too many checks failed.")
                }));
                continue;
            }
            Printed::Not(why) => {
                said.extend(names.iter().map(|n| format!("{n}. {why}")));
                continue;
            }
        };
        let kept: Vec<String> = last_lines(&text, most).lines().map(inert).collect();
        let lines = match kept.len() {
            1 => "last line".to_string(),
            n => format!("last {n} lines"),
        };
        if let Some(last) = names.last_mut() {
            last.push_str(&format!(". The {lines} that {who} printed:"));
        }
        said.append(&mut names);
        said.extend(kept);
    }
    Some(said.join("\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use sluice_seams::{Enforced, FailedBy, Source, TaskLog, TaskResult};

    fn result(task: &str, outcome: Outcome) -> TaskResult {
        TaskResult {
            task: task.into(),
            hash: "h".into(),
            outcome,
            source: Source::Ran { host: "job".into() },
            took_ms: None,
            attempts: None,
            tests: None,
            figures: Default::default(),
        }
    }

    /// A run in which each of `failed` failed, and `ok:test` passed.
    fn red(failed: &[&str]) -> RunReport {
        let mut tasks = vec![result("ok:test", Outcome::Pass)];
        tasks.extend(failed.iter().map(|t| result(t, Outcome::Fail)));
        RunReport {
            tasks,
            executor: Enforced {
                kind: "open".into(),
                confined: false,
                processors: None,
                memory: None,
                network: None,
                docker: false,
                grant: Default::default(),
            },
            missing: Vec::new(),
            not_run: Vec::new(),
            dependencies: Vec::new(),
            failed_by: Vec::new(),
            timed_out: false,
            detail: None,
            kept_out: Vec::new(),
            never_cached: Vec::new(),
            refusals_unread: None,
            refused: None,
        }
    }

    fn logs(run: &str, tasks: &[(&str, &str)]) -> RunLogs {
        RunLogs {
            run: Some(run.into()),
            tasks: tasks
                .iter()
                .map(|(task, text)| TaskLog {
                    task: task.to_string(),
                    text: text.to_string(),
                })
                .collect(),
        }
    }

    fn numbered(n: usize) -> String {
        (1..=n).map(|n| format!("line {n}\n")).collect()
    }

    /// What is said under the first line, line by line.
    fn said(report: &RunReport, logs: &RunLogs) -> Vec<String> {
        let words = words(report, Some(logs), Some(&Scrub::shapes())).expect("a red run");
        words.lines().skip(1).map(String::from).collect()
    }

    #[test]
    fn a_failed_check_gives_its_last_eighty_lines_under_its_name() {
        let said = said(&red(&["a:test"]), &logs("", &[("a:test", &numbered(100))]));
        assert_eq!(
            said[0],
            "failed: a:test. The last 80 lines that it printed:"
        );
        assert_eq!((said.len(), said[1].as_str()), (81, "line 21"));
        assert_eq!(said[80], "line 100");
        let green = words(
            &red(&[]),
            Some(&logs("printed", &[])),
            Some(&Scrub::shapes()),
        );
        assert_eq!(green, None);
    }

    /// Many failed checks take 400 lines at most, the first as many as the
    /// last; what a short one leaves goes to the others, and each is named
    /// however many there are.
    #[test]
    fn many_failed_checks_share_one_bound_evenly() {
        let long = numbered(100);
        for (n, each) in [(5, 78), (12, 32), (399, 0), (500, 0)] {
            let names: Vec<String> = (0..n).map(|n| format!("t{n}:test")).collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let printed: Vec<(&str, &str)> = names.iter().map(|t| (*t, long.as_str())).collect();
            let said = said(&red(&names), &logs("", &printed));
            assert_eq!(said.len(), n * (each + 1), "{n} checks");
            assert!(said.len() < ALL || each == 0, "{n} checks");
            for (i, name) in names.iter().enumerate() {
                let line = &said[i * (each + 1)];
                assert!(line.starts_with(&format!("failed: {name}. ")), "{line}");
            }
        }
        let printed = [("a", "one\n"), ("b", &*long), ("c", &*long)];
        let said = said(&red(&["a", "b", "c"]), &logs("", &printed));
        assert_eq!(
            said[..2],
            ["failed: a. The last line that it printed:", "one"]
        );
        assert_eq!(said.len(), 2 + 81 + 81);
    }

    /// The words are those that a pull request's report gives: a token's
    /// shape is taken out, and a home folder's path, which is no secret,
    /// stands in both.
    #[test]
    fn the_words_are_cleaned_as_a_reports_are() {
        use crate::profiles::github::render;
        // Made here, so that no file holds a word of a token's form.
        let token = format!("{}_{}", "ghp", "a1B2".repeat(9));
        let printed = format!("sent {token}\nread /home/runner/work/app/a.txt\n");
        let clean = "sent [redacted]\nread /home/runner/work/app/a.txt";
        let said = said(&red(&["a:test"]), &logs("", &[("a:test", &printed)]));
        assert_eq!(said[1..].join("\n"), clean);
        let report = render::report(
            &render::tests::blamed(),
            &render::Context {
                names: &Default::default(),
                repo_url: "https://github.com/o/r".into(),
                log_lines: Some(EACH),
                read_log: &|_| Some(printed.clone()),
                scrub: &Scrub::shapes(),
            },
        );
        assert!(report.contains(&format!("```\n{clean}\n```")), "{report}");
    }

    /// What nothing can clean is left out, and the check's line says so: the
    /// host's settings do not read, or what the toolchain gave is not known.
    #[test]
    fn an_output_that_nothing_can_clean_is_left_out() {
        let unclean = format!("printed\n{}\n", crate::scrub::UNCLEANED);
        let logs = logs("", &[("a:test", &unclean)]);
        let red = red(&["a:test"]);
        for (scrub, why) in [
            (None, NOT_SHOWN),
            (Some(&Scrub::shapes()), TOOLCHAIN_UNKNOWN),
        ] {
            let words = words(&red, Some(&logs), scrub).unwrap();
            let (_, said) = words.split_once('\n').unwrap();
            assert_eq!(said, format!("failed: a:test. {why}\n"));
        }
        let unread = words(&red, None, Some(&Scrub::shapes())).unwrap();
        assert!(
            unread.ends_with("failed: a:test. What it printed could not be read.\n"),
            "{unread}"
        );
    }

    /// Checks with nothing of their own are named over what the run printed,
    /// given once; where the run printed nothing, each line says so.
    #[test]
    fn a_check_that_printed_nothing_says_so() {
        let red = red(&["a:test", "b:test"]);
        assert_eq!(
            said(&red, &logs("moon ran\nboth\n", &[])),
            [
                "failed: a:test",
                "failed: b:test. The last 2 lines that the run printed:",
                "moon ran",
                "both"
            ]
        );
        assert_eq!(
            said(&red, &logs("", &[("a:test", "\n")])),
            [
                "failed: a:test. It printed nothing.",
                "failed: b:test. It printed nothing."
            ]
        );
    }

    #[test]
    fn a_check_that_the_time_limit_ended_gives_what_it_printed() {
        let mut report = red(&[]);
        report.timed_out = true;
        let ended = said(&report, &logs("waiting\n", &[]));
        assert_eq!(
            ended,
            [
                "ended by the time limit: the run. The last line that the run printed:",
                "waiting"
            ]
        );
        report.missing = vec!["a:slow".into(), "a:local".into()];
        report.kept_out = vec!["a:local".into()];
        let ended = said(&report, &logs("", &[("a:slow", "step 1 of 9\n")]));
        assert_eq!(
            ended,
            [
                "ended by the time limit: a:slow. The last line that it printed:",
                "step 1 of 9"
            ]
        );
    }

    /// A check that a task it depends on failed is named beside that task,
    /// whose output says why.
    #[test]
    fn a_check_failed_by_another_task_gives_that_tasks_output() {
        let mut report = red(&[]);
        report.dependencies = vec![result("a:build", Outcome::Fail)];
        report.failed_by = vec![FailedBy {
            task: "a:test".into(),
            by: vec!["a:build".into()],
        }];
        assert_eq!(tasks(&report), ["a:build"]);
        assert_eq!(
            said(&report, &logs("", &[("a:build", "no such file\n")])),
            [
                "failed: a:test, by what it depends on: a:build",
                "failed: a:build. The last line that it printed:",
                "no such file"
            ]
        );
    }

    /// GitHub's runner obeys no line that a check printed, one behind a
    /// return or a colour code among them.
    #[test]
    fn no_line_of_a_check_is_a_command_of_the_runner() {
        let printed = "a\r::set-output name=x::y\n \u{1b}[1m::error::z\nb ##[group]c\nstd::fmt\n";
        let said = said(&red(&["a:test"]), &logs("", &[("a:test", printed)]));
        assert_eq!(
            said[1..],
            [
                "a",
                ": :set-output name=x::y",
                ": :error::z",
                "b # #[group]c",
                "std::fmt"
            ]
        );
    }
}
