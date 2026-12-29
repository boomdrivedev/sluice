//! The end of what each failed check printed, for whoever mends it: the
//! words an outcome is handed over in end with it. It is read from the
//! files this computer keeps as the outcome is handed over, and written
//! into no event. A run elsewhere, as a pool's, leaves no file here, and
//! the words are then the notice alone. It is cleaned here, by the secrets
//! this computer holds, so no reader of the words has to clean them
//! (`no-tool-repeats-a-secret-or-a-private-name@05fee066a88b`).

use anyhow::Result;
use sluice_seams::{Decided, TaskLog};

use crate::scrub::{end, plain, Scrub, NOT_SHOWN};

/// The most lines of output, of every failed check together.
const LINES: usize = 20;
/// The most bytes of output, of every failed check together.
const BYTES: usize = 2048;

/// The end of what each failed check of `decided` printed, under the
/// check's name, as `scrub`, [`Scrub::here`], cleans it; `None` where this
/// computer keeps none of it. Where the host's settings do not read, what
/// they keep secret is not known, and the words say only where the output
/// is.
pub fn of(decided: &Decided, scrub: impl FnOnce() -> Result<Scrub>) -> Option<String> {
    let Decided::Failed { logs, .. } = decided else {
        return None;
    };
    if !logs.iter().any(|l| std::path::Path::new(&l.text).exists()) {
        return None;
    }
    let Ok(scrub) = scrub() else {
        let mut at: Vec<&str> = logs.iter().map(|l| l.text.as_str()).collect();
        at.dedup();
        return Some(format!("{NOT_SHOWN} It is kept at {}", at.join(", ")));
    };
    let printed = ends(logs, &scrub)?;
    Some(match scrub.left() {
        Some(left) => format!("{left}\n{printed}"),
        None => printed,
    })
}

/// `notice`, then the end of what each failed check of `decided` printed.
pub fn after(notice: String, decided: &Decided, scrub: impl FnOnce() -> Result<Scrub>) -> String {
    match of(decided, scrub) {
        Some(printed) => format!("{notice}\n{printed}"),
        None => notice,
    }
}

/// The end of each of `logs`, cleaned by `scrub`, those that name one file
/// given it once. Each takes an even share of what the ones before it left
/// of the bound.
fn ends(logs: &[TaskLog], scrub: &Scrub) -> Option<String> {
    let mut files: Vec<(&str, Vec<&str>)> = Vec::new();
    for log in logs {
        match files.iter_mut().find(|(at, _)| *at == log.text) {
            Some((_, tasks)) => tasks.push(&log.task),
            None => files.push((&log.text, vec![&log.task])),
        }
    }
    let printed: Vec<(String, String)> = files
        .into_iter()
        .filter_map(|(at, tasks)| {
            let text = std::fs::read(at).ok()?;
            // Whole, since a cut can leave a part of a secret that nothing
            // knows it by.
            let text = scrub.scrub_kept(&plain(&String::from_utf8_lossy(&text)), at);
            (!text.trim().is_empty()).then(|| (tasks.join(", "), text))
        })
        .take(LINES)
        .collect();
    let (mut lines, mut bytes) = (LINES, BYTES);
    let mut said = Vec::new();
    for (i, (tasks, text)) in printed.iter().enumerate() {
        let left = printed.len() - i;
        let kept = newest(text, lines.div_ceil(left), bytes / left);
        lines -= kept.len();
        bytes -= kept.iter().map(|l| l.len() + 1).sum::<usize>();
        said.push(format!("The end of what {tasks} printed:"));
        said.extend(kept.into_iter().map(String::from));
    }
    (!said.is_empty()).then(|| said.join("\n"))
}

