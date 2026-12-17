//! The workflows `sluice init actions` writes: `sluice.yml`, a pool's run in
//! two jobs, a run job on the runner its system names that holds no key, no
//! identity token and no secret, and a sign job that runs none of the
//! combination's code, signs the keys its tree bears out with the job's own
//! identity and records the run's end
//! (`a-launched-run-runs-in-one-job-and-is-signed-in-another`); and
//! `sluice-pr.yml`, a pull request's head run on each system the pool's
//! runners name. Each is rendered with the release that writes it, which its
//! jobs install. `sluice.yml`'s template is the one place that names its run
//! job, the job that holds the room for the repository's own steps, and its
//! sign job, the job that needs the run job: [`run_job`] and [`sign_job`]
//! read those names from it.

use std::collections::BTreeMap;
use std::sync::OnceLock;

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

/// The line of `sluice.yml`'s template that stands for the pool's systems,
/// whose head runs its `sign-head` job signs one each.
const SYSTEMS_LINE: &str = "        system: [linux-x64] # the pool's systems";

/// The line of each template, in its run job after Nix's install and
/// before `sluice job run`, that stands for the steps that equip the
/// policy's toolchain: [`TOOLCHAIN_STEPS`] where the toolchain runs devenv,
/// and nothing otherwise.
const TOOLCHAIN_LINE: &str = "      # the policy's toolchain's steps\n";

/// The step that installs devenv, as sluice's own workflows install it,
/// where the policy's toolchain runs it; Nix is installed before it, and
/// the toolchain's own step, `devenv print-dev-env`, runs in `sluice job
/// run` as on any host (`every-working-copy-is-equipped-by-one-sequence`).
const TOOLCHAIN_STEPS: &str =
    "      - name: Install devenv, which the policy's toolchain runs\n        \
                               run: nix profile add nixpkgs#devenv\n";

/// The program the policy's `[tests] toolchain` runs, by its command's
/// file name, so `devenv` and `/run/current-system/sw/bin/devenv` are one;
/// `None` where the policy names no toolchain.
pub fn toolchain_program(toolchain: Option<&[String]>) -> Option<&str> {
    let command = toolchain?.first()?;
    Some(command.rsplit('/').next().unwrap_or(command))
}

/// The toolchain a policy's `[tests]` names, its command first; `None`
/// where it names none, or names it as no list, which the check profile
/// refuses as it reads the policy for a run.
pub fn toolchain_of(tests: &sluice_seams::Settings) -> Option<&[String]> {
    match tests.get("toolchain") {
        Some(sluice_seams::Setting::List(argv)) if !argv.is_empty() => Some(argv),
        _ => None,
    }
}

/// What stands at a template's [`TOOLCHAIN_LINE`] for `toolchain`.
fn toolchain_steps(toolchain: Option<&[String]>) -> &'static str {
    match toolchain_program(toolchain) {
        Some("devenv") => TOOLCHAIN_STEPS,
        _ => "",
    }
}

/// The lines that open and close a run job's room for the repository's
/// own steps.
pub const ROOM_OPEN: &str = "# sluice: your own steps, after the checks, in $SLUICE_CHECKOUT";
pub const ROOM_CLOSE: &str = "# sluice: end of your own steps";

/// The job a workflow's line at `at` is in: the nearest job's line above
/// it, a key of `jobs:`.
fn job_of(lines: &[&str], at: usize) -> String {
    lines[..at]
        .iter()
        .rev()
        .find_map(|l| {
            let name = l.strip_prefix("  ")?.trim_end().strip_suffix(':')?;
            (!name.starts_with([' ', '#']) && !name.contains(' ')).then(|| name.to_string())
        })
        .unwrap_or_default()
}

