//! The documents of a pool's run, as `docs/pool-hand-over.md` states them:
//! what the call that starts the run job gives it, what the run job leaves
//! for the sign job, and what the sign job signs for the leading host.
//!
//! The run job ran the combination's code, which could write anything the
//! job leaves. So the sign job reads it as data, within the bounds below,
//! runs nothing of it, and signs only what the combination's tree and the
//! run bear out (`a-launched-run-runs-in-one-job-and-is-signed-in-another@021fb0b865e3`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sluice_core::{SignedResult, Unsigned};
use sluice_seams::{
    Enforced, FailedBy, NotRun, Outcome, Proof, Rev, RunReport, SettingsRefusal, Source,
    StartFailed, TaskResult,
};

use crate::signing::statement::{
    says_no_push, Run, RunResult, Statement, Subject, RUN_PREDICATE, STATEMENT_TYPE,
};

/// The file of the run job's artifact that holds its [`HandOver`].
pub const HAND_OVER: &str = "hand-over.json";

/// The folder of the artifact that holds what proves the keys, in the check
/// profile's own form.
pub const PROOF: &str = "proof";

/// The folder of the artifact that holds the files that the run's passed
/// checks made, each named by its check's key.
pub const FILES: &str = "files";

/// The most characters the inputs of one start hold: GitHub takes 65,535.
const INPUTS_MOST: usize = 65_535;

/// The most bytes read of the file that holds the event a workflow run was
/// started by: its inputs, and what GitHub says of the repository.
const EVENT_MOST: u64 = 4 * 1024 * 1024;

/// The most checks one run holds, as the event that opens a run bounds them.
const CHECKS_MOST: usize = 200;

/// The most bytes a [`HandOver`] holds.
const HAND_OVER_MOST: u64 = 16 * 1024 * 1024;

/// The most bytes an artifact holds, unpacked: more files than that are a
/// failed push (`a-run-ends-with-the-push-of-its-cache-entries@62a8b66bb680`).
const ARTIFACT_MOST: u64 = 2 * 1024 * 1024 * 1024;

/// The most files and folders an artifact holds.
const ENTRIES_MOST: usize = 20_000;

/// The most subjects that sluice's action signs in one statement.
const SUBJECTS_MOST: usize = 1024;

/// The most bytes a statement holds: as base64, what the event of a signed
/// result takes.
const STATEMENT_MOST: usize = 150_000;

/// The most characters kept of the words for one check, and of the words of
/// a start that failed.
const REASON_MOST: usize = 200;
const WORDS_MOST: usize = 2_000;

/// Refuses `text` where it is not one line of 1 to `most` characters.
fn one_line(what: &str, text: &str, most: usize) -> Result<()> {
    if text.is_empty() || text.chars().count() > most || text.chars().any(char::is_control) {
        bail!("{what} is not one line of 1 to {most} characters");
    }
    Ok(())
}

/// Refuses `rev` where it is not a commit's full id.
fn full(what: &str, rev: &Rev) -> Result<()> {
    let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
    if !matches!(rev.0.len(), 40 | 64) || !rev.0.bytes().all(hex) {
        bail!("{what} is not a commit's full id");
    }
    Ok(())
}

/// `words` cut to `most` characters, and how many were left out.
fn cut(words: &str, most: usize) -> String {
    let count = words.chars().count();
    if count <= most {
        return words.into();
    }
    // Room for the count, whose digits are no more than those of `count`.
    let note = |left: usize| format!(" ({left} characters left out)");
    let kept = most.saturating_sub(note(count).chars().count());
    let head: String = words.chars().take(kept).collect();
    format!("{head}{}", note(count - kept))
}

/// The inputs a pool's workflow is started with, for one run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    /// The run's claim, `pool/<pool>/<n>-<revision>`, by which the leading
    /// host finds the workflow run.
    pub claim: String,
    /// The runner the policy names for the run's system.
    pub runner: String,
    pub run: RunInputs,
}

/// What the run job runs and the sign job signs for, as the leading host
/// gives it in the call that starts them. Neither reads a record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunInputs {
    /// The branch the run is for.
    pub branch: String,
    /// The branch's revision whose policy and gate decide the run.
    pub base: Rev,
    /// The combination, by its id, whose ref the remote holds; `None` for a
    /// revision the branch holds already.
    pub combination: Option<String>,
    /// The commit the checks run on.
    pub revision: Rev,
    /// The run's checks, as the gate names them.
    pub checks: Vec<String>,
    /// The revision the affected checks are taken against; `None` runs
    /// every one.
    pub since: Option<Rev>,
    /// The tasks of the run's checks that run whether or not what changed
    /// since `since` affects them; left out where there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub always: Vec<String>,
    /// The run's system, as the policy names it, or `None` for any.
    pub system: Option<String>,
    /// Whether every check runs, with no result replayed.
    pub no_replay: bool,
}

