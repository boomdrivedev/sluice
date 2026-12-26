//! The workflows `sluice init actions` writes: `sluice.yml`, a pool's run in
//! two jobs, a run job on the runner its system names that holds no key, no
//! identity token and no permission that writes, and a sign job that runs
//! none of the combination's code and signs the keys its tree bears out with
//! the job's own identity
//! (`a-launched-run-runs-in-one-job-and-is-signed-in-another@021fb0b865e3`);
//! and `sluice-pr.yml`, a pull request's head run on each system the pool's
//! runners name, which nobody signs
//! (`a-pull-requests-head-run-counts-for-no-merge@44a73a522223`). Each job
//! is one step of sluice's own action, which names
//! the release of sluice it installs, so neither workflow names a version
//! (`a-tool-runs-in-a-workflow-only-as-one-step-of-its-own-action`,
//! `sluice-runs-in-a-workflow-by-its-own-action`). `sluice.yml`'s template
//! is the one place that names its run job, the job that holds the room for
//! the repository's own steps, and its sign job, the job that needs the run
//! job: [`run_job`] and [`sign_job`] read those names from it.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use anyhow::{bail, Context, Result};
use sluice_core::policy::POLICY_PATH;

use yaml_rust2::{Yaml, YamlLoader};

use crate::own_steps::{self, Carry, Layout, Leaves, Reading};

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

/// The job a workflow's line at `at` is in, by the name the workflow gives
/// it: the nearest job's line above it, a key of `jobs:`.
fn job_at(lines: &[&str], at: usize) -> String {
    lines[..at]
        .iter()
        .rev()
        .find_map(|l| {
            let name = l.strip_prefix("  ")?.trim_end().strip_suffix(':')?;
            (!name.starts_with([' ', '#']) && !name.contains(' ')).then(|| name.to_string())
        })
        .unwrap_or_default()
}

/// The job a workflow's line at `at` is in, as its rooms are carried: the
/// job [`job_at`] names, except that a job named `run`, the run job as an
/// earlier sluice named it, is read as the template's run job, [`run_job`],
/// so its own steps are carried into the job that runs the checks now.
fn job_of(lines: &[&str], at: usize) -> String {
    let name = job_at(lines, at);
    match name.as_str() {
        "run" => run_job().to_string(),
        _ => name,
    }
}

/// The names `workflow`'s text gives its run job, the job whose steps hold
/// the room for the repository's own steps, at the room's opening line,
/// and its sign job, the job whose line reads `needs: <run job>`; none
/// where it lacks either.
fn run_and_sign_jobs(workflow: &str) -> Option<(String, String)> {
    let lines: Vec<&str> = workflow.lines().collect();
    let room = lines.iter().position(|l| l.trim() == ROOM_OPEN)?;
    let run = job_at(&lines, room);
    let needs = format!("needs: {run}");
    let at = lines.iter().position(|l| l.trim() == needs)?;
    let sign = job_at(&lines, at);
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
/// the run job, signs its keys and leaves the signed result with the workflow run.
pub fn sign_job() -> &'static str {
    &template_jobs().1
}

/// The steps of the job `job`, which its room's entries join.
fn steps_of(job: &str) -> Vec<own_steps::Seg> {
    own_steps::keys(&["jobs", job, "steps"])
}

/// What a workflow's rooms are: one in its run job, by the name the template
/// gives it, [`run_job`]. Nothing else of the workflow is the repository's.
/// So the run job asks for no permission that sluice does not write, since
/// it runs the combination's code
/// (`a-launched-run-runs-in-one-job-and-is-signed-in-another@021fb0b865e3`).
fn layout() -> Layout<'static> {
    layout_of(&job_of)
}

/// The [`layout`] of a workflow, each of its lines in the job `key` names.
fn layout_of(key: &dyn Fn(&[&str], usize) -> String) -> Layout<'_> {
    Layout {
        open: ROOM_OPEN,
        close: ROOM_CLOSE,
        key,
        list: &steps_of,
    }
}

/// `had`, a workflow, read against `wants`, what this sluice writes it
/// as: as sluice writes it, with or without the repository's own steps;
/// differing; or the repository's own steps leaving the run job's.
pub fn read(had: &str, wants: &str) -> Result<Reading> {
    own_steps::read(had, wants, &layout())
}

