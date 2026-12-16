//! The workflows `sluice init actions` writes: `sluice.yml`, a pool's run in
//! two jobs, a `checks` job on the runner its system names that holds no
//! key, no identity token and no secret, and a `sign` job that runs none of
//! the combination's code and signs the keys its tree bears out with the
//! job's own identity (`a-launched-run-runs-in-one-job-and-is-signed-in-another`);
//! and `sluice-pr.yml`, a pull request's head run on each system the pool's
//! runners name. Each job is one step of sluice's own action, which names
//! the release of sluice it installs, so neither workflow names a version
//! (`a-tool-runs-in-a-workflow-only-as-one-step-of-its-own-action`,
//! `sluice-runs-in-a-workflow-by-its-own-action`).

use std::collections::BTreeMap;

use anyhow::Result;

use crate::own_steps::{self, Carry, Layout, OwnLine, Reading};

/// Where the workflows live in a repository.
pub const DIR: &str = ".github/workflows";

/// The pool's workflow, which a dispatch names.
pub const SLUICE: &str = "sluice.yml";

/// The pull requests' workflow.
pub const SLUICE_PR: &str = "sluice-pr.yml";

const SLUICE_TEMPLATE: &str = include_str!("workflows/sluice.yml");
const SLUICE_PR_TEMPLATE: &str = include_str!("workflows/sluice-pr.yml");

/// The line of `sluice-pr.yml`'s template that stands for the pool's
/// runners, one entry per system.
const RUNNERS_LINE: &str =
    "        include: [{system: linux-x64, runner: ubuntu-24.04}] # the pool's runners";

/// The lines that open and close a run job's room for the repository's
/// own steps.
pub const ROOM_OPEN: &str = "# sluice: your own steps, after the checks, in $SLUICE_CHECKOUT";
pub const ROOM_CLOSE: &str = "# sluice: end of your own steps";

/// The run job, whose room holds the repository's own steps.
const CHECKS: &str = "checks";

/// The job a workflow's line at `at` is in: the nearest job's line above
/// it, a key of `jobs:`. A job named `run`, the run job as an earlier
/// sluice named it, is read as `checks`, so its own steps and its
/// `packages: write` are carried into the job that runs the checks now.
fn job_of(lines: &[&str], at: usize) -> String {
    let name = lines[..at]
        .iter()
        .rev()
        .find_map(|l| {
            let name = l.strip_prefix("  ")?.trim_end().strip_suffix(':')?;
            (!name.starts_with([' ', '#']) && !name.contains(' ')).then(|| name.to_string())
        })
        .unwrap_or_default();
    match name.as_str() {
        "run" => CHECKS.to_string(),
        _ => name,
    }
}

/// The steps of the job `job`, which its room's entries join.
fn steps_of(job: &str) -> Vec<own_steps::Seg> {
    own_steps::keys(&["jobs", job, "steps"])
}

/// What a workflow's rooms are, and its run job's `packages: write`, the
/// line the repository may add directly after `contents: read` in the run
/// job's `permissions` for a store on GitHub's registry, and no other, since
/// the run job holds no key
/// (`a-launched-run-runs-in-one-job-and-is-signed-in-another`).
fn layout() -> Layout<'static> {
    Layout {
        open: ROOM_OPEN,
        close: ROOM_CLOSE,
        key: &job_of,
        list: &steps_of,
        own_line: Some(OwnLine {
            line: "packages: write",
            after: "contents: read",
            key: CHECKS,
            at: own_steps::keys(&["jobs", CHECKS, "permissions"]),
        }),
    }
}

/// `had`, a workflow, read against `wants`, what this sluice writes it
/// as: as sluice writes it, with or without the repository's own steps;
/// differing; or the repository's own steps leaving the run job's.
pub fn read(had: &str, wants: &str) -> Result<Reading> {
    own_steps::read(had, wants, &layout())
}

/// What a workflow as sluice writes it holds of the repository's own, as
/// said after "as sluice writes it" or "written".
pub fn holds(reading: &Reading) -> &'static str {
    match reading {
        Reading::AsWritten { rooms, own_line } => match (rooms.is_empty(), *own_line) {
            (true, false) => "",
            (false, false) => ", with the repository's own steps",
            (true, true) => ", with the run job's packages: write",
            (false, true) => ", with the repository's own steps and the run job's packages: write",
        },
        _ => "",
    }
}

/// `wants` with the repository's own steps in `had` carried into its run
/// job's room, by the job, and its run job's `packages: write`.
pub fn carry(had: &str, wants: &str) -> Result<Carry> {
    own_steps::carry(had, wants, &layout())
}

/// `sluice.yml` as this sluice writes it.
pub fn sluice() -> String {
    SLUICE_TEMPLATE.to_string()
}