impl Start {
    /// The inputs, by the names `sluice.yml` declares: refused where GitHub
    /// would refuse their size, or a field is not in its form.
    pub fn inputs(&self) -> Result<BTreeMap<&'static str, String>> {
        self.check()?;
        let inputs = BTreeMap::from([
            ("claim", self.claim.clone()),
            ("runner", self.runner.clone()),
            ("run", serde_json::to_string(&self.run)?),
        ]);
        let sent = serde_json::to_string(&inputs)?.chars().count();
        if sent > INPUTS_MOST {
            bail!(
                "the inputs of the run are {sent} characters, and a workflow takes {INPUTS_MOST}"
            );
        }
        Ok(inputs)
    }

    /// The start a job was given, from its inputs.
    pub fn read(claim: &str, runner: &str, run: &str) -> Result<Start> {
        if run.len() > INPUTS_MOST * 4 {
            bail!("the input run is longer than a workflow takes");
        }
        let start = Start {
            claim: claim.into(),
            runner: runner.into(),
            run: serde_json::from_str(run).context("the input run")?,
        };
        start.check()?;
        Ok(start)
    }

    /// The start that a job of the workflow run was given, from `file`, the
    /// event that started the run, as GitHub leaves it at
    /// `GITHUB_EVENT_PATH`. Refused where the event started no claimed run,
    /// such as a pull request's: the commands that read a start take a
    /// claimed run alone
    /// (`a-pull-requests-head-run-counts-for-no-merge@44a73a522223`).
    pub fn of_event(file: &Path) -> Result<Start> {
        let mut bytes = Vec::new();
        File::open(file)
            .and_then(|f| f.take(EVENT_MOST + 1).read_to_end(&mut bytes))
            .with_context(|| format!("reading the event {}", file.display()))?;
        if bytes.len() as u64 > EVENT_MOST {
            bail!(
                "the event {} is more than {EVENT_MOST} bytes",
                file.display()
            );
        }
        let event: Value = serde_json::from_slice(&bytes)
            .with_context(|| format!("the event {}", file.display()))?;
        let input = |name: &str| {
            event["inputs"][name].as_str().ok_or_else(|| {
                anyhow!(
                    "the event {} has no input {name}, so it started no claimed run: only a \
                     claimed run is signed and recorded",
                    file.display()
                )
            })
        };
        Start::read(input("claim")?, input("runner")?, input("run")?)
    }

    fn check(&self) -> Result<()> {
        one_line("the input claim", &self.claim, 100)?;
        if !self.claim.starts_with("pool/") {
            bail!("the input claim names no pool");
        }
        one_line("the input runner", &self.runner, 200)?;
        let run = &self.run;
        one_line("the run's branch", &run.branch, 255)?;
        if run.branch.starts_with(['-', '/']) {
            bail!("the run's branch is no branch's name");
        }
        full("the run's base", &run.base)?;
        full("the run's revision", &run.revision)?;
        if let Some(since) = &run.since {
            full("the revision the run's checks are taken against", since)?;
        }
        if let Some(id) = &run.combination {
            one_line("the run's combination", id, 64)?;
        }
        if let Some(system) = &run.system {
            one_line("the run's system", system, 100)?;
        }
        if run.checks.len() > CHECKS_MOST {
            bail!(
                "the run holds {} checks, more than {CHECKS_MOST}",
                run.checks.len()
            );
        }
        if run.always.len() > CHECKS_MOST {
            bail!(
                "the run holds {} tasks that always run, more than {CHECKS_MOST}",
                run.always.len()
            );
        }
        for check in run.checks.iter().chain(&run.always) {
            one_line("a check of the run", check, 128)?;
        }
        Ok(())
    }
}

/// What the run job leaves of its run, in [`HAND_OVER`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandOver {
    /// The claim the job ran under.
    pub claim: String,
    pub end: RunEnd,
}

/// How a run job's run ended. A run that was lost is none of these: its job
/// fails, nothing is signed, and its claim lapses
/// (`a-pools-job-start-is-its-claim-and-a-lost-job-lapses`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunEnd {
    /// It ran, and reported. A check that failed is in its report.
    Reported(Box<RunReport>),
    /// It started none of its checks.
    Unstarted(Unstarted),
}

/// Why a run started none of its checks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unstarted {
    /// The start failed, which is the pool's fault and blames nobody
    /// (`a-run-whose-gate-never-started-blames-no-one`).
    Failed(FailedStart),
    /// The tree fails the settings check for these. The leading host reads
    /// the tree too before it blames for them
    /// (`a-pools-refusal-blames-only-once-a-host-reads-the-same`).
    Settings(Vec<SettingsRefusal>),
}

/// A start that failed: its step, one of [`StartFailed::OF_A_JOB`], and
/// what the step said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FailedStart {
    pub step: String,
    pub words: String,
}

impl HandOver {
    /// Write it, with what the artifact's folder `dir` holds already.
    pub fn write(&self, dir: &Path) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(self)?;
        if bytes.len() as u64 > HAND_OVER_MOST {
            bail!("the run's report is more than {HAND_OVER_MOST} bytes");
        }
        let path = dir.join(HAND_OVER);
        fs::write(&path, bytes).with_context(|| format!("writing {}", path.display()))
    }

    /// The hand-over in `dir`, an artifact's folder as [`unpack`] wrote it,
    /// of the run under `claim`.
    pub fn read_in(dir: &Path, claim: &str) -> Result<HandOver> {
        let path = dir.join(HAND_OVER);
        let mut bytes = Vec::new();
        File::open(&path)
            .and_then(|f| f.take(HAND_OVER_MOST + 1).read_to_end(&mut bytes))
            .with_context(|| format!("reading {}", path.display()))?;
        HandOver::read(&bytes, claim)
    }

    /// The hand-over `bytes` hold, of the run under `claim`.
    pub fn read(bytes: &[u8], claim: &str) -> Result<HandOver> {
        if bytes.len() as u64 > HAND_OVER_MOST {
            bail!("{HAND_OVER} is more than {HAND_OVER_MOST} bytes");
        }
        let handed: HandOver = serde_json::from_slice(bytes).context(HAND_OVER)?;
        if handed.claim != claim {
            bail!("{HAND_OVER} is of another run than {claim}'s");
        }
        Ok(handed)
    }
}

/// Take `zip`, the run job's artifact as GitHub gives it, apart in `into`, a
/// folder that this makes. It takes regular files alone, under the three
/// names of an artifact. One path that leaves the folder, a link, or more
/// than the bounds allow refuses the whole artifact: no run job of sluice's
/// leaves one.
pub fn unpack(zip: impl Read + Seek, into: &Path) -> Result<()> {
    unpack_within(zip, into, ARTIFACT_MOST)
}

