//! `sluice costs <branch>`: each check the branch's gate requires, with
//! the cost it takes on this host and the keys of `[costs]` that give it,
//! what they declare cut to this host's allocation as a submission's run
//! takes it (`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`),
//! or the even share where none does, beside what each of its tasks
//! measured in its last results on this host: the median of their cores,
//! CPU time over wall time; the largest of their peak memory; the median
//! of their wall time; and how many results, or the reason they carry no
//! figures (design 7 of
//! `a-hosts-room-is-counted-in-cores-and-memory-against-declared-costs`).
//!
//! It reads the gate and its costs from the policy at the branch's
//! revision, as this host last fetched it, and asks the runner which tasks
//! each tag holds there. What it shows decides nothing: a run's cost is
//! what its policy declares
//! (`a-runners-own-figures-are-shown-and-never-read@15463dbdf7a0`).

use std::collections::BTreeSet;
use std::io::Write;

use anyhow::Result;
use serde::Serialize;
use sluice_core::costs::{keys_naming, of_check, resolve, Cost, DeclaredCost};
use sluice_core::session::SessionRefusal;
use sluice_core::Sluice;
use sluice_seams::{Rev, TasksOf};

use crate::exec::Host;
use crate::host_process::results::{Measure, Measured};
use crate::host_process::Here;
use crate::profiles::github::render::time;
use crate::told::{self, Kind};
use crate::{Pushers, CONFLICT, LANDED};

pub struct Costs<'a> {
    pub branch: String,
    pub json: bool,
    pub host: &'a dyn Host,
    /// Where each branch lives, for what to say where it cannot be read.
    pub pushers: &'a dyn Pushers,
}

/// `--json`'s document.
#[derive(Serialize)]
struct Document {
    branch: String,
    revision: Rev,
    /// This host's even share, in cores: what a check with no cost takes.
    share: usize,
    checks: Vec<CheckCost>,
}

/// One check of the gate: the cost it takes on this host and the keys that
/// give it, or none and the even share; and each of its tasks.
#[derive(Serialize)]
struct CheckCost {
    check: String,
    /// The cost it takes on this host: what its keys declare, cut to this
    /// host's allocation.
    #[serde(skip_serializing_if = "Option::is_none")]
    cost: Option<Cost>,
    /// What its keys declare, where that is more than this host's
    /// allocation and so cut to it.
    #[serde(skip_serializing_if = "Option::is_none")]
    declared: Option<Cost>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    keys: Vec<String>,
    /// The even share it takes on this host, in cores, where it has no
    /// cost.
    #[serde(skip_serializing_if = "Option::is_none")]
    share: Option<usize>,
    tasks: Vec<TaskCost>,
}

/// What one task's last results on this host measured, or why none did.
#[derive(Serialize)]
struct TaskCost {
    task: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    measured: Option<Summary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unmeasured: Option<String>,
}

/// A task's last results summed up.
#[derive(Serialize)]
struct Summary {
    /// The median of their CPU time over their wall time; none where no
    /// result says its wall time.
    #[serde(skip_serializing_if = "Option::is_none")]
    cores: Option<f64>,
    /// The largest of their peak memory, in bytes.
    peak_memory: u64,
    /// The median of their wall time, in milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    took_ms: Option<u64>,
    /// How many results.
    results: usize,
}

impl Costs<'_> {
    pub fn run(&self, s: &Sluice<'_>, here: &Here<'_, '_>, out: &mut dyn Write) -> Result<i32> {
        let refuse = |out: &mut dyn Write, text: &str, next: &[String]| -> Result<i32> {
            told::tell(out, self.json, Kind::Refused, text, next)?;
            Ok(CONFLICT)
        };
        let plan = match s.session_plan(&self.branch)? {
            Ok(plan) => plan,
            Err(SessionRefusal::NoBranch) => {
                let text = crate::exec::not_held(self.host, self.pushers, &self.branch)?;
                return refuse(out, &text, &["sluice overview".to_string()]);
            }
            Err(SessionRefusal::NotManaged) => {
                let text = format!(
                    "refused: no [branches] table in .config/sluice.toml names {}",
                    self.branch
                );
                return refuse(out, &text, &[]);
            }
        };
        let required = plan.rules.require.clone();
        let tasks_of = s.seams().tests.tasks_of(&TasksOf {
            required: required.clone(),
            tests: plan.policy.tests.clone(),
            at: plan.base.clone(),
            run_alone: false,
        })?;
        let room = s.seams().tests.host_room()?;
        let share = room.share;
        let every: BTreeSet<String> = tasks_of.values().flat_map(|h| &h.tasks).cloned().collect();
        let measured = self
            .host
            .host_process()
            .measured(here, &self.branch, &every)?;
        let checks = required
            .iter()
            .map(|check| {
                let declared = of_check(&plan.rules.costs, check);
                // A submission's run of the check takes the whole
                // allocation at most, as the host's room counts it.
                let cost = declared.map(|d| {
                    let run = DeclaredCost {
                        cores: d.cores,
                        memory: d.memory,
                        undeclared: false,
                    };
                    resolve(&run, &room.allocation, share)
                });
                CheckCost {
                    check: check.clone(),
                    cost,
                    declared: declared.filter(|d| Some(*d) != cost),
                    keys: keys_naming(&plan.rules.costs, check)
                        .into_iter()
                        .map(|(key, _)| key.to_string())
                        .collect(),
                    share: declared.is_none().then_some(share),
                    tasks: tasks_of
                        .get(check)
                        .into_iter()
                        .flat_map(|h| &h.tasks)
                        .map(|task| task_cost(task, measured.get(task)))
                        .collect(),
                }
            })
            .collect();
        let doc = Document {
            branch: self.branch.clone(),
            revision: plan.base,
            share,
            checks,
        };
        match self.json {
            true => writeln!(out, "{}", crate::json::line(&serde_json::to_value(&doc)?))?,
            false => write_text(&doc, out)?,
        }
        Ok(LANDED)
    }
}