/// How a workflow stands to the one of its name that has landed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Beside {
    /// The same, but for the repository's own steps.
    Same,
    /// The same but for steps of the repository's own that leave their job.
    Leaves(Leaves),
    /// Another.
    Other,
}

/// How `had` stands to `landed`, whichever sluice wrote that one, its jobs
/// by the names they have there. One with no room, or that is not YAML, is
/// the same by its bytes alone.
pub fn beside(had: &str, landed: &str) -> Beside {
    if had == landed {
        return Beside::Same;
    }
    let layout = layout_of(&job_at);
    let Some(written) = own_steps::emptied(landed, &layout) else {
        return Beside::Other;
    };
    match own_steps::read(had, &written, &layout) {
        Ok(Reading::AsWritten { .. }) => Beside::Same,
        Ok(Reading::Leaves(l)) => Beside::Leaves(l),
        Ok(Reading::Differs(_)) | Err(_) => Beside::Other,
    }
}

/// What a workflow as sluice writes it holds of the repository's own, as
/// said after "as sluice writes it" or "written".
pub fn holds(reading: &Reading) -> &'static str {
    match reading {
        Reading::AsWritten { rooms } if !rooms.is_empty() => ", with the repository's own steps",
        _ => "",
    }
}

/// `wants` with the repository's own steps in `had` carried into its run
/// job's room, by the job.
pub fn carry(had: &str, wants: &str) -> Result<Carry> {
    own_steps::carry(had, wants, &layout())
}

/// The run job of `had`, by its name there, and each right of its token that
/// the run job of `wants` has not, as a workflow states it. The repository's
/// own steps run in that job, so a step that needs such a right fails.
pub fn lost_rights(had: &str, wants: &str) -> Option<(String, Vec<String>)> {
    let (job, before) = run_rights(had)?;
    let (_, now) = run_rights(wants)?;
    let level = |rights: &BTreeMap<String, String>, of: &str| {
        let named = rights.get(of).or_else(|| rights.get("all"));
        match named.map(String::as_str) {
            Some("write") => 2,
            Some("read") => 1,
            _ => 0,
        }
    };
    let lost = before
        .iter()
        .filter(|(of, _)| level(&before, of) > level(&now, of));
    let lost: Vec<String> = lost
        .map(|(of, right)| match of.as_str() {
            "all" => format!("{right}-all"),
            _ => format!("{of}: {right}"),
        })
        .collect();
    (!lost.is_empty()).then_some((job, lost))
}

/// The run job of `workflow`, the one whose steps hold the room, and the
/// rights that its token has: its own, else the workflow's. `read-all` and
/// `write-all` are the right `all`.
fn run_rights(workflow: &str) -> Option<(String, BTreeMap<String, String>)> {
    let lines: Vec<&str> = workflow.lines().collect();
    let room = lines.iter().position(|l| l.trim() == ROOM_OPEN)?;
    let job = job_at(&lines, room);
    let read = YamlLoader::load_from_str(workflow).ok()?;
    let whole = read.first()?;
    let rights = match &whole["jobs"][job.as_str()]["permissions"] {
        Yaml::BadValue => &whole["permissions"],
        own => own,
    };
    let rights = match rights {
        Yaml::Hash(named) => named
            .iter()
            .filter_map(|(of, right)| Some((of.as_str()?.into(), right.as_str()?.into())))
            .collect(),
        Yaml::String(all) => {
            let right = all.strip_suffix("-all")?;
            BTreeMap::from([("all".into(), right.into())])
        }
        _ => BTreeMap::new(),
    };
    Some((job, rights))
}

/// sluice's action as the templates name it, at its released major.
pub const ACTION: &str = "boomdrivedev/sluice-action";
const RELEASED: &str = "@v3";

/// `sluice.yml` as this sluice writes it.
pub fn sluice() -> String {
    sluice_at(None)
}

/// `sluice.yml` as this sluice writes it, sluice's action at `action`, the
/// full hash of the commit the pool names while sluice's release is
/// stuck, else at its released major
/// (`a-tools-workflows-run-its-release-or-a-stuck-releases-fix-build`).
pub fn sluice_at(action: Option<&str>) -> String {
    at_action(SLUICE_TEMPLATE, action)
}