fn unpack_within(zip: impl Read + Seek, into: &Path, most: u64) -> Result<()> {
    let mut archive = zip::ZipArchive::new(zip).context("the run job's artifact is no zip")?;
    if archive.len() > ENTRIES_MOST {
        bail!("the run job's artifact holds more than {ENTRIES_MOST} files");
    }
    fs::create_dir(into).with_context(|| format!("making {}", into.display()))?;
    let mut left = most;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .context("reading the run job's artifact")?;
        let name = entry
            .name()
            .context("a name in the run job's artifact")?
            .into_owned();
        let Some(path) = inside(&name) else {
            bail!("the run job's artifact holds {name:?}, which is no path of an artifact");
        };
        if entry.is_symlink() {
            bail!("the run job's artifact holds {name:?}, which is a link");
        }
        let path = into.join(path);
        if entry.is_dir() {
            fs::create_dir_all(&path).with_context(|| format!("making {}", path.display()))?;
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).with_context(|| format!("making {}", parent.display()))?;
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .with_context(|| format!("writing {}", path.display()))?;
        // Counted as they are written, whatever size the archive states.
        let wrote = std::io::copy(&mut entry.by_ref().take(left + 1), &mut file)
            .with_context(|| format!("unpacking {name:?}"))?;
        left = left
            .checked_sub(wrote)
            .ok_or_else(|| anyhow!("the run job's artifact holds more than {most} bytes"))?;
    }
    Ok(())
}

/// The path `name` names inside an artifact, or `None` where it is no path
/// of one: each part a plain name, the first one of the artifact's three.
fn inside(name: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = name.strip_suffix('/').unwrap_or(name).split('/').collect();
    let plain = |p: &&str| {
        !matches!(*p, "" | "." | "..") && !p.contains('\\') && !p.chars().any(char::is_control)
    };
    let known = match parts[..] {
        [HAND_OVER] => !name.ends_with('/'),
        [PROOF | FILES] => name.ends_with('/'),
        [PROOF | FILES, ..] => true,
        _ => false,
    };
    (known && parts.iter().all(plain)).then(|| parts.iter().collect())
}

/// What the sign job keeps of `report`, and what it leaves out, each with
/// why. It keeps the result of each check that the run holds, as `holds`
/// says of a task, and of each task that failed such a check, where
/// `proof`, read from the combination's tree, bears out its key.
pub fn results_of(
    report: &RunReport,
    proof: &Proof,
    holds: &dyn Fn(&str) -> bool,
) -> (Vec<RunResult>, Vec<NotRun>) {
    let failing: BTreeSet<&str> = report
        .failed_by
        .iter()
        .filter(|f| holds(&f.task))
        .flat_map(|f| f.by.iter().map(String::as_str))
        .collect();
    let mut results = Vec::new();
    let mut left = Vec::new();
    let mut seen = BTreeSet::new();
    let dependencies = report
        .dependencies
        .iter()
        .filter(|t| t.outcome == Outcome::Fail);
    for t in report.tasks.iter().chain(dependencies) {
        let why = if !holds(&t.task) && !failing.contains(t.task.as_str()) {
            Some("its run did not hold it".to_string())
        } else if !proof.proven.contains(&t.task) {
            Some(unproven(proof, &t.task))
        } else if !seen.insert(t.task.as_str()) {
            Some("the run reported it twice".to_string())
        } else {
            None
        };
        match why {
            Some(reason) => left.push(NotRun {
                task: t.task.clone(),
                reason,
                key: Some(t.hash.clone()),
                file: lacking(proof, &t.task),
            }),
            None => results.push(result(t)),
        }
    }
    left.extend(report.not_run.iter().filter(|n| holds(&n.task)).cloned());
    (results, left)
}

/// What a sign job says of `result`, which names files and whose key `proof`,
/// of the workflow's own commit, does not bear out.
pub fn left_by(result: &RunResult, proof: &Proof) -> NotRun {
    NotRun {
        task: result.check.clone(),
        reason: unproven(proof, &result.check),
        key: Some(result.key.clone()),
        file: lacking(proof, &result.check),
    }
}

/// The file that the key of `task` names and that the combination's tree does
/// not hold, where `proof` was refused for one.
fn lacking(proof: &Proof, task: &str) -> Option<String> {
    let refused = proof.refused.iter().find(|r| r.task == task);
    refused.and_then(|r| r.file.clone())
}

/// Why `proof` does not bear out the key of `task`.
fn unproven(proof: &Proof, task: &str) -> String {
    let refused = proof.refused.iter().find(|r| r.task == task);
    let unkept = proof
        .unkept
        .iter()
        .chain(&proof.unkept_replays)
        .find(|u| u.task == task);
    refused
        .map(|r| r.why.clone())
        .or_else(|| unkept.map(|u| u.reason.clone()))
        .unwrap_or_else(|| "nothing the run job handed over proves its key".into())
}

/// `t` as a statement holds it. A replay observed no test and no figure.
fn result(t: &TaskResult) -> RunResult {
    let ran = matches!(t.source, Source::Ran { .. });
    RunResult {
        check: t.task.clone(),
        key: t.hash.clone(),
        outcome: t.outcome,
        replayed: !ran,
        files: BTreeMap::new(),
        took_ms: t.took_ms,
        attempts: t.attempts,
        tests: t
            .tests
            .as_ref()
            .filter(|_| ran)
            .map(sluice_core::records::RecordedTests::of),
        figures: match ran {
            true => t.figures.clone(),
            false => Default::default(),
        },
        flaky_test_count: None,
    }
    .bounded()
}

/// Name in `results` each file in `dir`, an artifact's [`FILES`] folder as
/// [`unpack`] wrote it, that bears the key of a check that ran and passed,
/// with its SHA-256. Every other file is removed, so the folder holds what
/// may be pushed and nothing else, and is answered with why.
pub fn keep_files(dir: &Path, results: &mut [RunResult]) -> Result<Vec<String>> {
    let mut dropped = Vec::new();
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(dropped),
        Err(e) => return Err(e).with_context(|| format!("reading {}", dir.display())),
    };
    let mut paths = entries
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<Vec<_>>>()
        .with_context(|| format!("reading {}", dir.display()))?;
    paths.sort();
    for path in paths {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        let kind = fs::symlink_metadata(&path)
            .with_context(|| format!("reading {}", path.display()))?
            .file_type();
        let of = results
            .iter_mut()
            .find(|r| r.outcome == Outcome::Pass && !r.replayed && bears(&name, &r.key));
        match of {
            Some(r) if kind.is_file() => {
                let sha256 = sha256_of(&path)?;
                r.files.insert(name, sha256);
            }
            _ => {
                match kind.is_dir() {
                    true => fs::remove_dir_all(&path),
                    false => fs::remove_file(&path),
                }
                .with_context(|| format!("removing {}", path.display()))?;
                dropped.push(format!(
                    "{name:?} is no regular file that bears the key of a check that ran and passed"
                ));
            }
        }
    }
    Ok(dropped)
}