/// The newest lines of `text` that say something, within `lines` and
/// `bytes`, each with its line break: whole ones, or the end of the newest
/// where it alone is longer.
fn newest(text: &str, lines: usize, bytes: usize) -> Vec<&str> {
    let mut kept = Vec::new();
    let mut room = bytes;
    let said = text.lines().rev().map(str::trim_end);
    for line in said.filter(|l| !l.is_empty()).take(lines) {
        if line.len() < room {
            kept.push(line);
            room -= line.len() + 1;
            continue;
        }
        if kept.is_empty() {
            kept.push(end(line, bytes.saturating_sub(1)));
        }
        break;
    }
    kept.reverse();
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A log of `task` that holds `text`, kept in `folder`.
    fn kept(folder: &std::path::Path, task: &str, text: &str) -> TaskLog {
        let at = folder.join(format!("{task}.log"));
        std::fs::write(&at, text).unwrap();
        TaskLog {
            task: task.into(),
            text: at.to_string_lossy().into_owned(),
        }
    }

    /// The lines of output in `said`, without the lines that name checks.
    fn output(said: &str) -> Vec<&str> {
        said.lines()
            .filter(|l| !l.starts_with("The end of what "))
            .collect()
    }

    #[test]
    fn a_failed_checks_last_lines_are_given_under_its_name() {
        crate::in_kit(|kit, _| {
            let text: String = (1..=30).map(|n| format!("line {n}\n")).collect();
            let log = kept(kit.state(), "make-check", &text);
            let said = ends(&[log], &Scrub::shapes()).unwrap();
            assert!(
                said.starts_with("The end of what make-check printed:\nline 11\n"),
                "{said}"
            );
            assert!(said.ends_with("\nline 30"), "{said}");
            assert_eq!(output(&said).len(), LINES);
        })
    }

    /// The whole output is cleaned before it is cut, so a secret of several
    /// lines whose first is cut off is not in the words, nor one that a
    /// colour code splits.
    #[test]
    fn no_secret_of_the_output_is_given() {
        crate::in_kit(|kit, _| {
            let key = "c2VjcmV0c2VjcmV0\n".repeat(30);
            let text = format!(
                "token s3cr3t-value\nghp_\u{1b}[1mabcdefghijklmnopqrstuvwxyz0123\u{1b}[0m\n\
                 -----BEGIN PRIVATE KEY-----\n{key}-----END PRIVATE KEY-----\nwrong name\n"
            );
            let env = [("API_TOKEN".to_string(), "s3cr3t-value".to_string())];
            let log = kept(kit.state(), "make-check", &text);
            let said = ends(&[log], &Scrub::new(env.into_iter())).unwrap();
            assert_eq!(
                output(&said),
                ["token [redacted]", "[redacted]", "[redacted]", "wrong name"]
            );
        })
    }

    /// The failure of a check whose log is `log`.
    fn failed(log: TaskLog) -> Decided {
        Decided::Failed {
            failed: vec![log.task.clone()],
            combination: sluice_seams::Rev::new("c1"),
            submissions: vec![1],
            timed_out: false,
            logs: vec![log],
        }
    }

    /// A secret that the host's settings give every run is not in the words,
    /// and one too short to take out is named before them.
    #[test]
    fn no_secret_the_host_gives_a_run_is_given() {
        crate::in_kit(|kit, _| {
            let text = "login made \u{1b}[31mby this\u{1b}[0m test\nfailed\n";
            let decided = failed(kept(kit.state(), "make-check", text));
            let given = [("CACHE_PASSWORD", "made by this test"), ("CACHE_KEY", "ab")]
                .map(|(k, v)| (k.to_string(), v.to_string()));
            let said = of(&decided, || {
                Ok(Scrub::with(std::iter::empty(), given.into_iter()))
            })
            .unwrap();
            assert!(said.contains("gives CACHE_KEY a secret"), "{said}");
            assert!(
                said.ends_with("\nThe end of what make-check printed:\nlogin [redacted]\nfailed"),
                "{said}"
            );
        })
    }

    /// Where the host's settings do not read, nothing of the output is
    /// given, nor of why they do not.
    #[test]
    fn an_output_is_kept_back_where_the_settings_do_not_read() {
        crate::in_kit(|kit, _| {
            let log = kept(kit.state(), "make-check", "printed\n");
            let at = log.text.clone();
            let said = of(&failed(log), || Err(anyhow::anyhow!("a line of the file"))).unwrap();
            assert!(said.ends_with(&format!("It is kept at {at}")), "{said}");
            assert!(
                !said.contains("printed\n") && !said.contains("a line"),
                "{said}"
            );
        })
    }

    /// An output that was kept uncleaned, since what its toolchain gave it is
    /// not known, is not given, and the words say where it is.
    #[test]
    fn an_output_is_kept_back_where_its_toolchain_is_not_known() {
        crate::in_kit(|kit, _| {
            let text = format!("printed\n{}\n", crate::scrub::UNCLEANED);
            let log = kept(kit.state(), "make-check", &text);
            let at = log.text.clone();
            let said = of(&failed(log), || Ok(Scrub::shapes())).unwrap();
            assert!(said.ends_with(&format!("It is kept at {at}")), "{said}");
            assert!(!said.contains("printed\n"), "{said}");
        })
    }

    #[test]
    fn an_output_of_five_megabytes_gives_two_kilobytes() {
        crate::in_kit(|kit, _| {
            let many = format!("{}\n", "x".repeat(499)).repeat(10_000);
            let log = kept(kit.state(), "many", &many);
            let said = ends(&[log], &Scrub::shapes()).unwrap();
            assert_eq!(output(&said).len(), 4, "whole lines alone: {said}");
            let one = "é".repeat(2_500_000);
            let log = kept(kit.state(), "one", &one);
            let said = ends(&[log], &Scrub::shapes()).unwrap();
            let [line] = output(&said)[..] else {
                panic!("one line: {said}")
            };
            assert!(line.len() <= BYTES && line.len() > BYTES - 4, "{said}");
        })
    }

    /// Two failed checks share the bound, and what a short one leaves goes to
    /// the next; two that name one run's output are given it once.
    #[test]
    fn failed_checks_share_one_bound() {
        crate::in_kit(|kit, _| {
            let long: String = (1..=30).map(|n| format!("line {n}\n")).collect();
            let a = kept(kit.state(), "a", "only\n");
            let b = kept(kit.state(), "b", &long);
            let c = TaskLog {
                task: "c".into(),
                ..b.clone()
            };
            let said = ends(&[a, b, c], &Scrub::shapes()).unwrap();
            assert!(
                said.starts_with(
                    "The end of what a printed:\nonly\nThe end of what b, c printed:\nline 12\n"
                ),
                "{said}"
            );
            assert_eq!(output(&said).len(), LINES);
        })
    }

    /// A pool's run keeps its output elsewhere, and a check that printed
    /// nothing has none.
    #[test]
    fn an_output_that_is_not_here_adds_nothing() {
        crate::in_kit(|kit, _| {
            let elsewhere = TaskLog {
                task: "a".into(),
                text: kit.state().join("none/a.log").display().to_string(),
            };
            let empty = kept(kit.state(), "b", "\n");
            assert_eq!(ends(&[elsewhere, empty], &Scrub::shapes()), None);
            assert_eq!(ends(&[], &Scrub::shapes()), None);
        })
    }
}