/// `sluice-pr.yml` as this sluice writes it, one `checks` job for each of
/// the pool's `runners`, by the system it names.
pub fn sluice_pr(runners: &BTreeMap<String, String>) -> String {
    let entries: Vec<String> = runners
        .iter()
        .map(|(system, runner)| format!("{{system: {system}, runner: {runner}}}"))
        .collect();
    let line = format!(
        "        include: [{}] # the pool's runners",
        entries.join(", ")
    );
    SLUICE_PR_TEMPLATE.replace(RUNNERS_LINE, &line)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each top-level job of a workflow's `jobs:`, by its name: its lines.
    fn jobs(workflow: &str) -> BTreeMap<String, String> {
        let mut jobs = BTreeMap::new();
        let Some((_, body)) = workflow.split_once("\njobs:\n") else {
            return jobs;
        };
        let mut name = None;
        let mut lines = String::new();
        for line in body.lines() {
            match line.strip_prefix("  ").filter(|l| !l.starts_with(' ')) {
                Some(head) if head.ends_with(':') => {
                    if let Some(n) = name.take() {
                        jobs.insert(n, std::mem::take(&mut lines));
                    }
                    name = Some(head.trim_end_matches(':').to_string());
                }
                _ => {
                    lines.push_str(line);
                    lines.push('\n');
                }
            }
        }
        if let Some(n) = name {
            jobs.insert(n, lines);
        }
        jobs
    }

    /// The steps of a job's lines: each line from a `- ` at the steps'
    /// indentation to the next.
    fn steps(job: &str) -> Vec<String> {
        let mut steps: Vec<String> = Vec::new();
        let mut within = false;
        for line in job.lines() {
            if line == "    steps:" {
                within = true;
                continue;
            }
            if !within || line.trim_start().starts_with('#') {
                continue;
            }
            if line.starts_with("      - ") {
                steps.push(String::new());
            }
            if let Some(step) = steps.last_mut() {
                step.push_str(line.trim());
                step.push('\n');
            }
        }
        steps
    }

    fn runners() -> BTreeMap<String, String> {
        BTreeMap::from([
            ("linux-x64".to_string(), "ubuntu-24.04".to_string()),
            ("linux-arm64".to_string(), "ubuntu-24.04-arm".to_string()),
        ])
    }

    /// Each job of both workflows is one step of sluice's own action: the
    /// `checks` job of `sluice.yml` runs on a dispatch alone, on the runner
    /// it names, `boomdrivedev/sluice-action@v1` then its room; the `sign`
    /// job needs it and runs unless the workflow run is cancelled, on a
    /// dispatch and on the end of a `sluice-pr` run,
    /// `boomdrivedev/sluice-action/sign@v1`; `sluice-pr.yml`'s `checks` job
    /// runs once for each of the pool's runners, the action naming its
    /// system. Neither workflow installs anything, runs a command of
    /// sluice's, or names a version of sluice's
    /// (`a-tool-runs-in-a-workflow-only-as-one-step-of-its-own-action`,
    /// `sluice-runs-in-a-workflow-by-its-own-action`).
    #[test]
    fn each_job_is_one_step_of_sluices_action() {
        let w = sluice();
        assert!(w.contains("workflows: [sluice-pr]"), "{w}");
        let j = jobs(&w);
        assert_eq!(
            j.keys().map(String::as_str).collect::<Vec<_>>(),
            ["checks", "sign"],
            "{w}"
        );
        let checks = &j["checks"];
        for needed in [
            "    if: github.event_name == 'workflow_dispatch'\n",
            "    runs-on: ${{ inputs.runner }}\n",
        ] {
            assert!(checks.contains(needed), "checks lacks {needed}: {checks}");
        }
        assert_eq!(
            steps(checks),
            ["- uses: boomdrivedev/sluice-action@v1\nid: sluice\n"],
            "{checks}"
        );
        let sign = &j["sign"];
        for needed in ["    needs: checks\n", "    if: ${{ !cancelled() }}\n"] {
            assert!(sign.contains(needed), "sign lacks {needed}: {sign}");
        }
        assert_eq!(
            steps(sign),
            ["- uses: boomdrivedev/sluice-action/sign@v1\n"],
            "{sign}"
        );

        let pr = sluice_pr(&runners());
        assert!(pr.contains("on: pull_request"), "{pr}");
        assert!(
            pr.contains(
                "        include: [{system: linux-arm64, runner: ubuntu-24.04-arm}, \
                 {system: linux-x64, runner: ubuntu-24.04}] # the pool's runners\n"
            ),
            "{pr}"
        );
        let j = jobs(&pr);
        assert_eq!(j.keys().map(String::as_str).collect::<Vec<_>>(), ["checks"]);
        let checks = &j["checks"];
        assert!(
            checks.contains("    runs-on: ${{ matrix.runner }}\n"),
            "{checks}"
        );
        assert_eq!(
            steps(checks),
            ["- uses: boomdrivedev/sluice-action@v1\nid: sluice\nwith:\nsystem: ${{ matrix.system }}\n"],
            "{checks}"
        );

        for (name, w) in [("sluice.yml", &w), ("sluice-pr.yml", &pr)] {
            for line in w.lines() {
                let l = line.to_lowercase();
                for named in [
                    "nix",
                    "curl",
                    "sluice job",
                    "actions/checkout",
                    "actions/attest",
                    "environment:",
                    "version",
                ] {
                    assert!(!l.contains(named), "{name} names {named}: {line}");
                }
            }
            // Its header says what it does, and names no version.
            let header: Vec<&str> = w.lines().take_while(|l| l.starts_with('#')).collect();
            assert!(
                header[0].starts_with("# Written by `sluice init actions`: "),
                "{name}: {header:?}"
            );
            assert!(
                !header.iter().any(|l| l.bytes().any(|b| b.is_ascii_digit())),
                "{name}'s header names a version: {header:?}"
            );
        }
    }

    /// The `checks` job runs the claimed run on the runner its system
    /// names, reading the repository alone: no environment, no identity
    /// token, no attestation and no secret; the `sign` job follows it
    /// whatever it came to, with the identity token and attestations, and
    /// no environment and no secret, since it signs with the workflow's own
    /// identity and writes nothing
    /// (`a-launched-run-runs-in-one-job-and-is-signed-in-another`). The pull
    /// requests' workflow runs a `checks` job per runner with neither.
    #[test]
    fn the_run_job_holds_no_identity_and_the_sign_job_runs_no_check() {
        let w = sluice();
        assert!(w.contains("run-name: sluice ${{ inputs.claim"), "{w}");
        for input in ["claim:", "branch:", "combination:", "system:", "runner:"] {
            assert!(w.contains(&format!("      {input}")), "input {input}");
        }
        let pr = sluice_pr(&runners());
        for (name, w) in [("sluice.yml", &w), ("sluice-pr.yml", &pr)] {
            let checks = &jobs(w)["checks"];
            assert!(
                checks.contains("    permissions:\n      contents: read\n    steps:\n"),
                "{name}'s checks job holds contents: read alone: {checks}"
            );
            for held in ["environment:", "id-token", "attestations", "secrets."] {
                assert!(
                    !checks.contains(held),
                    "{name}'s checks job holds {held}: {checks}"
                );
            }
        }
        let sign = &jobs(&w)["sign"];
        assert!(
            sign.contains(
                "    permissions:\n      contents: read\n      actions: read\n      \
                 id-token: write\n      attestations: write\n    steps:\n"
            ),
            "the sign job holds its four permissions alone: {sign}"
        );
        for held in ["environment:", "secrets.", "vars."] {
            assert!(!sign.contains(held), "the sign job holds {held}: {sign}");
        }
        assert!(
            !sign.contains("sluice-action@"),
            "the sign job runs no check: {sign}"
        );
    }

    /// Each `checks` job, `sluice.yml`'s and `sluice-pr.yml`'s, leaves its
    /// room after its one step, sluice's action, whose post step frees the
    /// checkout after every other step of the job: the two `# sluice:`
    /// lines with nothing between, at the steps' indentation, as the job's
    /// last lines (`a-pools-job-releases-its-checkout-before-it-ends`).
    #[test]
    fn each_run_job_leaves_room_for_the_repositorys_own_steps() {
        for (name, w) in [
            ("sluice.yml", sluice()),
            ("sluice-pr.yml", sluice_pr(&runners())),
        ] {
            let checks = &jobs(&w)["checks"];
            let lines: Vec<&str> = checks.lines().collect();
            let n = lines.len();
            assert_eq!(
                lines[n - 2..],
                [
                    "      # sluice: your own steps, after the checks, in $SLUICE_CHECKOUT",
                    "      # sluice: end of your own steps",
                ],
                "{name}'s checks job ends with its room: {checks}"
            );
            let step = lines
                .iter()
                .position(|l| l.starts_with("      - "))
                .unwrap_or_else(|| panic!("{name}: no step: {checks}"));
            assert_eq!(
                lines[step], "      - uses: boomdrivedev/sluice-action@v1",
                "{name}"
            );
            assert!(
                lines[step + 1..n - 2]
                    .iter()
                    .all(|l| l.starts_with("        ")),
                "{name}: the room follows the action's one step: {checks}"
            );
        }
    }
}