/// Whether `name` is `key`, alone or followed by `.` and an ending, as a
/// statement holds the name of a check's file.
fn bears(name: &str, key: &str) -> bool {
    !key.is_empty()
        && name
            .strip_prefix(key)
            .is_some_and(|e| e.is_empty() || e.strip_prefix('.').is_some_and(|e| !e.is_empty()))
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn sha256_of(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    let mut bytes = vec![0u8; 64 * 1024];
    let mut file = File::open(path).with_context(|| format!("reading {}", path.display()))?;
    loop {
        let n = file
            .read(&mut bytes)
            .with_context(|| format!("reading {}", path.display()))?;
        if n == 0 {
            break;
        }
        hash.update(&bytes[..n]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The predicate of a pool's signed result: the run as every signed result
/// states it, and what the leading host needs beside it, so it reads no
/// report. The sign job signs what the run job said of the rest; it proves
/// none of it, and no check passes by it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedRun {
    #[serde(flatten)]
    pub run: Run,
    /// The checks that the run was given, as its start names them.
    pub checks: Vec<String>,
    /// The branch's revision by whose policy it ran.
    pub base: Rev,
    /// The revision that its affected checks were taken against, `None` where
    /// it ran every one.
    pub since: Option<Rev>,
    /// Each check that the sign job left out, or that the run did not
    /// judge, with why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<NotRun>,
    /// The checks that the run left without a result.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
    /// Which tasks failed a check that they come before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed_by: Vec<FailedBy>,
    /// The tasks that the runner never caches.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub never_cached: Vec<String>,
    /// The checks that the runner keeps out of its CI mode.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept_out: Vec<String>,
    /// The run was ended by its time limit.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub timed_out: bool,
    /// Why the run started none of its checks, where it did not start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unstarted: Option<Unstarted>,
}

/// The run a signed result must be of, as the leading host's store holds it.
#[derive(Clone, Copy, Debug)]
pub struct Of<'a> {
    pub claim: &'a str,
    pub branch: &'a str,
    pub revision: &'a Rev,
    pub system: Option<&'a str>,
    /// The checks that the leading host gives the run.
    pub checks: &'a [String],
    /// The branch's revisions by whose policy it may have run.
    pub bases: &'a [Rev],
    /// The revisions that its affected checks may be taken against; none for a
    /// run of every check.
    pub sinces: &'a [Rev],
}

/// What sluice's action reads to sign a [`SignedRun`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToSign {
    /// The subjects, a line each, as `sha256sum` writes them.
    pub subjects: String,
    /// The predicate, as JSON, of the type [`RUN_PREDICATE`].
    pub predicate: Vec<u8>,
}

/// A run's statement as a bundle holds it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Form {
    #[serde(rename = "_type")]
    type_: String,
    subject: Vec<Subject>,
    predicate_type: String,
    predicate: SignedRun,
}

impl SignedRun {
    /// `run`, whose results [`results_of`] and [`keep_files`] kept of
    /// `report`, with what it was `given`, `left` and what `report` says of
    /// the rest.
    pub fn reported(
        run: Run,
        given: &RunInputs,
        left: Vec<NotRun>,
        report: &RunReport,
    ) -> SignedRun {
        SignedRun {
            checks: given.checks.clone(),
            base: given.base.clone(),
            since: given.since.clone(),
            left: left
                .into_iter()
                .map(|n| NotRun {
                    reason: cut(&n.reason, REASON_MOST),
                    ..n
                })
                .collect(),
            missing: report.missing.clone(),
            failed_by: report.failed_by.clone(),
            never_cached: report.never_cached.clone(),
            kept_out: report.kept_out.clone(),
            timed_out: report.timed_out,
            unstarted: None,
            run,
        }
    }

    /// `run`, which holds no result, since it started none of the checks it was
    /// `given`.
    pub fn unstarted(run: Run, given: &RunInputs, why: Unstarted) -> SignedRun {
        let why = match why {
            Unstarted::Failed(f) => Unstarted::Failed(FailedStart {
                step: f.step,
                words: cut(&f.words, WORDS_MOST),
            }),
            Unstarted::Settings(refused) => Unstarted::Settings(
                refused
                    .into_iter()
                    .map(|r| SettingsRefusal {
                        why: cut(&r.why, WORDS_MOST),
                        ..r
                    })
                    .collect(),
            ),
        };
        SignedRun {
            run,
            checks: given.checks.clone(),
            base: given.base.clone(),
            since: given.since.clone(),
            left: Vec::new(),
            missing: Vec::new(),
            failed_by: Vec::new(),
            never_cached: Vec::new(),
            kept_out: Vec::new(),
            timed_out: false,
            unstarted: Some(why),
        }
    }

    /// Its subjects: its results and their files, as any run's statement
    /// names them; or, since a statement needs one, its claim by the
    /// SHA-256 of the claim's text where it holds no result.
    fn subjects(&self) -> Vec<Subject> {
        if !self.run.results.is_empty() {
            return Statement::of(self.run.clone()).subject;
        }
        let claim = self.run.claim.clone().unwrap_or_default();
        let sha256 = crate::signing::sha256_hex(claim.as_bytes());
        vec![Subject {
            name: claim,
            digest: BTreeMap::from([("sha256".into(), sha256)]),
        }]
    }

    /// The statement that sluice's action makes of it.
    pub fn statement(&self) -> Result<Value> {
        Ok(serde_json::to_value(Form {
            type_: STATEMENT_TYPE.into(),
            subject: self.subjects(),
            predicate_type: RUN_PREDICATE.into(),
            predicate: self.clone(),
        })?)
    }