/// `sluice-pr.yml` as this sluice writes it, one `checks` job for each of
/// the pool's `runners`, by the system it names.
pub fn sluice_pr(runners: &BTreeMap<String, String>) -> String {
    sluice_pr_at(runners, None)
}

/// [`sluice_pr`], sluice's action at `action` where the pool names one, as
/// [`sluice_at`] writes it.
pub fn sluice_pr_at(runners: &BTreeMap<String, String>, action: Option<&str>) -> String {
    let entries: Vec<String> = runners
        .iter()
        .map(|(system, runner)| format!("{{system: {system}, runner: {runner}}}"))
        .collect();
    let line = format!(
        "        include: [{}] # the pool's runners",
        entries.join(", ")
    );
    at_action(&SLUICE_PR_TEMPLATE.replace(RUNNERS_LINE, &line), action)
}

/// The runner GitHub hosts for a system, by its `os` and `arch` as
/// `[systems]` names them.
fn hosted_runner(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("linux", "x86_64") => Some("ubuntu-24.04"),
        ("linux", "aarch64") => Some("ubuntu-24.04-arm"),
        ("macos", "aarch64") => Some("macos-15"),
        ("macos", "x86_64") => Some("macos-15-intel"),
        ("windows", "x86_64") => Some("windows-2025"),
        _ => None,
    }
}

/// What a policy's text says of its pool on GitHub: the first it names, or
/// what `sluice init actions` names in the one it appends.
#[derive(Clone, Debug)]
pub enum Pool {
    Named {
        name: String,
        runners: BTreeMap<String, String>,
        /// Whether the pool names a setup.
        setup: bool,
        /// The commit of sluice's action its workflows name, by its full
        /// hash, where its `github` table names one while sluice's release
        /// is stuck.
        action: Option<String>,
    },
    Unnamed {
        /// The runner for each system `[systems]` names that GitHub hosts,
        /// else `linux-x64`'s.
        runners: BTreeMap<String, String>,
        /// Whether the policy names `[systems]`.
        systems: bool,
        /// Each system `[systems]` names that GitHub hosts no runner for,
        /// as `<name> (<os> <arch>)`.
        unhosted: Vec<String>,
    },
}

