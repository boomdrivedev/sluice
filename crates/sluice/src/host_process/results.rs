//! What this computer's tasks measured, read for `sluice costs` from the
//! results that it recorded in the store.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use sluice_core::records::{parse_lines, ResultKind, ResultLine};
use sluice_seams::{ResultAsk, State};

/// How many of a task's last results `sluice costs` reads.
pub const LAST: usize = 20;

/// What one result of a task measured: when it was recorded, the time
/// its runner says it took, and its CPU time and peak memory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Measure {
    pub at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<u64>,
    pub cpu_ms: u64,
    pub peak_memory: u64,
}

/// What a task's results on a branch measured on this host: its last
/// [`LAST`] results with figures, oldest first; and, where every result
/// this host holds of it carries the reason it has none, that reason.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Measured {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub results: Vec<Measure>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unmeasured: Option<String>,
}

/// What each of `tasks` measured on `branch` in the results that this
/// computer recorded in `state`, as [`measured_from`] reads them.
pub fn measured(
    state: &dyn State,
    branch: &str,
    tasks: &BTreeSet<String>,
) -> Result<BTreeMap<String, Measured>> {
    let mut ask = ResultAsk::default();
    ask.tasks = tasks.clone();
    let lines: Vec<ResultLine> = parse_lines(&state.own_results(branch, &ask)?)?;
    Ok(measured_from(lines, branch, tasks))
}

/// What each of `tasks` measured on `branch` in `lines`, results as this
/// host keeps them: of those this host ran itself, signed by no other, each
/// task's last [`LAST`] that carry figures, in the order they were
/// recorded; and where none does and each carries the reason it has none,
/// the latest's reason. A task none of whose results gives figures or a
/// reason is left out: it was never measured here.
pub fn measured_from(
    lines: impl IntoIterator<Item = ResultLine>,
    branch: &str,
    tasks: &BTreeSet<String>,
) -> BTreeMap<String, Measured> {
    let mut ran: BTreeMap<String, Vec<ResultLine>> = BTreeMap::new();
    for line in lines {
        if line.branch == branch
            && line.kind == ResultKind::Ran
            && line.signer.is_none()
            && tasks.contains(&line.task)
        {
            ran.entry(line.task.clone()).or_default().push(line);
        }
    }
    ran.into_iter()
        .map(|(task, mut lines)| {
            // The lines in the order they were recorded.
            lines.sort_by(|a, b| a.at.cmp(&b.at));
            let mut results: Vec<Measure> = lines
                .iter()
                .filter_map(|l| {
                    Some(Measure {
                        at: l.at.clone(),
                        took_ms: l.took_ms,
                        cpu_ms: l.figures.cpu_ms?,
                        peak_memory: l.figures.peak_memory?,
                    })
                })
                .collect();
            results.drain(..results.len().saturating_sub(LAST));
            let unmeasured = match results.is_empty() {
                true => lines
                    .iter()
                    .map(|l| l.figures.unmeasured.clone())
                    .collect::<Option<Vec<String>>>()
                    .and_then(|reasons| reasons.last().cloned()),
                false => None,
            };
            (
                task,
                Measured {
                    results,
                    unmeasured,
                },
            )
        })
        .filter(|(_, m)| !m.results.is_empty() || m.unmeasured.is_some())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A result of `task` on `branch` recorded at second `n`, of `kind`,
    /// with the figures `figures` gives, as a line.
    fn measured_line(task: &str, branch: &str, n: u32, kind: &str, figures: &str) -> String {
        format!(
            "{{\"at\":\"2026-11-13T00:{:02}:{:02}Z\",\"kind\":\"{kind}\",\"task\":\"{task}\",\
             \"hash\":\"h{n}\",\"outcome\":\"pass\",\"branch\":\"{branch}\",\
             \"combination\":\"c{n}\",\"took_ms\":60000{figures}}}\n",
            n / 60,
            n % 60
        )
    }

    /// The host process answers each task's last twenty results on a
    /// branch with their figures, oldest first, leaving out replays,
    /// results with no figures and other branches'; a task whose every
    /// result carries the reason it has none gives that reason, and one
    /// never measured is left out.
    #[test]
    fn a_tasks_last_twenty_results() {
        let mut log = String::new();
        let figures = |n: u32| format!(",\"cpu_ms\":{},\"peak_memory\":{}", 1_000 * n, 10 * n);
        let hidden = ",\"unmeasured\":\"this host hides other processes' environments\"";
        for n in 1..=25 {
            log.push_str(&measured_line("cli:build", "main", n, "ran", &figures(n)));
        }
        // Left out: a replay, a result with no figures, another
        // branch's.
        log.push_str(&measured_line("cli:build", "main", 26, "replayed", ""));
        log.push_str(&measured_line("cli:build", "main", 27, "ran", ""));
        log.push_str(&measured_line(
            "cli:build",
            "other",
            28,
            "ran",
            &figures(28),
        ));
        for n in 30..=31 {
            log.push_str(&measured_line("cli:test", "main", n, "ran", hidden));
        }
        log.push_str(&measured_line("root:licenses", "main", 32, "ran", ""));
        let tasks: BTreeSet<String> = ["cli:build", "cli:test", "root:licenses", "cli:dist"]
            .map(str::to_string)
            .into();
        let measured = measured_from(
            parse_lines::<ResultLine>(log.as_bytes()).unwrap(),
            "main",
            &tasks,
        );
        assert_eq!(
            measured.keys().collect::<Vec<_>>(),
            ["cli:build", "cli:test"]
        );
        let build = &measured["cli:build"];
        assert_eq!(build.results.len(), LAST);
        assert_eq!(build.unmeasured, None);
        assert_eq!(
            build.results[0],
            Measure {
                at: "2026-11-13T00:00:06Z".into(),
                took_ms: Some(60_000),
                cpu_ms: 6_000,
                peak_memory: 60,
            }
        );
        assert_eq!(build.results[LAST - 1].cpu_ms, 25_000);
        assert_eq!(
            measured["cli:test"],
            Measured {
                results: Vec::new(),
                unmeasured: Some("this host hides other processes' environments".into()),
            }
        );
    }
}