    /// What the sign job signs, refused where it is not in the form that
    /// the leading host reads, or larger than a result may be.
    pub fn to_sign(&self) -> Result<ToSign> {
        let statement = self.statement()?;
        let bytes = serde_json::to_vec(&statement)?.len();
        if bytes > STATEMENT_MOST {
            bail!("the signed result is {bytes} bytes, and one holds {STATEMENT_MOST} at most");
        }
        SignedRun::of_statement(statement)?;
        let subjects = self.subjects();
        if subjects.len() > SUBJECTS_MOST {
            bail!(
                "the run has {} results and files, and one statement names {SUBJECTS_MOST} at most",
                subjects.len()
            );
        }
        Ok(ToSign {
            subjects: subjects
                .iter()
                .map(|s| format!("{}  {}\n", s.digest["sha256"], s.name))
                .collect(),
            predicate: serde_json::to_vec(self)?,
        })
    }

    /// The result that `statement`, one whose signature the caller verified,
    /// holds: its subjects are exactly its results and their files, so
    /// neither says what the other does not.
    pub fn of_statement(statement: Value) -> Result<SignedRun> {
        says_no_push(&statement)?;
        let form: Form =
            serde_json::from_value(statement).context("the statement is no pool's run")?;
        let signed = form.predicate;
        for s in &form.subject {
            one_line("a subject of the statement", &s.name, 300)?;
        }
        if !signed.run.results.is_empty() {
            if signed.unstarted.is_some() {
                bail!("the statement holds results of a run that it says did not start");
            }
            Statement::checked(Statement {
                type_: form.type_,
                subject: form.subject,
                predicate_type: form.predicate_type,
                predicate: signed.run.clone(),
            })?;
            return Ok(signed);
        }
        if form.type_ != STATEMENT_TYPE || form.predicate_type != RUN_PREDICATE {
            bail!("the statement is no run's");
        }
        if form.subject != signed.subjects() {
            bail!("the statement holds no result, and its subject is not its claim");
        }
        Ok(signed)
    }

    /// Refuses a result of another run than `of`: another claim, branch,
    /// revision or system, one that was given less than each check of `of`,
    /// one that ran by the policy at another revision, and one that took its
    /// affected checks against another one. A run that ran every check fits
    /// either way.
    pub fn is_of(&self, of: &Of<'_>) -> Result<()> {
        let run = &self.run;
        if run.claim.as_deref() != Some(of.claim)
            || run.branch != of.branch
            || run.combination != *of.revision
            || run.claims.system != of.system.unwrap_or_default()
        {
            bail!(
                "the signed result is of {:?} on {:?} at {:?} under {:?}, not of {}'s run of {}",
                run.claims.system,
                run.branch,
                run.combination.as_str(),
                run.claim.as_deref().unwrap_or("no claim"),
                of.claim,
                of.revision.as_str()
            );
        }
        let whole = match of.checks {
            [] => self.checks.is_empty(),
            checks => checks.iter().all(|c| self.checks.contains(c)),
        };
        if !whole {
            bail!(
                "the signed result is of a run given {:?}, and the run holds {:?}",
                self.checks,
                of.checks
            );
        }
        let named = |all: &[Rev]| match all {
            [] => "none".to_string(),
            all => all.iter().map(Rev::as_str).collect::<Vec<_>>().join(" or "),
        };
        if !of.bases.contains(&self.base) {
            bail!(
                "the signed result ran by the policy at {}, and the run by the one at {}",
                self.base,
                named(of.bases)
            );
        }
        if let Some(since) = self.since.as_ref().filter(|s| !of.sinces.contains(s)) {
            bail!(
                "the signed result takes the affected checks against {since}, and the run \
                 against {}",
                named(of.sinces)
            );
        }
        Ok(())
    }

    /// Each result, as the end of a pool's run takes it.
    pub fn signed(&self) -> Vec<SignedResult> {
        self.run
            .results
            .iter()
            .map(|r| SignedResult {
                check: r.check.clone(),
                outcome: r.outcome,
                replayed: r.replayed,
            })
            .collect()
    }

    /// What the run came to for each check with nothing signed.
    pub fn unsigned(&self) -> Unsigned {
        let planned_none = self.run.results.is_empty()
            && self.left.is_empty()
            && self.missing.is_empty()
            && self.failed_by.is_empty()
            && !self.timed_out;
        match &self.unstarted {
            Some(Unstarted::Settings(refused)) => Unsigned::Settings(refused.clone()),
            Some(Unstarted::Failed(_)) => Unsigned::Uncounted,
            None if planned_none => Unsigned::PlannedNone,
            None => Unsigned::Uncounted,
        }
    }

    /// The step that a run which could not start failed at, `start` where it
    /// names none that a job has.
    pub fn failed_start(&self) -> Option<StartFailed> {
        let Some(Unstarted::Failed(f)) = &self.unstarted else {
            return None;
        };
        let step = StartFailed::OF_A_JOB
            .into_iter()
            .find(|s| *s == f.step)
            .unwrap_or(StartFailed::START);
        Some(StartFailed {
            step: step.into(),
            words: f.words.clone(),
        })
    }

    /// The report that the end of a pool's run reads beside the results:
    /// `None` where the run did not start.
    pub fn report(&self) -> Option<RunReport> {
        if self.unstarted.is_some() {
            return None;
        }
        let held = self.run.held.clone().unwrap_or_default();
        let claims = &self.run.claims;
        let tasks = self.run.results.iter().map(|r| TaskResult {
            task: r.check.clone(),
            hash: r.key.clone(),
            outcome: r.outcome,
            source: match r.replayed {
                true => Source::Replayed { from_run_at: None },
                false => Source::Ran {
                    host: self.run.claim.clone().unwrap_or_default(),
                },
            },
            took_ms: r.took_ms,
            attempts: r.attempts,
            tests: None,
            figures: r.figures.clone(),
        });
        Some(RunReport {
            tasks: tasks.collect(),
            executor: Enforced {
                kind: claims.executor.clone(),
                confined: claims.confined,
                processors: None,
                memory: held.memory,
                network: held.network,
                docker: held.docker,
                grant: held.grant,
            },
            missing: self.missing.clone(),
            not_run: self.left.clone(),
            dependencies: Vec::new(),
            failed_by: self.failed_by.clone(),
            timed_out: self.timed_out,
            detail: None,
            kept_out: self.kept_out.clone(),
            never_cached: self.never_cached.clone(),
            refusals_unread: None,
            refused: None,
        })
    }
}