impl Pool {
    /// The two workflows as this sluice writes them for the pool, each by
    /// its name in [`DIR`]: what `sluice init actions` writes, and what the
    /// settings check holds a tree's to.
    pub fn files(&self) -> [(&'static str, String); 2] {
        let (runners, action) = match self {
            Pool::Named {
                runners, action, ..
            } => (runners, action.as_deref()),
            Pool::Unnamed { runners, .. } => (runners, None),
        };
        [
            (SLUICE, sluice_at(action)),
            (SLUICE_PR, sluice_pr_at(runners, action)),
        ]
    }
}

/// The pool on GitHub of the policy whose text is `policy`, or the words
/// that refuse the policy one.
pub fn pool_of(policy: &str) -> Result<Pool> {
    let table: toml::Table = policy
        .parse()
        .with_context(|| format!("reading {POLICY_PATH}"))?;
    let pools = table.get("pools").and_then(|p| p.as_table());
    let github = pools.and_then(|p| {
        p.iter()
            .filter_map(|(name, v)| Some((name, v.as_table()?)))
            .find(|(_, t)| t.contains_key("github"))
    });
    if let Some((name, pool)) = github {
        let runners = pool
            .get("runners")
            .and_then(|r| r.as_table())
            .map(|r| {
                r.iter()
                    .filter_map(|(s, v)| Some((s.clone(), v.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        let setup = match pool.get("setup") {
            Some(toml::Value::String(s)) => !s.is_empty(),
            Some(toml::Value::Array(a)) => !a.is_empty(),
            _ => false,
        };
        // While sluice's release is stuck, the pool names the commit of
        // sluice's action that names its fix build, and both workflows name
        // the action at it by its full hash
        // (`a-tools-workflows-run-its-release-or-a-stuck-releases-fix-build`).
        let action = match pool.get("github").and_then(|g| g.get("action")) {
            None => None,
            Some(toml::Value::String(c)) if is_full_hash(c) => Some(c.clone()),
            Some(v) => bail!(
                "{POLICY_PATH}'s [pools.{name}] github.action is {v}, where it names a commit of \
                 sluice's action by its full hash, forty lowercase hexadecimal digits"
            ),
        };
        return Ok(Pool::Named {
            name: name.clone(),
            runners,
            setup,
            action,
        });
    }
    let signers = table.get("signers").and_then(|s| s.as_table());
    if signers.is_some_and(|s| s.contains_key("github")) {
        bail!(
            "{POLICY_PATH} names [signers.github] and no pool on GitHub; name the pool, or rename the signer"
        );
    }
    if pools.is_some_and(|p| p.contains_key("github")) {
        bail!("{POLICY_PATH} names [pools.github], which is no pool on GitHub");
    }
    let mut runners = BTreeMap::new();
    let mut unhosted = Vec::new();
    let systems = table.get("systems").and_then(|s| s.as_table());
    for (name, s) in systems.into_iter().flatten() {
        let field = |k: &str| s.get(k).and_then(|v| v.as_str()).unwrap_or_default();
        match hosted_runner(field("os"), field("arch")) {
            Some(runner) => {
                runners.insert(name.clone(), runner.to_string());
            }
            None => unhosted.push(format!("{name} ({} {})", field("os"), field("arch"))),
        }
    }
    if systems.is_none() {
        runners.insert("linux-x64".into(), "ubuntu-24.04".into());
    }
    if runners.is_empty() {
        bail!("{POLICY_PATH}'s [systems] names no system GitHub hosts a runner for");
    }
    Ok(Pool::Unnamed {
        runners,
        systems: systems.is_some(),
        unhosted,
    })
}

/// `template` with each of its steps of sluice's action, the run's and the
/// sign's, at `action` where it is given.
fn at_action(template: &str, action: Option<&str>) -> String {
    match action {
        None => template.to_string(),
        Some(commit) => template
            .replace(
                &format!("{ACTION}{RELEASED}"),
                &format!("{ACTION}@{commit}"),
            )
            .replace(
                &format!("{ACTION}/sign{RELEASED}"),
                &format!("{ACTION}/sign@{commit}"),
            ),
    }
}

/// Whether `commit` names a commit by its full hash, as a pool's `action`
/// must: forty lowercase hexadecimal digits.
pub fn is_full_hash(commit: &str) -> bool {
    commit.len() == 40
        && commit
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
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

    /// A workflow is the landed one where its bytes are, or where it differs
    /// in the repository's own steps alone, whichever sluice wrote the
    /// landed one and whatever it names its run job; a step that leaves its
    /// job is told by its line.
    #[test]
    fn a_file_is_the_landed_one_but_for_the_repositorys_own() {
        let earlier = include_str!("../../../tests/profiles/github/earlier-sluice.yml");
        let open = format!("      {ROOM_OPEN}\n");
        let with = |file: &str, own: &str| file.replacen(&open, &format!("{open}{own}"), 1);
        let step = "      - run: echo mine\n";
        for written in [sluice(), earlier.to_string()] {
            let landed = with(&written, "      - run: echo landed\n");
            for landed in [&written, &landed] {
                assert_eq!(beside(landed, landed), Beside::Same);
                let own = with(&written, step);
                assert_eq!(beside(&own, landed), Beside::Same);
                assert_eq!(beside(&written, landed), Beside::Same);

                let read = "      contents: read\n";
                // No permission is the repository's, in either job.
                let writes = "      packages: write\n";
                let runs = own.replacen(read, &format!("{read}{writes}"), 1);
                assert_eq!(beside(&runs, landed), Beside::Other);
                let at = own.rfind(read).unwrap() + read.len();
                let signs = format!("{}{writes}{}", &own[..at], &own[at..]);
                assert_eq!(beside(&signs, landed), Beside::Other);

                let moved = own.replacen("runs-on: ubuntu-latest", "runs-on: ours", 1);
                assert_ne!(moved, own);
                assert_eq!(beside(&moved, landed), Beside::Other);

                let left = with(&written, &format!("{step}    environment: production\n"));
                let line = 1 + left
                    .lines()
                    .position(|l| l == "    environment: production")
                    .unwrap();
                match beside(&left, landed) {
                    Beside::Leaves(l) => assert_eq!(l.line, line, "{l}"),
                    other => panic!("{other:?}"),
                }
                assert_eq!(beside(&left, &left), Beside::Same);
            }
        }
        assert_eq!(beside(&sluice(), earlier), Beside::Other);

        // With no room, and with no YAML, by the bytes alone.
        let roomless = "on: push\njobs:\n  a:\n    steps:\n      - run: echo a\n";
        assert_eq!(beside(roomless, roomless), Beside::Same);
        let other = roomless.replace("echo a", "echo b");
        assert_eq!(beside(&other, roomless), Beside::Other);
        let broken = sluice().replace("jobs:\n", "jobs: [\n");
        assert_eq!(beside(&broken, &broken), Beside::Same);
        assert_eq!(beside(&with(&broken, step), &broken), Beside::Other);
        assert_eq!(beside(&sluice(), &broken), Beside::Other);
    }

    /// While sluice's release is stuck, the pool names the commit of
    /// sluice's action that names the fix build, and each step of the
    /// action in both workflows names it by its full hash, nothing else
    /// written otherwise
    /// (`a-tools-workflows-run-its-release-or-a-stuck-releases-fix-build`).
    #[test]
    fn a_stuck_release_names_the_action_at_its_commit() {
        const AT: &str = "1d8f0b597d684172bf3a7cf15592889d1210b481";
        let w = sluice_at(Some(AT));
        for step in ["sluice-action", "sluice-action/sign"] {
            let named = format!("boomdrivedev/{step}@{AT}");
            assert_eq!(w.matches(&named).count(), 1, "{named}: {w}");
        }
        assert!(!w.contains("@v3"), "{w}");
        assert_eq!(w.replace(AT, "v3"), sluice());
        let pr = sluice_pr_at(&runners(), Some(AT));
        assert!(
            pr.contains(&format!("boomdrivedev/sluice-action@{AT}")),
            "{pr}"
        );
        assert_eq!(pr.replace(AT, "v3"), sluice_pr(&runners()));
        assert!(is_full_hash(AT));
        assert!(!is_full_hash("1d8f0b5"));
        assert!(!is_full_hash(&AT.to_uppercase()));
    }

    /// Each job of both workflows is one step of sluice's own action: the
    /// `checks` job of `sluice.yml` runs on the runner its input names,
    /// `boomdrivedev/sluice-action@v3` then its room; the `sign` job needs
    /// it, and runs only once it succeeded,
    /// `boomdrivedev/sluice-action/sign@v3`; `sluice-pr.yml`'s `checks` job
    /// runs once for each of the pool's runners, the action naming its
    /// system. Neither workflow installs anything, runs a command of
    /// sluice's, or names a version of sluice's
    /// (`a-tool-runs-in-a-workflow-only-as-one-step-of-its-own-action`,
    /// `sluice-runs-in-a-workflow-by-its-own-action`).
    #[test]
    fn each_job_is_one_step_of_sluices_action() {
        let w = sluice();
        let j = jobs(&w);
        assert_eq!(
            j.keys().map(String::as_str).collect::<Vec<_>>(),
            ["checks", "sign"],
            "{w}"
        );
        let checks = &j["checks"];
        assert!(
            checks.contains("    runs-on: ${{ inputs.runner }}\n"),
            "{checks}"
        );
        assert_eq!(
            steps(checks),
            ["- uses: boomdrivedev/sluice-action@v3\nid: sluice\n"],
            "{checks}"
        );
        let sign = &j["sign"];
        assert!(sign.contains("    needs: checks\n"), "{sign}");
        // A job that needs another runs only where that one succeeded, and an
        // `if:` could say otherwise.
        assert!(!w.contains("    if:"), "{w}");
        assert_eq!(
            steps(sign),
            ["- uses: boomdrivedev/sluice-action/sign@v3\n"],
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
            ["- uses: boomdrivedev/sluice-action@v3\nid: sluice\nwith:\nsystem: ${{ matrix.system }}\n"],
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
    /// token, no attestation, no secret and no permission that writes; the
    /// `sign` job follows it with the identity token and
    /// the packages, and no environment and no secret, since it signs with
    /// the workflow's own identity
    /// (`a-launched-run-runs-in-one-job-and-is-signed-in-another@021fb0b865e3`).
    /// The pull requests' workflow runs a `checks` job per runner with none.
    #[test]
    fn the_run_job_holds_no_identity_and_the_sign_job_runs_no_check() {
        let w = sluice();
        assert!(w.contains("run-name: sluice ${{ inputs.claim }}\n"), "{w}");
        let pr = sluice_pr(&runners());
        for (name, w) in [("sluice.yml", &w), ("sluice-pr.yml", &pr)] {
            let checks = &jobs(w)["checks"];
            assert!(
                checks.contains("    permissions:\n      contents: read\n    steps:\n"),
                "{name}'s checks job holds contents: read alone: {checks}"
            );
            for held in ["environment:", ": write", "secrets."] {
                assert!(
                    !checks.contains(held),
                    "{name}'s checks job holds {held}: {checks}"
                );
            }
        }
        let sign = &jobs(&w)["sign"];
        assert!(
            sign.contains(
                "    permissions:\n      actions: read\n      contents: read\n      \
                 id-token: write\n      packages: write\n    steps:\n"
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

    /// satisfies: `a-pull-requests-head-run-counts-for-no-merge@44a73a522223`:
    /// a pull request's workflow is one job, which shows its checks, and the
    /// workflow that signs is started by a dispatch alone, so no end of a
    /// pull request's run starts it.
    #[test]
    fn init_actions_writes_nothing_that_signs_a_pull_requests_run() {
        let pool = Pool::Named {
            name: "forge".into(),
            runners: runners(),
            setup: false,
            action: None,
        };
        let [(_, pool), (_, pr)] = pool.files();
        let on = |w: &str| -> Vec<String> {
            let lines = w.lines().skip_while(|l| !l.starts_with("on:"));
            let first = lines.clone().take(1);
            let events = lines.skip(1).take_while(|l| l.starts_with(' '));
            let events = events.filter(|l| !l.starts_with("   "));
            first.chain(events).map(String::from).collect()
        };
        assert_eq!(on(&pool), ["on:", "  workflow_dispatch:"]);
        assert_eq!(on(&pr), ["on: pull_request"]);
        assert_eq!(jobs(&pr).keys().collect::<Vec<_>>(), ["checks"]);
        for signs in ["/sign@", "id-token", "attestations", "packages", ": write"] {
            assert!(!pr.contains(signs), "sluice-pr.yml holds {signs}: {pr}");
        }
        assert!(!pool.contains("sluice-pr"), "{pool}");
    }

    /// satisfies: pool-hand-over, "The repository's own steps are the run
    /// job's": a step of the repository's own is carried into the job that
    /// runs the checks, and stands in the sign job in no form.
    #[test]
    fn a_repositorys_own_steps_are_the_run_jobs() {
        let open = format!("      {ROOM_OPEN}\n");
        let own = sluice().replacen(&open, &format!("{open}      - run: echo mine\n"), 1);
        let Carry::Carried { text, dropped } = carry(&own, &sluice()).unwrap() else {
            panic!("its own step stays in its job");
        };
        assert!(dropped.is_empty(), "{dropped:?}");
        assert_eq!(text, own);
        let held = jobs(&text);
        assert_eq!(steps(&held["checks"])[1], "- run: echo mine\n");
        assert_eq!(steps(&held["sign"]).len(), 1);

        // In the sign job, it is no step that sluice leaves.
        let signs = format!("{}      - run: echo mine\n", sluice());
        let read = read(&signs, &sluice()).unwrap();
        assert!(matches!(read, Reading::Differs(_)), "{read:?}");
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
                lines[step], "      - uses: boomdrivedev/sluice-action@v3",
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

    /// The run job is the job that holds the room for the repository's own
    /// steps, and the sign job the job that needs it, by the names the
    /// template gives them: `checks` and `sign` in the template sluice
    /// carries, and a copy's own names where it renames them.
    #[test]
    fn the_run_and_sign_jobs_are_named_by_the_template() {
        assert_eq!((run_job(), sign_job()), ("checks", "sign"));
        let renamed = SLUICE_TEMPLATE
            .replacen("\n  checks:\n", "\n  test:\n", 1)
            .replacen("\n    needs: checks\n", "\n    needs: test\n", 1)
            .replacen("\n  sign:\n", "\n  attest:\n", 1);
        assert!(
            renamed.contains("\n  test:\n")
                && renamed.contains("\n    needs: test\n")
                && renamed.contains("\n  attest:\n"),
            "the copy renames its run job and its sign job: {renamed}"
        );
        assert_eq!(
            run_and_sign_jobs(&renamed),
            Some(("test".to_string(), "attest".to_string()))
        );
    }
}