/// The names `workflow`'s text gives its run job, the job whose steps hold
/// the room for the repository's own steps, at the room's opening line,
/// and its sign job, the job whose line reads `needs: <run job>`; none
/// where it lacks either.
fn run_and_sign_jobs(workflow: &str) -> Option<(String, String)> {
    let lines: Vec<&str> = workflow.lines().collect();
    let room = lines.iter().position(|l| l.trim() == ROOM_OPEN)?;
    let run = job_of(&lines, room);
    let needs = format!("needs: {run}");
    let at = lines.iter().position(|l| l.trim() == needs)?;
    let sign = job_of(&lines, at);
    (!run.is_empty() && !sign.is_empty()).then_some((run, sign))
}

/// The run job's and the sign job's names in `sluice.yml`'s template, read
/// once for the process's life: the template is the one place that names
/// them.
fn template_jobs() -> &'static (String, String) {
    static JOBS: OnceLock<(String, String)> = OnceLock::new();
    JOBS.get_or_init(|| {
        run_and_sign_jobs(SLUICE_TEMPLATE)
            .expect("sluice.yml's template names its run job and its sign job")
    })
}

/// The name `sluice.yml`'s template gives its run job, the job that holds
/// the room for the repository's own steps and no identity.
pub fn run_job() -> &'static str {
    &template_jobs().0
}

/// The name `sluice.yml`'s template gives its sign job, the job that needs
/// the run job, signs its keys and records the run's end.
pub fn sign_job() -> &'static str {
    &template_jobs().1
}

/// The steps of the job `job`, which its room's entries join.
fn steps_of(job: &str) -> Vec<own_steps::Seg> {
    own_steps::keys(&["jobs", job, "steps"])
}