impl ToSign {
    /// Write it in `dir`, as the files that sluice's action signs.
    pub fn write(&self, dir: &Path) -> Result<()> {
        let write = |name: &str, bytes: &[u8]| {
            let path = dir.join(name);
            File::create(&path)
                .and_then(|mut f| f.write_all(bytes))
                .with_context(|| format!("writing {}", path.display()))
        };
        write(crate::job::PREDICATE, &self.predicate)?;
        write(crate::job::PREDICATE_TYPE, RUN_PREDICATE.as_bytes())?;
        write(crate::job::SUBJECTS, self.subjects.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::io::Cursor;

    use sluice_seams::{Refused, RunDetail};

    use crate::signing::statement::Claims;

    const CLAIM: &str = "pool/github/12-4f2c9e1b7a30";
    const PASSED: &str = "aa11";
    const FAILED: &str = "bb22";

    fn rev(c: char) -> Rev {
        Rev::new(String::from(c).repeat(40))
    }

    fn start() -> Start {
        Start {
            claim: CLAIM.into(),
            runner: "ubuntu-24.04".into(),
            run: RunInputs {
                branch: "main".into(),
                base: rev('a'),
                combination: Some("c3".into()),
                revision: rev('b'),
                checks: vec!["#gate".into()],
                since: Some(rev('a')),
                always: Vec::new(),
                system: Some("linux-x64".into()),
                no_replay: false,
            },
        }
    }

    fn task(name: &str, key: &str, outcome: Outcome) -> TaskResult {
        TaskResult {
            task: name.into(),
            hash: key.into(),
            outcome,
            source: Source::Ran {
                host: "runner".into(),
            },
            took_ms: Some(5),
            attempts: Some(1),
            tests: None,
            figures: Default::default(),
        }
    }

    fn report(tasks: Vec<TaskResult>) -> RunReport {
        RunReport {
            tasks,
            executor: Enforced {
                kind: "open".into(),
                confined: false,
                processors: None,
                memory: None,
                network: None,
                docker: false,
                grant: None,
            },
            missing: Vec::new(),
            not_run: Vec::new(),
            dependencies: Vec::new(),
            failed_by: Vec::new(),
            timed_out: false,
            detail: Some(RunDetail::default()),
            kept_out: Vec::new(),
            never_cached: Vec::new(),
            refusals_unread: None,
            refused: None,
        }
    }

    fn run(results: Vec<RunResult>) -> Run {
        Run {
            results,
            claims: Claims {
                executor: "open".into(),
                confined: false,
                system: "linux-x64".into(),
            },
            branch: "main".into(),
            combination: rev('b'),
            claim: Some(CLAIM.into()),
            at: "2026-12-25T12:00:00Z".into(),
            held: None,
        }
    }

    fn proven(tasks: &[&str]) -> Proof {
        Proof {
            proven: tasks.iter().map(|t| t.to_string()).collect(),
            ..Proof::default()
        }
    }

    fn zipped(files: &[(&str, &[u8])]) -> Cursor<Vec<u8>> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (name, bytes) in files {
            zip.start_file(*name, options).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap()
    }

    /// A start's inputs read back as they were sent, and one that is not in
    /// its form is refused by the host that sends it and by the job.
    #[test]
    fn a_run_job_gets_its_inputs_as_they_were_sent() {
        let sent = start().inputs().unwrap();
        let read = Start::read(&sent["claim"], &sent["runner"], &sent["run"]).unwrap();
        assert_eq!(read, start());
        // A gate that names no check holds each test the policy names.
        let mut every = start();
        every.run.checks = Vec::new();
        let sent_every = every.inputs().unwrap();
        let read = Start::read(&every.claim, &every.runner, &sent_every["run"]).unwrap();
        assert_eq!(read, every);

        let refused = |change: fn(&mut Start)| {
            let mut s = start();
            change(&mut s);
            assert!(s.inputs().is_err(), "{s:?}");
            let run = serde_json::to_string(&s.run).unwrap();
            assert!(Start::read(&s.claim, &s.runner, &run).is_err(), "{s:?}");
        };
        refused(|s| s.claim = "studio".into());
        refused(|s| s.run.branch = "--upload-pack=x".into());
        refused(|s| s.run.revision = Rev::new("main"));
        refused(|s| s.run.base = Rev::new("4f2c9e1"));
        refused(|s| s.run.checks = vec!["a:test".into(); CHECKS_MOST + 1]);
        refused(|s| s.run.checks = vec!["a:test\nb:test".into()]);
        let extra = sent["run"].replacen('{', "{\"registry\":\"x\",", 1);
        assert!(Start::read(CLAIM, "ubuntu-24.04", &extra).is_err());
    }

    /// satisfies: `a-pull-requests-head-run-counts-for-no-merge@44a73a522223`:
    /// a job reads its start from the event that started its workflow run,
    /// and one that a pull request's event started is refused, which names
    /// no claim.
    #[test]
    fn the_sign_command_takes_a_claimed_run_alone() {
        crate::in_kit(|kit, _| {
            let file = kit.state().join("event.json");
            let event = |event: Value| {
                fs::write(&file, event.to_string()).unwrap();
                Start::of_event(&file)
            };
            let inputs = start().inputs().unwrap();
            let read = event(serde_json::json!({
                "ref": "refs/heads/main",
                "inputs": inputs,
                "repository": { "full_name": "o/r" },
            }));
            assert_eq!(read.unwrap(), start());

            for other in [
                serde_json::json!({ "action": "opened", "pull_request": { "number": 7 } }),
                serde_json::json!({ "inputs": null }),
                serde_json::json!({ "inputs": { "runner": "ubuntu-24.04", "run": "{}" } }),
            ] {
                let e = format!("{:#}", event(other).unwrap_err());
                assert!(e.contains("only a claimed run is signed"), "{e}");
            }
            assert!(Start::of_event(&kit.state().join("none.json")).is_err());
        })
    }

    /// The run job's report, its proof and its files are one artifact, which
    /// the sign job reads as they were left.
    #[test]
    fn a_run_job_leaves_its_report_and_files_as_one_artifact() {
        crate::in_kit(|kit, _| {
            let left = kit.state().join("left");
            fs::create_dir(&left).unwrap();
            let handed = HandOver {
                claim: CLAIM.into(),
                end: RunEnd::Reported(Box::new(report(vec![task(
                    "a:test",
                    PASSED,
                    Outcome::Pass,
                )]))),
            };
            handed.write(&left).unwrap();
            let document = fs::read(left.join(HAND_OVER)).unwrap();
            let zip = zipped(&[
                (HAND_OVER, &document),
                ("proof/a/b.json", b"{}"),
                ("files/aa11.tar.gz", b"output"),
            ]);
            let into = kit.state().join("into");
            unpack(zip, &into).unwrap();
            assert_eq!(HandOver::read_in(&into, CLAIM).unwrap(), handed);
            assert_eq!(fs::read(into.join("proof/a/b.json")).unwrap(), b"{}");
            assert_eq!(fs::read(into.join("files/aa11.tar.gz")).unwrap(), b"output");
            assert!(HandOver::read_in(&into, "pool/github/13-x").is_err());
        })
    }

    /// A path that leaves the artifact's folder, one that is none of an
    /// artifact's, and a link each refuse the artifact, and nothing is
    /// written beside the folder.
    #[test]
    fn an_artifact_with_a_path_that_leaves_its_folder_is_refused() {
        crate::in_kit(|kit, _| {
            for (i, name) in [
                "../out",
                "files/../../out",
                "files/./x",
                "files//x",
                "/files/x",
                "files\\..\\x",
                "run.sh",
                "files",
                "hand-over.json/x",
            ]
            .into_iter()
            .enumerate()
            {
                let into = kit.state().join(format!("into-{i}"));
                assert!(unpack(zipped(&[(name, b"x")]), &into).is_err(), "{name}");
                assert!(!kit.state().join("out").exists(), "{name}");
            }

            let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
            zip.add_symlink(
                "files/aa11",
                "/etc/hosts",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            let link = zip.finish().unwrap();
            let e = unpack(link, &kit.state().join("link")).unwrap_err();
            assert!(format!("{e:#}").contains("a link"), "{e:#}");
        })
    }

    /// An artifact is taken only into a folder of its own, and only within
    /// its bound, counted as it is unpacked.
    #[test]
    fn an_artifact_past_its_bound_is_refused() {
        crate::in_kit(|kit, _| {
            let files: &[(&str, &[u8])] = &[("files/aa11", b"1234"), ("files/bb22", b"5678")];
            unpack_within(zipped(files), &kit.state().join("held"), 8).unwrap();
            let e = unpack_within(zipped(files), &kit.state().join("past"), 7).unwrap_err();
            assert!(format!("{e:#}").contains("more than 7 bytes"), "{e:#}");
            assert!(unpack(zipped(files), &kit.state().join("held")).is_err());
        })
    }

    /// The sign job keeps a result only of a check that its run held and
    /// whose key the tree bears out, and a file only of a check that ran
    /// and passed. It names each that it leaves out, with why.
    #[test]
    fn a_sign_job_drops_what_the_run_cannot_bear() {
        crate::in_kit(|kit, _| {
            let report = report(vec![
                task("a:test", PASSED, Outcome::Pass),
                task("b:test", FAILED, Outcome::Fail),
                task("c:test", "cc33", Outcome::Pass),
                task("d:test", "dd44", Outcome::Pass),
            ]);
            let proof = Proof {
                refused: vec![Refused {
                    task: "c:test".into(),
                    key: "cc33".into(),
                    why: "the tree gives another key".into(),
                    file: Some("c/in.txt".into()),
                }],
                ..proven(&["a:test", "b:test", "d:test"])
            };
            let (mut results, left) = results_of(&report, &proof, &|t| t != "d:test");
            let kept: Vec<&str> = results.iter().map(|r| r.check.as_str()).collect();
            assert_eq!(kept, ["a:test", "b:test"]);
            let said: Vec<(&str, &str)> = left
                .iter()
                .map(|n| (n.task.as_str(), n.reason.as_str()))
                .collect();
            assert_eq!(
                said,
                [
                    ("c:test", "the tree gives another key"),
                    ("d:test", "its run did not hold it"),
                ]
            );
            let files: Vec<Option<&str>> = left.iter().map(|n| n.file.as_deref()).collect();
            assert_eq!(files, [Some("c/in.txt"), None]);

            let files = kit.state().join("files");
            fs::create_dir_all(files.join("aa11.d")).unwrap();
            for name in ["aa11.tar.gz", "aa11-x", "bb22.tar.gz", "cc33", "run.sh"] {
                fs::write(files.join(name), b"abc").unwrap();
            }
            std::os::unix::fs::symlink("/etc/hosts", files.join("aa11.link")).unwrap();
            let dropped = keep_files(&files, &mut results).unwrap();
            assert_eq!(dropped.len(), 6, "{dropped:?}");
            assert_eq!(fs::read_dir(&files).unwrap().count(), 1);
            assert_eq!(
                results[0].files,
                BTreeMap::from([(
                    "aa11.tar.gz".to_string(),
                    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".to_string()
                )])
            );
            assert!(results[1].files.is_empty(), "a failed check has no file");
            assert!(keep_files(&kit.state().join("none"), &mut results)
                .unwrap()
                .is_empty());
        })
    }

    /// A task that failed a check of the run is kept as the fail that it
    /// is, and one that failed nothing the run held is not.
    #[test]
    fn a_task_that_failed_a_check_is_signed_with_it() {
        let report = RunReport {
            dependencies: vec![
                task("lib:build", "ee55", Outcome::Fail),
                task("x:build", "ff66", Outcome::Fail),
            ],
            failed_by: vec![FailedBy {
                task: "a:test".into(),
                by: vec!["lib:build".into()],
            }],
            ..report(Vec::new())
        };
        let proof = proven(&["lib:build", "x:build"]);
        let (results, left) = results_of(&report, &proof, &|t| t == "a:test");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].check, "lib:build");
        assert_eq!(left[0].task, "x:build");
    }

    /// What the sign job signs reads back whole on the leading host, a fail
    /// and what was left out among it, and only for the run it is of.
    #[test]
    fn a_signed_result_says_what_its_run_came_to() {
        let mut report = report(vec![
            task("a:test", PASSED, Outcome::Pass),
            task("b:test", FAILED, Outcome::Fail),
        ]);
        report.missing = vec!["c:test".into()];
        report.timed_out = true;
        let (results, _) = results_of(&report, &proven(&["a:test", "b:test"]), &|_| true);
        let left = vec![NotRun {
            task: "d:test".into(),
            reason: "w".repeat(REASON_MOST + 1),
            key: None,
            file: None,
        }];
        let signed = SignedRun::reported(run(results), &start().run, left, &report);
        let to_sign = signed.to_sign().unwrap();
        assert_eq!(
            to_sign.subjects,
            "aa11  a:test@linux-x64\nbb22  b:test@linux-x64\n"
        );
        assert_eq!(
            serde_json::from_slice::<SignedRun>(&to_sign.predicate).unwrap(),
            signed
        );
        let read = SignedRun::of_statement(signed.statement().unwrap()).unwrap();
        assert_eq!(read, signed);
        let reason = &read.left[0].reason;
        assert!(reason.chars().count() <= REASON_MOST, "{reason}");
        assert!(reason.ends_with("characters left out)"), "{reason}");
        assert_eq!(read.unsigned(), Unsigned::Uncounted);
        assert_eq!(read.signed()[1].outcome, Outcome::Fail);
        let told = read.report().unwrap();
        assert!(told.timed_out);
        assert_eq!(told.missing, ["c:test"]);

        let revision = rev('b');
        let other = rev('c');
        // On the branch's newest revision, or one that it stood on before.
        let stood_on = [other.clone(), rev('a')];
        let others = [other.clone()];
        let checks = ["#gate".to_string()];
        let of = Of {
            claim: CLAIM,
            branch: "main",
            revision: &revision,
            system: Some("linux-x64"),
            checks: &checks,
            bases: &stood_on,
            sinces: &stood_on,
        };
        read.is_of(&of).unwrap();
        let more = ["#gate".to_string(), "#slow".to_string()];
        let whole = SignedRun {
            checks: more.to_vec(),
            since: None,
            ..read.clone()
        };
        whole.is_of(&of).unwrap();
        for not in [
            Of {
                claim: "pool/github/13-x",
                ..of
            },
            Of {
                branch: "bolt/x",
                ..of
            },
            Of {
                revision: &other,
                ..of
            },
            Of { system: None, ..of },
            Of {
                checks: &more,
                ..of
            },
            Of { checks: &[], ..of },
            Of {
                bases: &others,
                ..of
            },
            Of { sinces: &[], ..of },
            Of {
                sinces: &others,
                ..of
            },
        ] {
            assert!(read.is_of(&not).is_err(), "{not:?}");
        }
    }

    /// A run with no result is signed by its claim, and says whether its
    /// start failed, its tree was refused, or its runner planned nothing.
    #[test]
    fn a_run_with_no_result_is_signed_by_its_claim() {
        let failed = SignedRun::unstarted(
            run(Vec::new()),
            &start().run,
            Unstarted::Failed(FailedStart {
                step: "setup".into(),
                words: "no such release".into(),
            }),
        );
        let refused = SignedRun::unstarted(
            run(Vec::new()),
            &start().run,
            Unstarted::Settings(vec![SettingsRefusal {
                why: "no task has the tag gate".into(),
                ..SettingsRefusal::default()
            }]),
        );
        let planned = SignedRun::reported(
            run(Vec::new()),
            &start().run,
            Vec::new(),
            &report(Vec::new()),
        );
        for signed in [&failed, &refused, &planned] {
            let to_sign = signed.to_sign().unwrap();
            assert!(to_sign.subjects.ends_with(&format!("  {CLAIM}\n")));
            let read = SignedRun::of_statement(signed.statement().unwrap()).unwrap();
            assert_eq!(&read, signed);
        }
        assert_eq!(failed.failed_start().unwrap().step, StartFailed::SETUP);
        assert!(failed.report().is_none());
        assert!(matches!(refused.unsigned(), Unsigned::Settings(r) if r.len() == 1));
        assert!(refused.failed_start().is_none());
        assert_eq!(planned.unsigned(), Unsigned::PlannedNone);
    }

    /// A statement whose subjects are not its results, or that holds results
    /// of a run that did not start, is no result; and one past its bound is
    /// not signed.
    #[test]
    fn a_statement_out_of_its_form_is_no_result() {
        let all = report(vec![task("a:test", PASSED, Outcome::Pass)]);
        let (results, _) = results_of(&all, &proven(&["a:test"]), &|_| true);
        let signed = SignedRun::reported(run(results), &start().run, Vec::new(), &all);

        let mut other = signed.statement().unwrap();
        other["subject"][0]["digest"]["sha256"] = "00".into();
        assert!(SignedRun::of_statement(other).is_err());

        let mut both = signed.clone();
        both.unstarted = Some(Unstarted::Settings(Vec::new()));
        assert!(both.to_sign().is_err());

        let mut emptied = signed.statement().unwrap();
        emptied["predicate"]["results"] = serde_json::json!([]);
        assert!(SignedRun::of_statement(emptied).is_err());

        let mut large = signed;
        large.missing = vec!["m".repeat(100); STATEMENT_MOST / 100];
        assert!(large.to_sign().is_err());
    }
}