/// What `task`'s results on this host, `measured`, come to.
fn task_cost(task: &str, measured: Option<&Measured>) -> TaskCost {
    let summary = measured
        .filter(|m| !m.results.is_empty())
        .map(|m| summary(&m.results));
    TaskCost {
        task: task.to_string(),
        unmeasured: match summary {
            Some(_) => None,
            None => measured.and_then(|m| m.unmeasured.clone()),
        },
        measured: summary,
    }
}

/// The median of each result's cores, the largest peak memory, the median
/// wall time, and how many results there are.
fn summary(results: &[Measure]) -> Summary {
    let cores: Vec<f64> = results
        .iter()
        .filter_map(|r| {
            let took = r.took_ms.filter(|t| *t > 0)?;
            Some(r.cpu_ms as f64 / took as f64)
        })
        .collect();
    let took: Vec<f64> = results
        .iter()
        .filter_map(|r| r.took_ms.map(|t| t as f64))
        .collect();
    Summary {
        cores: median(cores).map(|c| (c * 10.0).round() / 10.0),
        peak_memory: results.iter().map(|r| r.peak_memory).max().unwrap_or(0),
        took_ms: median(took).map(|t| t.round() as u64),
        results: results.len(),
    }
}

/// The middle of `values`, or the mean of the two middle ones; none where
/// there are none.
fn median(mut values: Vec<f64>) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let n = values.len();
    Some(match n % 2 {
        1 => values[n / 2],
        _ => (values[n / 2 - 1] + values[n / 2]) / 2.0,
    })
}

/// For a person: the branch and this host's even share, then each check
/// with its cost, and beneath it each of its tasks with what it measured.
fn write_text(doc: &Document, out: &mut dyn Write) -> Result<()> {
    writeln!(
        out,
        "{} at {}: a check with no cost takes this host's even share, {}",
        doc.branch,
        doc.revision.short(),
        cores(doc.share as f64)
    )?;
    for check in &doc.checks {
        let cost = match (&check.cost, &check.declared) {
            (Some(cost), None) => format!(
                "costs {} by {}",
                cost_words(cost),
                crate::words::and_list(&check.keys)
            ),
            (Some(cost), Some(declared)) => format!(
                "costs {} by {}, which declares {}, more than this host's allocation",
                cost_words(cost),
                crate::words::and_list(&check.keys),
                cost_words(declared)
            ),
            (None, _) => format!("takes the even share, {}", cores(doc.share as f64)),
        };
        writeln!(out, "{}: {cost}", check.check)?;
        for task in &check.tasks {
            let what = match (&task.measured, &task.unmeasured) {
                (Some(m), _) => measured_words(m),
                (None, Some(why)) => format!("no figures: {why}"),
                (None, None) => "no result measured here".to_string(),
            };
            writeln!(out, "  {}: {what}", task.task)?;
        }
    }
    Ok(())
}

/// `8 cores and 12 GiB`, or `1 core` where it counts no memory.
fn cost_words(cost: &Cost) -> String {
    match cost.memory {
        0 => cores(cost.cores as f64),
        memory => format!("{} and {}", cores(cost.cores as f64), bytes(memory)),
    }
}

/// `measured 7.5 cores, 10 GiB at most, 2m 3s, over 4 results`.
fn measured_words(m: &Summary) -> String {
    let mut parts = Vec::new();
    if let Some(c) = m.cores {
        parts.push(cores(c));
    }
    parts.push(format!("{} at most", bytes(m.peak_memory)));
    if let Some(t) = m.took_ms {
        parts.push(time(t));
    }
    let results = match m.results {
        1 => "1 result".to_string(),
        n => format!("{n} results"),
    };
    format!("measured {}, over {results}", parts.join(", "))
}

/// `1 core`, `4 cores`, `7.5 cores`.
fn cores(n: f64) -> String {
    match n == 1.0 {
        true => "1 core".to_string(),
        false => format!("{n} cores"),
    }
}

/// A size in the largest of GiB, MiB and KiB it reaches, to a tenth.
fn bytes(n: u64) -> String {
    let units = [(1u64 << 30, "GiB"), (1 << 20, "MiB"), (1 << 10, "KiB")];
    for (size, unit) in units {
        if n >= size {
            let tenths = (n as f64 / size as f64 * 10.0).round() / 10.0;
            return format!("{tenths} {unit}");
        }
    }
    format!("{n} bytes")
}