/// What a workflow's rooms are, and its run job's `packages: write`, the
/// line the repository may add directly after `contents: read` in the run
/// job's `permissions` for a store on GitHub's registry, and no other, since
/// the run job holds no key
/// (`a-launched-run-runs-in-one-job-and-is-signed-in-another`). The run job
/// is the job that holds the room for the repository's own steps, under the
/// name the template gives it, [`run_job`].
fn layout() -> Layout<'static> {
    let run = run_job();
    Layout {
        open: ROOM_OPEN,
        close: ROOM_CLOSE,
        key: &job_of,
        list: &steps_of,
        own_line: Some(OwnLine {
            line: "packages: write",
            after: "contents: read",
            key: run,
            at: own_steps::keys(&["jobs", run, "permissions"]),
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

/// `sluice.yml` as sluice `version` writes it, its `sign-head` job signing
/// a pull request's head run on each system of the pool's `runners`, its
/// run job equipping the policy's `toolchain`, its `[tests] toolchain`.
pub fn sluice(
    version: &str,
    runners: &BTreeMap<String, String>,
    toolchain: Option<&[String]>,
) -> String {
    let systems: Vec<&str> = runners.keys().map(String::as_str).collect();
    let line = format!(
        "        system: [{}] # the pool's systems",
        systems.join(", ")
    );
    SLUICE_TEMPLATE
        .replace(SYSTEMS_LINE, &line)
        .replace(TOOLCHAIN_LINE, toolchain_steps(toolchain))
        .replace("{{version}}", version)
}

/// `sluice-pr.yml` as sluice `version` writes it, one run job for each of
/// the pool's `runners`, by the system it names, each equipping the
/// policy's `toolchain`, its `[tests] toolchain`.
pub fn sluice_pr(
    version: &str,
    runners: &BTreeMap<String, String>,
    toolchain: Option<&[String]>,
) -> String {
    let entries: Vec<String> = runners
        .iter()
        .map(|(system, runner)| format!("{{system: {system}, runner: {runner}}}"))
        .collect();
    let line = format!(
        "        include: [{}] # the pool's runners",
        entries.join(", ")
    );
    SLUICE_PR_TEMPLATE
        .replace(RUNNERS_LINE, &line)
        .replace(TOOLCHAIN_LINE, toolchain_steps(toolchain))
        .replace("{{version}}", version)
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

    /// The run job runs the claimed run on the runner its system names,
    /// reading the repository alone: no environment, no identity token, no
    /// attestation and no secret; the sign job follows it whatever it came
    /// to, in the `sluice` environment, with the identity token and
    /// attestations, signing with a pinned `actions/attest` and running none
    /// of the combination's checks
    /// (`a-launched-run-runs-in-one-job-and-is-signed-in-another`). The pull
    /// requests' workflow runs a job per runner with neither, and both are
    /// rendered with the release that writes them.
    #[test]
    fn the_run_job_holds_no_identity_and_the_sign_job_runs_no_check() {
        let runners = BTreeMap::from([
            ("linux-x64".to_string(), "ubuntu-24.04".to_string()),
            ("macos-arm64".to_string(), "macos-15".to_string()),
        ]);
        let w = sluice("1.2.3", &runners, None);
        assert!(w.contains("run-name: sluice ${{ inputs.claim"), "{w}");
        for input in ["claim:", "branch:", "combination:", "system:", "runner:"] {
            assert!(w.contains(&format!("      {input}")), "input {input}");
        }
        assert!(w.contains("workflows: [sluice-pr]"));
        assert!(!w.contains("{{version}}"));
        assert!(w.contains("SLUICE_VERSION: \"1.2.3\""));
        let j = jobs(&w);
        let run = &j["run"];
        assert!(run.contains("runs-on: ${{ inputs.runner }}"), "{run}");
        assert!(run.contains("contents: read"));
        for held in ["environment:", "id-token", "attestations", "secrets."] {
            assert!(!run.contains(held), "the run job holds {held}: {run}");
        }
        assert!(run.contains("sluice job run --claim"));
        let sign = &j["sign"];
        for needed in [
            "needs: run",
            "if: ${{ !cancelled() && github.event_name == 'workflow_dispatch' }}",
            "environment: sluice",
            "id-token: write",
            "attestations: write",
            "actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6",
            "sluice job sign",
            "sluice job record",
        ] {
            assert!(sign.contains(needed), "the sign job lacks {needed}: {sign}");
        }
        assert!(!sign.contains("sluice job run"), "{sign}");
        // A pull request's head run is signed on each of the pool's
        // systems, as the sign job signs a claimed run.
        let head = &j["sign-head"];
        for needed in [
            "if: github.event_name == 'workflow_run'",
            "system: [linux-x64, macos-arm64]",
            "environment: sluice",
            "id-token: write",
            "sluice job sign --head",
            "sluice job record --head",
        ] {
            assert!(head.contains(needed), "sign-head lacks {needed}: {head}");
        }
        assert!(!head.contains("sluice job run"), "{head}");
        for line in w.lines().filter(|l| l.contains("uses: ")) {
            let at = line.split('@').nth(1).unwrap_or_default();
            assert!(
                at.len() >= 40 && at[..40].bytes().all(|b| b.is_ascii_hexdigit()),
                "pinned by commit: {line}"
            );
        }

        let pr = sluice_pr("1.2.3", &runners, None);
        assert!(pr.contains(
            "include: [{system: linux-x64, runner: ubuntu-24.04}, {system: macos-arm64, runner: macos-15}]"
        ));
        assert!(pr.contains("on: pull_request"));
        let run = &jobs(&pr)["run"];
        for held in ["environment:", "id-token", "attestations", "secrets."] {
            assert!(!run.contains(held), "the head's run job holds {held}");
        }
        assert!(run.contains("sluice job run --head"));
    }

    /// Each run job, `sluice.yml`'s and `sluice-pr.yml`'s, installs devenv
    /// after Nix and before `sluice job run` where the policy's toolchain's
    /// command is devenv, by its file name, and installs nothing more for
    /// no toolchain, nix's, or another program's; no sign job installs it,
    /// and no rendering keeps the template's line that stands for it
    /// (`every-working-copy-is-equipped-by-one-sequence@690712ac387f`).
    #[test]
    fn a_run_job_installs_devenv_where_the_toolchain_runs_it() {
        let runners = BTreeMap::from([("linux-x64".to_string(), "ubuntu-24.04".to_string())]);
        let argv = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        let devenv = argv(&["devenv", "print-dev-env"]);
        let devenv_path = argv(&["/run/current-system/sw/bin/devenv", "print-dev-env"]);
        let nix = argv(&["nix", "print-dev-env"]);
        let mise = argv(&["mise", "env"]);
        let install = "      - name: Install devenv, which the policy's toolchain runs\n        \
                       run: nix profile add nixpkgs#devenv\n";
        for (toolchain, installs) in [
            (Some(&devenv), true),
            (Some(&devenv_path), true),
            (None, false),
            (Some(&nix), false),
            (Some(&mise), false),
        ] {
            let toolchain = toolchain.map(Vec::as_slice);
            for (name, w) in [
                ("sluice.yml", sluice("1.2.3", &runners, toolchain)),
                ("sluice-pr.yml", sluice_pr("1.2.3", &runners, toolchain)),
            ] {
                assert!(
                    !w.contains("the policy's toolchain's steps"),
                    "{name}: the template's line is kept: {w}"
                );
                assert_eq!(
                    w.matches("nixpkgs#devenv").count(),
                    usize::from(installs),
                    "{name} for {toolchain:?}: {w}"
                );
                let run = &jobs(&w)["run"];
                if installs {
                    let nix_at = run.find("cachix/install-nix-action@").unwrap();
                    let at = run.find(install).unwrap_or_else(|| panic!("{name}: {run}"));
                    let job_run = run.find("run: sluice job run ").unwrap();
                    assert!(nix_at < at && at < job_run, "{name}: in order: {run}");
                }
                for (job, lines) in jobs(&w) {
                    if job != "run" {
                        assert!(!lines.contains("devenv"), "{name}: {job} installs it");
                    }
                }
            }
        }
        let tests = sluice_seams::Settings::from([(
            "toolchain".to_string(),
            sluice_seams::Setting::List(devenv.clone()),
        )]);
        assert_eq!(toolchain_of(&tests), Some(&devenv[..]));
        assert_eq!(toolchain_of(&sluice_seams::Settings::new()), None);
        assert_eq!(toolchain_program(Some(&devenv_path)), Some("devenv"));
    }

    /// No step sluice writes in a run job restores a cache an earlier run
    /// saved or saves one a later run restores: none uses `actions/cache`,
    /// a binary cache's action or a setup action's cache, for any
    /// toolchain, so no check writes into another run
    /// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@03356528fbc2`).
    #[test]
    fn a_run_job_keeps_no_cache() {
        let runners = BTreeMap::from([("linux-x64".to_string(), "ubuntu-24.04".to_string())]);
        let devenv = ["devenv".to_string(), "print-dev-env".to_string()];
        for toolchain in [None, Some(&devenv[..])] {
            for (name, w) in [
                ("sluice.yml", sluice("1.2.3", &runners, toolchain)),
                ("sluice-pr.yml", sluice_pr("1.2.3", &runners, toolchain)),
            ] {
                let run = &jobs(&w)["run"];
                for line in run.lines() {
                    let line = line.trim_start().trim_start_matches("- ");
                    if let Some(action) = line.strip_prefix("uses: ") {
                        assert!(
                            !action.starts_with("actions/cache")
                                && !action.starts_with("cachix/cachix-action"),
                            "{name}: the run job uses {action}"
                        );
                    }
                    let key = line.split(':').next().unwrap_or_default();
                    assert!(
                        !key.contains("cache") || key.starts_with('#'),
                        "{name}: the run job's {line}"
                    );
                }
            }
        }
    }

    /// Each run job, `sluice.yml`'s and `sluice-pr.yml`'s, passes
    /// `--own-machine` to `sluice job run` from a variable that holds it
    /// only where the runner is one GitHub hosts, which GitHub makes for the
    /// one job, and holds nothing on a self-hosted runner, which may outlive
    /// its run; no other step and no sign job names it
    /// (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@03356528fbc2`).
    #[test]
    fn each_run_job_runs_on_its_own_machine_only_on_githubs_runners() {
        let runners = BTreeMap::from([("linux-x64".to_string(), "ubuntu-24.04".to_string())]);
        for (name, w) in [
            ("sluice.yml", sluice("1.2.3", &runners, None)),
            ("sluice-pr.yml", sluice_pr("1.2.3", &runners, None)),
        ] {
            let j = jobs(&w);
            let run = &j["run"];
            let lines: Vec<&str> = run.lines().collect();
            let job_run = lines
                .iter()
                .position(|l| l.contains("run: sluice job run "))
                .unwrap_or_else(|| panic!("{name}: no sluice job run: {run}"));
            assert!(
                lines[job_run].ends_with(" ${OWN_MACHINE:+\"$OWN_MACHINE\"}"),
                "{name}: sluice job run passes the variable, and nothing where it is empty: {}",
                lines[job_run]
            );
            let step_end = lines[job_run + 1..]
                .iter()
                .position(|l| l.starts_with("      - ") || l.starts_with("      # sluice:"))
                .map_or(lines.len(), |n| job_run + 1 + n);
            let set: Vec<&str> = lines[job_run..step_end]
                .iter()
                .filter(|l| l.trim_start().starts_with("OWN_MACHINE:"))
                .copied()
                .collect();
            assert_eq!(
                set,
                ["          OWN_MACHINE: ${{ runner.environment == 'github-hosted' && '--own-machine' || '' }}"],
                "{name}: the variable is set in the step's env from the runner's environment"
            );
            let named: Vec<&str> = w.lines().filter(|l| l.contains("own-machine")).collect();
            assert_eq!(named, set, "{name}: --own-machine is named there alone");
            for (job, lines) in &j {
                if job != "run" {
                    assert!(!lines.contains("OWN_MACHINE"), "{name}: {job} names it");
                }
            }
        }
    }

    /// Each run job, `sluice.yml`'s and `sluice-pr.yml`'s, runs `sluice job
    /// run` naming its checkout, then names it as `SLUICE_CHECKOUT` unless
    /// cancelled, then leaves its room, the two `# sluice:` lines with
    /// nothing between, at the steps' indentation, then releases the
    /// checkout and uploads the hand-over, each whatever came before
    /// (`a-pools-job-releases-its-checkout-before-it-ends`).
    #[test]
    fn each_run_job_leaves_room_for_the_repositorys_own_steps() {
        let runners = BTreeMap::from([("linux-x64".to_string(), "ubuntu-24.04".to_string())]);
        for (name, w) in [
            ("sluice.yml", sluice("1.2.3", &runners, None)),
            ("sluice-pr.yml", sluice_pr("1.2.3", &runners, None)),
        ] {
            let run = &jobs(&w)["run"];
            let lines: Vec<&str> = run.lines().collect();
            let at = |what: &dyn Fn(&str) -> bool, said: &str| {
                lines
                    .iter()
                    .position(|l| what(l))
                    .unwrap_or_else(|| panic!("{name}'s run job has no {said}: {run}"))
            };
            let job_run = at(
                &|l| {
                    l.contains("sluice job run")
                        && l.contains("--checkout \"$RUNNER_TEMP/sluice-checkout\"")
                },
                "sluice job run --checkout",
            );
            let named = at(
                &|l| l.contains("echo \"SLUICE_CHECKOUT="),
                "step naming SLUICE_CHECKOUT",
            );
            let step = lines[..named]
                .iter()
                .rposition(|l| l.starts_with("      - "))
                .unwrap_or_else(|| panic!("{name}: no step names SLUICE_CHECKOUT: {run}"));
            assert!(
                lines[step..named]
                    .iter()
                    .any(|l| l.trim() == "if: ${{ !cancelled() }}"),
                "{name}: SLUICE_CHECKOUT is named unless cancelled: {run}"
            );
            let open = at(
                &|l| l == "      # sluice: your own steps, after the checks, in $SLUICE_CHECKOUT",
                "room's opening line",
            );
            assert_eq!(
                lines[open + 1],
                "      # sluice: end of your own steps",
                "{name}: nothing between the room's lines"
            );
            let release = at(
                &|l| {
                    l.contains("sluice job release --checkout \"$RUNNER_TEMP/sluice-checkout\"")
                        && l.contains("--out \"$RUNNER_TEMP/sluice-run\"")
                },
                "sluice job release",
            );
            assert_eq!(
                lines[release - 1].trim(),
                "if: always()",
                "{name}: the release runs whatever came before"
            );
            let upload = at(&|l| l.contains("actions/upload-artifact@"), "upload");
            assert_eq!(lines[upload + 1].trim(), "if: always()", "{name}");
            assert!(
                job_run < named && named < open && open < release && release < upload,
                "{name}: in order: {run}"
            );
            assert!(
                run.contains("    permissions:\n      contents: read\n    steps:"),
                "{name}"
            );
        }
    }

    /// The run job is the job that holds the room for the repository's own
    /// steps, and the sign job the job that needs it, by the names the
    /// template gives them: `run` and `sign` in the template sluice
    /// carries, `checks` and `sign` in one whose run job is named `checks`.
    #[test]
    fn the_run_and_sign_jobs_are_named_by_the_template() {
        assert_eq!((run_job(), sign_job()), ("run", "sign"));
        let checks = SLUICE_TEMPLATE
            .replacen("\n  run:\n", "\n  checks:\n", 1)
            .replacen("\n    needs: run\n", "\n    needs: checks\n", 1);
        assert!(
            checks.contains("\n  checks:\n") && checks.contains("\n    needs: checks\n"),
            "the copy names its run job checks: {checks}"
        );
        assert_eq!(
            run_and_sign_jobs(&checks),
            Some(("checks".to_string(), "sign".to_string()))
        );
    }

    /// Each step of a workflow that installs sluice: its lines, from its
    /// `- name: Install sluice` to the next step.
    fn install_steps(workflow: &str) -> Vec<String> {
        let mut steps = Vec::new();
        let mut step: Option<String> = None;
        for line in workflow.lines() {
            if line.trim_start().starts_with("- ") {
                steps.extend(step.take());
                if line.trim() == "- name: Install sluice" {
                    step = Some(String::new());
                }
            }
            if let Some(s) = step.as_mut() {
                s.push_str(line);
                s.push('\n');
            }
        }
        steps.extend(step);
        steps
    }

    /// Each step that installs sluice, in `sluice.yml`'s three jobs and
    /// `sluice-pr.yml`'s one, writes the version it downloaded,
    /// `$SLUICE_VERSION`, to `sluice.version` beside the binaries once it
    /// has unpacked them, so the pool's sluice reads the version that its
    /// workflow pins
    /// (`a-tool-reads-its-version-from-the-package-that-installed-it`).
    #[test]
    fn each_install_writes_the_version_it_downloaded_beside_sluice() {
        let runners = BTreeMap::from([("linux-x64".to_string(), "ubuntu-24.04".to_string())]);
        for (name, w, count) in [
            ("sluice.yml", sluice("1.2.3", &runners, None), 3),
            ("sluice-pr.yml", sluice_pr("1.2.3", &runners, None), 1),
        ] {
            let steps = install_steps(&w);
            assert_eq!(steps.len(), count, "{name}'s steps that install sluice");
            for step in steps {
                let lines: Vec<&str> = step.lines().map(str::trim).collect();
                let at = |what: &str| {
                    lines
                        .iter()
                        .position(|l| *l == what)
                        .unwrap_or_else(|| panic!("{name}: no {what}: {step}"))
                };
                let unpacked = at("| tar -xz -C \"$RUNNER_TEMP/bin\"");
                let written =
                    at("printf '%s\\n' \"$SLUICE_VERSION\" > \"$RUNNER_TEMP/bin/sluice.version\"");
                assert!(
                    unpacked < written,
                    "{name}: written before unpacked: {step}"
                );
                assert!(step.contains("SLUICE_VERSION: \"1.2.3\""), "{step}");
            }
        }
    }
}
