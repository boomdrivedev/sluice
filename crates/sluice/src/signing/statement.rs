//! A run's results as an in-toto statement (v1) of in-toto's own kind for a
//! run of checks, its Test Result
//! (`every-record-a-signer-signs-is-a-kind-from-in-totos-catalogue@f002c5157e5b`).
//!
//! Each check is a subject, named `<check>@<system>` with the task runner's
//! key as its digest, and each file that the check made is one more, right
//! after it. `passedTests` and `failedTests` name the checks that ran; one
//! that was replayed is in neither, and its subject says so. The combination
//! and the executor are the two entries of `configuration`. What a Test
//! Result has no field for is in the annotations of the entry or the subject
//! that it is about.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{anyhow, bail, Context, Result};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use sluice_core::records::RecordedTests;
use sluice_seams::too_large::ResultTooLarge;
use sluice_seams::{CheckFigures, Network, Outcome, Rev};

use super::address::Address;
use super::dsse::{Envelope, IN_TOTO};

pub const STATEMENT_TYPE: &str = "https://in-toto.io/Statement/v1";

/// The kind of statement that a run's is.
pub const TEST_RESULT: &str = "https://in-toto.io/attestation/test-result/v0.1";

/// The entries of `configuration`: the revision under test, and what ran the
/// checks.
const COMBINATION: &str = "combination";
const EXECUTOR: &str = "executor";

/// `result` of a run in which each check passed, and of any other.
const PASSED: &str = "PASSED";
const FAILED: &str = "FAILED";

/// The most bytes that a statement's JSON holds, so that its base64 fits in
/// one event of the store, of 900,000, beside what a publish that carries it
/// adds.
pub const MOST_BYTES: usize = 400_000;

/// The most flaky tests that a result names. Their names tell a reader and
/// decide nothing. The failed ones are named whole: whether each is on the
/// list of quarantined tests decides the check.
pub const MOST_FLAKY: usize = 50;

/// A run's statement as it is signed. A member that sluice does not know is
/// passed over, as in-toto's rules for a reader say.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Statement {
    #[serde(rename = "_type")]
    type_: String,
    subject: Vec<Subject>,
    predicate_type: String,
    predicate: TestResult,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Subject {
    name: String,
    digest: Sha256,
    #[serde(default, skip_serializing_if = "is_default")]
    annotations: Observed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Sha256 {
    sha256: String,
}

/// What a run says of a check beside its outcome, in its subject's
/// annotations.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Observed {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    replayed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    took_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    attempts: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tests: Option<RecordedTests>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    flaky_test_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cpu_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    peak_memory_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unmeasured: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    run_cpu_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    run_peak_memory_bytes: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TestResult {
    result: String,
    configuration: Vec<Entry>,
    #[serde(default)]
    passed_tests: Vec<String>,
    #[serde(default)]
    warned_tests: Vec<String>,
    #[serde(default)]
    failed_tests: Vec<String>,
}

/// An entry of `configuration`, a resource descriptor of in-toto's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    #[serde(default)]
    name: String,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    digest: Map<String, Value>,
    /// Its bytes, as base64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    content: Option<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    annotations: Map<String, Value>,
}

/// The annotations of the combination's entry.
#[derive(Serialize, Deserialize)]
struct OfCombination {
    branch: String,
}

/// The annotations of the executor's entry that every run's statement has.
#[derive(Serialize, Deserialize)]
struct OfExecutor {
    /// Null for a repository with no address, and never left out.
    #[serde(deserialize_with = "said")]
    repository: Option<Address>,
    platform: String,
    /// The policy's own name for the system, absent where the run was on
    /// none that the policy names.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    system: String,
    confined: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    memory_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    network: Option<Network>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    docker: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    grant: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    claim: Option<String>,
    at: String,
}

/// A member that may be null and may not be left out, which serde would read
/// as null.
fn said<'de, D: Deserializer<'de>>(member: D) -> Result<Option<Address>, D::Error> {
    Option::deserialize(member)
}

/// One run of a combination's checks on one system: what it observed and
/// what its signer claims of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// The address of the repository that it is a run of, as its signer read
    /// it; `None` where the repository has none. One key can sign for many
    /// repositories, so a reader counts a run of its own alone
    /// ([`Run::is_of_repository`]).
    pub repository: Option<Address>,
    pub results: Vec<RunResult>,
    pub claims: Claims,
    /// The system that the run was on, by Nix's name for it, such as
    /// `x86_64-linux`, which a reader outside the repository knows.
    pub platform: String,
    pub branch: String,
    pub combination: Rev,
    /// The claim it ran under; `None` for a run on a pull request's head
    /// or a session's.
    pub claim: Option<String>,
    /// When it finished, RFC 3339, as the signer's host read its clock.
    pub at: String,
    /// What the executor held the run to beyond its claims; `None` where it
    /// held it to nothing.
    pub held: Option<Held>,
}

/// What the executor held a run to beyond the claims, each absent where
/// it held none: its memory, network, container engine and grant
/// (`a-run-is-recorded-with-what-its-executor-enforced`). It is what the
/// executor observed, as the system is, so it needs no allowance of the
/// signer's, and a signed result's limits and grant are read from it
/// alone. One statement holds one executor's limits and grant.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// The most memory the run could use, in bytes.
    pub memory: Option<u64>,
    /// The network the executor held the run to.
    pub network: Option<Network>,
    /// The run could reach the host's container engine.
    pub docker: bool,
    /// What the executor let the run reach.
    pub grant: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunResult {
    pub check: String,
    pub key: String,
    pub outcome: Outcome,
    /// Answered from the task runner's cache, not run: no observation of
    /// the signer's, which counts only through a pass signed for its key
    /// (`a-replay-counts-only-through-a-trusted-pass-for-its-key`).
    pub replayed: bool,
    /// Each file the check made, by its name, the check's key alone or
    /// followed by `.` and an ending, with the SHA-256 of its bytes. Only
    /// a result that ran and passed names any
    /// (`a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`).
    pub files: BTreeMap<String, String>,
    /// How long the task runner says it took, in milliseconds, and how
    /// often it tried it. Shown with the result; no verifier or verdict
    /// reads them (`a-runners-own-figures-are-shown-and-never-read`).
    pub took_ms: Option<u64>,
    pub attempts: Option<u32>,
    /// What the task's test report said of its tests, signed with the
    /// outcome: the tests that failed and were flaky, or why it was unread
    /// (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).
    /// `None` for a replay and a task with no report.
    pub tests: Option<RecordedTests>,
    /// What the check's processes measured as it ran, its CPU time and its
    /// peak memory, or why they were not, signed beside its time; none for
    /// a replay. No verifier or verdict reads them
    /// (`a-runners-own-figures-are-shown-and-never-read@15463dbdf7a0`).
    pub figures: CheckFigures,
    /// How many tests were flaky, where `tests` names the first
    /// [`MOST_FLAKY`] of them alone.
    pub flaky_test_count: Option<u64>,
}

/// What the signer claims of the run; each counts only when the policy
/// lets the signer make it (`a-claim-counts-only-when-its-signer-may-make-it`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claims {
    /// The executor's kind.
    pub executor: String,
    pub confined: bool,
    pub system: String,
}

impl Statement {
    /// The statement of `run`: a subject for each result, followed by one for
    /// each file it names, in the byte order of their names. Refused where the
    /// run is in no form that a statement holds.
    pub fn of(run: &Run) -> Result<Statement> {
        run.checked()?;
        Statement::written(run)
    }

    /// [`Statement::of`], whatever the run says.
    fn written(run: &Run) -> Result<Statement> {
        let mut subject = Vec::new();
        let (mut passed, mut failed) = (Vec::new(), Vec::new());
        for r in &run.results {
            let name = format!("{}@{}", r.check, run.claims.system);
            match r.outcome {
                _ if r.replayed => {}
                Outcome::Pass => passed.push(name.clone()),
                Outcome::Fail => failed.push(name.clone()),
            }
            subject.push(Subject {
                annotations: Observed::of(r),
                ..Subject::of(&name, &r.key)
            });
            subject.extend(r.files.iter().map(|(name, sha)| Subject::of(name, sha)));
        }
        // A statement needs a subject.
        if run.results.is_empty() {
            subject.extend(run.claim.as_deref().map(Subject::of_claim));
        }
        let all_passed = failed.is_empty() && !run.results.is_empty();
        let held = run.held.clone().unwrap_or_default();
        let combination = Entry {
            name: COMBINATION.into(),
            digest: annotations(&BTreeMap::from([("gitCommit", &run.combination)]))?,
            content: None,
            annotations: annotations(&OfCombination {
                branch: run.branch.clone(),
            })?,
        };
        let executor = Entry {
            name: EXECUTOR.into(),
            digest: Map::new(),
            content: Some(STANDARD.encode(&run.claims.executor)),
            annotations: annotations(&OfExecutor {
                repository: run.repository.clone(),
                platform: run.platform.clone(),
                system: run.claims.system.clone(),
                confined: run.claims.confined,
                memory_bytes: held.memory,
                network: held.network,
                docker: held.docker,
                grant: held.grant,
                claim: run.claim.clone(),
                at: run.at.clone(),
            })?,
        };
        Ok(Statement {
            type_: STATEMENT_TYPE.into(),
            subject,
            predicate_type: TEST_RESULT.into(),
            predicate: TestResult {
                result: if all_passed { PASSED } else { FAILED }.into(),
                configuration: vec![combination, executor],
                passed_tests: passed,
                warned_tests: Vec::new(),
                failed_tests: failed,
            },
        })
    }

    /// An unsigned envelope of the statement, which every signature is made
    /// over. A statement past [`MOST_BYTES`] is refused here, before anybody
    /// signs it, naming its size and the check that takes most of it, as a
    /// [`ResultTooLarge`].
    pub fn envelope(&self) -> Result<Envelope> {
        let body = serde_json::to_vec(self)?;
        if body.len() > MOST_BYTES {
            return Err(ResultTooLarge(self.too_large(body.len())?).into());
        }
        Ok(Envelope::new(IN_TOTO, &body))
    }

    /// Whether it is within [`MOST_BYTES`]. One that does not write is told
    /// by its envelope.
    pub fn fits(&self) -> bool {
        serde_json::to_vec(self).map_or(true, |body| body.len() <= MOST_BYTES)
    }

    /// Why the statement, of `bytes`, is not signed.
    fn too_large(&self, bytes: usize) -> Result<String> {
        let mut largest = (0, "");
        let mut checks = 0;
        for s in &self.subject {
            if let Some((check, _)) = s.name.rsplit_once('@') {
                checks += 1;
                largest = largest.max((serde_json::to_vec(s)?.len(), check));
            }
        }
        let (of_it, check) = largest;
        Ok(format!(
            "the results of {checks} check{} make a statement of {bytes} bytes, and one of \
             more than {MOST_BYTES} is not signed: {check} alone takes {of_it}",
            if checks == 1 { "" } else { "s" }
        ))
    }

    /// The statement that an envelope holds.
    pub fn from_envelope(e: &Envelope) -> Result<Statement> {
        let body = e.payload_of(IN_TOTO)?;
        let body = serde_json::from_slice(&body).context("the envelope holds no statement")?;
        Statement::read(body)
    }

    /// `statement`, where it is of the kind that a run's is. What it says of
    /// the run is [`Statement::run`]'s to read.
    pub fn read(statement: Value) -> Result<Statement> {
        for (member, wanted) in [("_type", STATEMENT_TYPE), ("predicateType", TEST_RESULT)] {
            let found = &statement[member];
            if found != wanted {
                bail!("the statement's {member} is {found}, not {wanted}, a run's");
            }
        }
        serde_json::from_value(statement).context("the statement is no Test Result")
    }

    /// The run that it states. Refused where its subjects, its lists and what
    /// it says of the files do not say one thing, so that none can say what
    /// another does not.
    pub fn run(&self) -> Result<Run> {
        let combination = self.entry(COMBINATION)?;
        let revision = combination.digest.get("gitCommit").and_then(Value::as_str);
        let revision = revision.ok_or_else(|| anyhow!("{COMBINATION} names no gitCommit"))?;
        let on: OfCombination = said_by(combination)?;
        let executor = self.entry(EXECUTOR)?;
        let kind = executor.content.as_deref().unwrap_or_default();
        let kind = STANDARD.decode(kind).ok().map(String::from_utf8);
        let Some(Ok(kind)) = kind else {
            bail!("the content of {EXECUTOR} is no executor's kind in base64");
        };
        let of: OfExecutor = said_by(executor)?;
        let held = Held {
            memory: of.memory_bytes,
            network: of.network,
            docker: of.docker,
            grant: of.grant,
        };
        let of_claim = of.claim.as_deref().map(Subject::of_claim);
        let results = match &self.subject[..] {
            [only] if of_claim.as_ref() == Some(only) => Vec::new(),
            subjects => self.results(subjects, &of.system)?,
        };
        let run = Run {
            repository: of.repository,
            results,
            claims: Claims {
                executor: kind,
                confined: of.confined,
                system: of.system,
            },
            platform: of.platform,
            branch: on.branch,
            combination: Rev::new(revision),
            claim: of.claim,
            at: of.at,
            held: (held != Held::default()).then_some(held),
        };
        run.checked()?;
        let again = Statement::written(&run)?;
        if again.subject != self.subject {
            bail!("the statement's subjects are not its checks and their files");
        }
        let (said, runs) = (&self.predicate, &again.predicate);
        if !said.warned_tests.is_empty()
            || sorted(&said.passed_tests) != sorted(&runs.passed_tests)
            || sorted(&said.failed_tests) != sorted(&runs.failed_tests)
        {
            bail!("the statement's lists of tests are not the outcomes of its checks");
        }
        if said.result != runs.result {
            bail!(
                "the statement's result is {}, and its checks make it {}",
                said.result,
                runs.result
            );
        }
        Ok(run)
    }

    /// The results that `subjects` hold: a check for each that has an `@`,
    /// which no name of a file has, and the files of the check before it.
    fn results(&self, subjects: &[Subject], system: &str) -> Result<Vec<RunResult>> {
        let listed = |list: &[String], name: &str| list.iter().any(|n| n == name);
        let mut results: Vec<RunResult> = Vec::new();
        for s in subjects {
            let Some((check, on)) = s.name.rsplit_once('@') else {
                let Some(made_by) = results.last_mut() else {
                    bail!("the file {:?} comes before any check", s.name);
                };
                made_by
                    .files
                    .insert(s.name.clone(), s.digest.sha256.clone());
                continue;
            };
            if on != system {
                bail!("{check} is on {on:?}, and {EXECUTOR} says the run was on {system:?}");
            }
            let outcome = if listed(&self.predicate.failed_tests, &s.name) {
                Outcome::Fail
            } else if s.annotations.replayed || listed(&self.predicate.passed_tests, &s.name) {
                Outcome::Pass
            } else {
                bail!("{} has no outcome and is not marked replayed", s.name);
            };
            results.push(
                s.annotations
                    .clone()
                    .result(check, &s.digest.sha256, outcome),
            );
        }
        Ok(results)
    }

    /// The one entry of `configuration` named `name`.
    fn entry(&self, name: &str) -> Result<&Entry> {
        let mut named = self
            .predicate
            .configuration
            .iter()
            .filter(|e| e.name == name);
        match (named.next(), named.next()) {
            (Some(entry), None) => Ok(entry),
            (None, _) => bail!("the statement's configuration has no {name}"),
            _ => bail!("the statement's configuration has more than one {name}"),
        }
    }

    /// The statement with each member of `beside` in the executor's
    /// annotations, where [`Statement::beside`] reads them.
    pub fn with(mut self, beside: &impl Serialize) -> Result<Statement> {
        let beside = annotations(beside)?;
        for entry in &mut self.predicate.configuration {
            if entry.name == EXECUTOR {
                entry.annotations.extend(beside.clone());
            }
        }
        Ok(self)
    }

    /// What the executor's annotations say of the run beside what [`Run`]
    /// holds.
    pub fn beside<T: DeserializeOwned>(&self) -> Result<T> {
        said_by(self.entry(EXECUTOR)?)
    }

    /// How many subjects it names.
    pub fn subjects(&self) -> usize {
        self.subject.len()
    }
}

/// What the annotations of `entry` say.
fn said_by<T: DeserializeOwned>(entry: &Entry) -> Result<T> {
    serde_json::from_value(Value::Object(entry.annotations.clone()))
        .with_context(|| format!("the annotations of {}", entry.name))
}

/// `said` as annotations: each of its members under its own name.
fn annotations(said: &impl Serialize) -> Result<Map<String, Value>> {
    match serde_json::to_value(said)? {
        Value::Object(members) => Ok(members),
        other => bail!("{other} is no set of annotations"),
    }
}

fn sorted(names: &[String]) -> Vec<&String> {
    let mut names: Vec<&String> = names.iter().collect();
    names.sort();
    names
}

fn is_default<T: Default + PartialEq>(of: &T) -> bool {
    *of == T::default()
}

impl Observed {
    fn of(r: &RunResult) -> Observed {
        let figures = r.figures.clone();
        Observed {
            replayed: r.replayed,
            took_ms: r.took_ms,
            attempts: r.attempts,
            tests: r.tests.clone(),
            flaky_test_count: r.flaky_test_count,
            cpu_ms: figures.cpu_ms,
            peak_memory_bytes: figures.peak_memory,
            unmeasured: figures.unmeasured,
            run_cpu_ms: figures.run_cpu_ms,
            run_peak_memory_bytes: figures.run_peak_memory,
        }
    }

    /// The result of `check` under `key` that came to `outcome`, of which
    /// this is the rest.
    fn result(self, check: &str, key: &str, outcome: Outcome) -> RunResult {
        RunResult {
            check: check.into(),
            key: key.into(),
            outcome,
            replayed: self.replayed,
            files: BTreeMap::new(),
            took_ms: self.took_ms,
            attempts: self.attempts,
            tests: self.tests,
            figures: CheckFigures {
                cpu_ms: self.cpu_ms,
                peak_memory: self.peak_memory_bytes,
                unmeasured: self.unmeasured,
                run_cpu_ms: self.run_cpu_ms,
                run_peak_memory: self.run_peak_memory_bytes,
            },
            flaky_test_count: self.flaky_test_count,
        }
    }
}

impl RunResult {
    /// The result with the first [`MOST_FLAKY`] of its flaky tests and their
    /// count, or as it is where it names no more.
    pub fn bounded(mut self) -> RunResult {
        if let Some(RecordedTests::Read { flaky, .. }) = &mut self.tests {
            if flaky.len() > MOST_FLAKY {
                self.flaky_test_count = Some(flaky.len() as u64);
                flaky.truncate(MOST_FLAKY);
            }
        }
        self
    }
}

impl Subject {
    fn of(name: &str, sha256: &str) -> Subject {
        Subject {
            name: name.into(),
            digest: Sha256 {
                sha256: sha256.into(),
            },
            annotations: Observed::default(),
        }
    }

    /// The subject of a run under `claim` with no result: the claim, by the
    /// SHA-256 of its text.
    fn of_claim(claim: &str) -> Subject {
        Subject::of(claim, &super::sha256_hex(claim.as_bytes()))
    }
}

impl Run {
    /// Refuses a run of another repository than the one at `own`, `None` for
    /// one with no address, whoever signed it. Where neither has an address, it
    /// is refused too but where the reading computer's own key signed it,
    /// `by_own_key`.
    pub fn is_of_repository(&self, own: Option<&Address>, by_own_key: bool) -> Result<()> {
        if self.repository.as_ref() != own {
            let named = |at: Option<&Address>| match at {
                Some(at) => format!("the repository {at}"),
                None => "a repository with no address".into(),
            };
            bail!(
                "the signed result is of {}, and not of {}",
                named(self.repository.as_ref()),
                named(own)
            );
        }
        if own.is_none() && !by_own_key {
            bail!(
                "the signed result is of a repository with no address, as this one is, and \
                 another key than this computer's own signed it, so nothing says that the two are \
                 one repository"
            );
        }
        Ok(())
    }

    /// Refuses a run that no statement states: one with a check twice, one
    /// with a replay that did not pass, since a replay is in no list and reads
    /// as a pass, and one whose files are in another form.
    fn checked(&self) -> Result<()> {
        let mut named = BTreeSet::new();
        for r in &self.results {
            if !named.insert(&r.check) {
                bail!("the run holds {} twice", r.check);
            }
            if r.replayed && r.outcome != Outcome::Pass {
                bail!(
                    "{} is a replay that failed, and only a pass is replayed",
                    r.check
                );
            }
        }
        self.files_checked()
    }

    /// Refuses files that no check of the run made, or in another form.
    fn files_checked(&self) -> Result<()> {
        let mut named = BTreeSet::new();
        for r in &self.results {
            for (name, sha256) in &r.files {
                let at = format!("{} names the file {name:?}", r.check);
                if r.outcome != Outcome::Pass {
                    bail!("{at}, and only a check that passed names files");
                }
                if r.replayed {
                    bail!("{at}, and it was replayed: only a check that ran names files");
                }
                if !is_file_of(name, &r.key) {
                    bail!(
                        "{at}, which is not its key {}, alone or followed by \".\" and an \
                         ending, in ASCII letters, digits, \".\", \"_\" and \"-\"",
                        r.key
                    );
                }
                if !is_sha256(sha256) {
                    bail!("{at} with the digest {sha256:?}, not 64 lowercase hex digits");
                }
                if !named.insert(name) {
                    bail!("{at}, which another result of the run names");
                }
            }
        }
        Ok(())
    }
}

/// Whether `name` is a file's of the check whose key is `key`: the key,
/// alone or followed by `.` and an ending.
fn is_file_of(name: &str, key: &str) -> bool {
    let ending = name.strip_prefix(key);
    ending.is_some_and(|e| e.is_empty() || e.strip_prefix('.').is_some_and(|e| !e.is_empty()))
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn is_sha256(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    /// The repository that a run of these tests is of.
    pub fn shop() -> Address {
        Address::parse("https://github.com/acme/shop").unwrap()
    }

    pub fn run() -> Run {
        let build = RunResult {
            check: "cli:build".into(),
            key: "6de6b709".into(),
            outcome: Outcome::Pass,
            replayed: false,
            files: BTreeMap::new(),
            took_ms: Some(2_000),
            attempts: Some(2),
            tests: None,
            figures: Default::default(),
            flaky_test_count: None,
        };
        let test = RunResult {
            check: "cli:test".into(),
            key: "4863a9af".into(),
            outcome: Outcome::Fail,
            took_ms: None,
            attempts: None,
            ..build.clone()
        };
        Run {
            repository: Some(shop()),
            results: vec![build, test],
            claims: Claims {
                executor: "container".into(),
                confined: true,
                system: "linux-x64".into(),
            },
            platform: "x86_64-linux".into(),
            branch: "main".into(),
            combination: Rev::new("c0ffee"),
            claim: Some("main/c3/linux-x64".into()),
            at: "2026-10-19T12:00:00Z".into(),
            held: None,
        }
    }

    /// [`run`] with a third check, answered from the cache.
    fn with_a_replay() -> Run {
        let mut run = run();
        run.results.push(RunResult {
            check: "site:archive".into(),
            key: "f22f0a1d".into(),
            outcome: Outcome::Pass,
            replayed: true,
            took_ms: None,
            attempts: None,
            ..run.results[0].clone()
        });
        run
    }

    fn json_of(run: &Run) -> Value {
        serde_json::to_value(Statement::of(run).unwrap()).unwrap()
    }

    /// `run`, written, put in an envelope and read from it.
    fn read_back(run: &Run) -> Run {
        let envelope = Statement::of(run).unwrap().envelope().unwrap();
        Statement::from_envelope(&envelope).unwrap().run().unwrap()
    }

    /// Why `statement` counts for nothing.
    fn refused(statement: Value) -> String {
        match Statement::read(statement).and_then(|s| s.run()) {
            Ok(run) => panic!("it was read: {run:?}"),
            Err(e) => format!("{e:#}"),
        }
    }

    /// satisfies: `every-record-a-signer-signs-is-a-kind-from-in-totos-catalogue@f002c5157e5b`:
    /// a run is in-toto's Test Result. The checks that ran are in its lists, a
    /// replay is in neither and its subject says so, and the combination and
    /// the executor are its configuration, the executor's with the platform by
    /// Nix's name.
    #[test]
    fn a_run_is_in_totos_test_result() {
        assert_eq!(
            json_of(&with_a_replay()),
            json!({
                "_type": "https://in-toto.io/Statement/v1",
                "subject": [
                    {
                        "name": "cli:build@linux-x64",
                        "digest": { "sha256": "6de6b709" },
                        "annotations": { "took_ms": 2000, "attempts": 2 },
                    },
                    { "name": "cli:test@linux-x64", "digest": { "sha256": "4863a9af" } },
                    {
                        "name": "site:archive@linux-x64",
                        "digest": { "sha256": "f22f0a1d" },
                        "annotations": { "replayed": true },
                    },
                ],
                "predicateType": "https://in-toto.io/attestation/test-result/v0.1",
                "predicate": {
                    "result": "FAILED",
                    "configuration": [
                        {
                            "name": "combination",
                            "digest": { "gitCommit": "c0ffee" },
                            "annotations": { "branch": "main" },
                        },
                        {
                            "name": "executor",
                            "content": "Y29udGFpbmVy",
                            "annotations": {
                                "repository": "https://github.com/acme/shop",
                                "platform": "x86_64-linux",
                                "system": "linux-x64",
                                "confined": true,
                                "claim": "main/c3/linux-x64",
                                "at": "2026-10-19T12:00:00Z",
                            },
                        },
                    ],
                    "passedTests": ["cli:build@linux-x64"],
                    "warnedTests": [],
                    "failedTests": ["cli:test@linux-x64"],
                },
            })
        );
    }

    /// Whatever a run says reads back as it was: what its executor held it to,
    /// each figure of a check, its tests, a run on no named system, and a run
    /// that found nothing, whose subject is its claim.
    #[test]
    fn a_run_reads_back_whole() {
        let mut every = with_a_replay();
        every.held = Some(Held {
            memory: Some(8 << 30),
            network: Some(Network::Localhost),
            docker: true,
            grant: Some("sb1:0123456789abcdef0123456789abcdef".into()),
        });
        every.results[0].figures = CheckFigures {
            cpu_ms: Some(1),
            peak_memory: Some(2),
            unmeasured: Some("its host hid them".into()),
            run_cpu_ms: Some(3),
            run_peak_memory: Some(4),
        };
        every.results[1].tests = Some(RecordedTests::Read {
            failed: vec!["a".into()],
            flaky: vec!["b".into()],
        });
        every.results[1].flaky_test_count = Some(51);
        let mut unread = run();
        unread.results[0].tests = Some(RecordedTests::Unread { why: "none".into() });
        let mut nowhere = run();
        nowhere.claims.system = String::new();
        nowhere.claim = None;
        let mut nothing = run();
        nothing.results.clear();
        let mut unaddressed = run();
        unaddressed.repository = None;
        for run in [run(), every.clone(), unread, nowhere, nothing, unaddressed] {
            assert_eq!(read_back(&run), run);
        }
        let json = json_of(&every);
        let says = &json["predicate"]["configuration"][1]["annotations"];
        assert_eq!(says["memory_bytes"], 8_589_934_592_u64);
        assert_eq!(says["network"], "localhost");
        assert_eq!(says["docker"], true);
        let of = &json["subject"][0]["annotations"];
        assert_eq!(of["peak_memory_bytes"], 2);
        assert_eq!(of["run_peak_memory_bytes"], 4);
    }

    /// `each-claim-that-timber-signs-names-its-repository-and-its-component@073e6f40211d`,
    /// for sluice's own records: a run counts for the repository that it names
    /// and no other. One of a repository with no address says so with null, as
    /// Timber's records do, and counts for no repository that has one, and in
    /// one that has none by the reader's own key alone.
    #[test]
    fn a_run_is_of_the_one_repository_that_it_names() {
        let at = |text: &str| Address::parse(text).unwrap();
        let site = at("https://github.com/acme/site");
        let of_shop = run();
        of_shop.is_of_repository(Some(&shop()), false).unwrap();
        let cased = at("https://github.com/Acme/Shop");
        of_shop.is_of_repository(Some(&cased), false).unwrap();
        let said = of_shop.is_of_repository(Some(&site), true).unwrap_err();
        assert_eq!(
            said.to_string(),
            "the signed result is of the repository https://github.com/acme/shop, \
             and not of the repository https://github.com/acme/site"
        );
        assert!(of_shop.is_of_repository(None, true).is_err());

        let mut none = run();
        none.repository = None;
        let json = json_of(&none);
        let says = &json["predicate"]["configuration"][1]["annotations"];
        assert_eq!(says.get("repository"), Some(&Value::Null));
        none.is_of_repository(None, true).unwrap();
        let said = none.is_of_repository(None, false).unwrap_err();
        assert!(said.to_string().contains("another key"), "{said}");
        let said = none.is_of_repository(Some(&shop()), true).unwrap_err();
        assert!(said.to_string().contains("no address"), "{said}");
    }

    /// `PASSED` says that each check that ran passed: a run that found
    /// nothing does not say it.
    #[test]
    fn a_result_is_passed_only_where_something_passed() {
        let result = |change: &dyn Fn(&mut Run)| {
            let mut run = with_a_replay();
            change(&mut run);
            json_of(&run)["predicate"]["result"].clone()
        };
        assert_eq!(result(&|_| {}), "FAILED");
        assert_eq!(result(&|r| drop(r.results.remove(1))), "PASSED");
        assert_eq!(result(&|r| drop(r.results.drain(..2))), "PASSED");
        assert_eq!(result(&|r| r.results.clear()), "FAILED");
    }

    /// A field, an annotation, a digest and an entry that sluice does not know
    /// are passed over, as in-toto's rules for a reader say.
    #[test]
    fn what_sluice_does_not_know_is_passed_over() {
        let mut json = json_of(&run());
        json["predicate"]["url"] = json!("https://example.com/runs/1");
        json["subject"][0]["annotations"]["colour"] = json!("green");
        json["subject"][0]["digest"]["sha512"] = json!("00");
        let configuration = json["predicate"]["configuration"].as_array_mut().unwrap();
        configuration[1]["annotations"]["cache"] = json!("warm");
        configuration.push(json!({ "name": "cache", "uri": "https://example.com" }));
        assert_eq!(Statement::read(json).unwrap().run().unwrap(), run());
    }

    /// A statement of exactly the most bytes has an envelope, and one byte
    /// more has none: its refusal names the size and the check that takes
    /// most of it.
    #[test]
    fn a_statement_past_the_most_bytes_is_refused() {
        let sized = |more: usize| {
            let mut run = run();
            run.results[1].tests = Some(RecordedTests::Read {
                failed: vec!["t".repeat(more)],
                flaky: vec![],
            });
            Statement::of(&run).unwrap()
        };
        let bytes = |s: &Statement| serde_json::to_vec(s).unwrap().len();
        let fits = MOST_BYTES - bytes(&sized(0));
        let most = sized(fits);
        assert_eq!(bytes(&most), 400_000);
        let envelope = most.envelope().unwrap();
        assert_eq!(envelope.payload.len(), 533_336);

        let said = sized(fits + 1).envelope().unwrap_err().to_string();
        for named in ["2 checks", "cli:test", "400001 bytes", "more than 400000"] {
            assert!(said.contains(named), "{named}: {said}");
        }
        assert!(!said.contains("cli:build"), "{said}");
    }

    /// A signed run that names a file, and its statement decoded.
    pub const SIGNED_RUN: &str = include_str!("../../tests/signing/run-with-files/signed-run.json");
    const STATEMENT: &str = include_str!("../../tests/signing/run-with-files/statement.json");

    fn build_key() -> String {
        "8819760256c2c828f9a1c02b8f9777612e7213963d15f36459b93c95df283a0d".into()
    }

    fn sha(c: char) -> String {
        c.to_string().repeat(64)
    }

    /// [`run`], its passed `cli:build` naming `files`.
    fn run_with(files: &[(&str, &str)]) -> Run {
        let mut run = run();
        run.results[0].files = files
            .iter()
            .map(|(name, sha)| (name.to_string(), sha.to_string()))
            .collect();
        run
    }

    /// `a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`:
    /// a signed run that this code did not write reads with its file and the
    /// file's digest, and is what this code would write of it.
    #[test]
    fn a_run_that_names_its_files_reads_whole() {
        let envelope: Envelope = serde_json::from_str(SIGNED_RUN).unwrap();
        let written: Value = serde_json::from_str(STATEMENT).unwrap();
        let body: Value = serde_json::from_slice(&envelope.body().unwrap()).unwrap();
        assert_eq!(body, written);
        let read = Statement::from_envelope(&envelope).unwrap().run().unwrap();
        let build = &read.results[0];
        assert_eq!(
            (build.check.as_str(), &build.key),
            ("cli:build", &build_key())
        );
        assert_eq!(
            build.files,
            BTreeMap::from([(
                format!("{}.tar.gz", build_key()),
                "e81556d3a54a48b644d8aef915838eb0083fbd34586446d1798344faf6b7407e".to_string()
            )])
        );
        assert!(read.results[1..].iter().all(|r| r.files.is_empty()));
        assert_eq!(json_of(&read), written);
    }

    /// A check's files are subjects right after its own, in the byte order
    /// of their names.
    #[test]
    fn each_file_is_a_subject_after_its_check() {
        // `Z` is before `a` in byte order.
        let (a, z) = (sha('a'), sha('b'));
        let run = run_with(&[("6de6b709.a.tar.gz", &a), ("6de6b709.Z.tar.gz", &z)]);
        let s = Statement::of(&run).unwrap();
        let subjects: Vec<(&str, &str)> = s
            .subject
            .iter()
            .map(|s| (s.name.as_str(), s.digest.sha256.as_str()))
            .collect();
        assert_eq!(
            subjects,
            [
                ("cli:build@linux-x64", "6de6b709"),
                ("6de6b709.Z.tar.gz", z.as_str()),
                ("6de6b709.a.tar.gz", a.as_str()),
                ("cli:test@linux-x64", "4863a9af"),
            ]
        );
        assert_eq!(read_back(&run), run);
    }

    /// A statement whose parts say other than one another, or that lacks one
    /// that a run's has, is refused with what is wrong.
    #[test]
    fn a_statement_that_contradicts_itself_is_refused() {
        type Change<'a> = &'a dyn Fn(&mut Value);
        let lists = "lists of tests are not the outcomes";
        let changes: &[(Change<'_>, &str)] = &[
            (
                &|s| s["predicateType"] = json!("https://slsa.dev/provenance/v1"),
                "slsa.dev/provenance/v1\", not https://in-toto.io/attestation/test-result/v0.1",
            ),
            (&|s| s["_type"] = json!("x"), "the statement's _type is"),
            (
                &|s| s["predicate"]["passedTests"] = json!([]),
                "cli:build@linux-x64 has no outcome",
            ),
            (
                &|s| s["predicate"]["passedTests"] = json!(["cli:build@linux-x64", "x@linux-x64"]),
                lists,
            ),
            (
                &|s| {
                    s["predicate"]["passedTests"] =
                        json!(["cli:build@linux-x64", "cli:test@linux-x64"])
                },
                lists,
            ),
            (
                &|s| {
                    s["predicate"]["passedTests"] =
                        json!(["cli:build@linux-x64", "cli:build@linux-x64"])
                },
                lists,
            ),
            (
                &|s| s["predicate"]["warnedTests"] = json!(["cli:build@linux-x64"]),
                lists,
            ),
            (
                &|s| s["subject"][0]["annotations"] = json!({ "replayed": true }),
                lists,
            ),
            (
                &|s| s["subject"][1]["annotations"] = json!({ "replayed": true }),
                "cli:test is a replay that failed",
            ),
            (
                &|s| s["predicate"]["result"] = json!("PASSED"),
                "result is PASSED, and its checks make it FAILED",
            ),
            (
                &|s| s["subject"][0]["name"] = json!("cli:build@macos-arm64"),
                "cli:build is on \"macos-arm64\"",
            ),
            (
                &|s| s["subject"][1] = s["subject"][0].clone(),
                "the run holds cli:build twice",
            ),
            (
                &|s| s["predicate"]["configuration"][0]["digest"] = json!({}),
                "combination names no gitCommit",
            ),
            (
                &|s| s["predicate"]["configuration"][1]["name"] = json!("host"),
                "configuration has no executor",
            ),
            (
                &|s| {
                    let configuration = s["predicate"]["configuration"].as_array_mut().unwrap();
                    configuration.push(configuration[0].clone());
                },
                "more than one combination",
            ),
            (
                &|s| {
                    let executor = &mut s["predicate"]["configuration"][1];
                    executor["annotations"]
                        .as_object_mut()
                        .unwrap()
                        .remove("platform");
                },
                "missing field `platform`",
            ),
            (
                &|s| {
                    let executor = &mut s["predicate"]["configuration"][1];
                    executor["annotations"]
                        .as_object_mut()
                        .unwrap()
                        .remove("repository");
                },
                "missing field `repository`",
            ),
            (
                &|s| {
                    let executor = &mut s["predicate"]["configuration"][1];
                    executor["annotations"]["repository"] = json!("acme/shop");
                },
                "no address of a repository",
            ),
            (&|s| s["subject"] = json!([]), "subjects are not"),
        ];
        for (change, why) in changes {
            let mut statement = json_of(&run());
            change(&mut statement);
            let said = refused(statement);
            assert!(said.contains(why), "{why:?} is not in {said:?}");
        }
    }

    /// The subjects of a run's files are held to their check and their order.
    #[test]
    fn a_files_subject_out_of_its_place_is_refused() {
        let named = || json_of(&run_with(&[("6de6b709.tar.gz", &sha('a'))]));
        let says = |change: &dyn Fn(&mut Vec<Value>), why: &str| {
            let mut s = named();
            change(s["subject"].as_array_mut().unwrap());
            let said = refused(s);
            assert!(said.contains(why), "{why:?} is not in {said:?}");
        };
        let notes = json!({ "name": "notes.txt", "digest": { "sha256": sha('c') } });
        says(&|s| s.insert(1, notes.clone()), "\"notes.txt\"");
        says(&|s| s.push(notes.clone()), "\"notes.txt\"");
        says(&|s| s.swap(0, 1), "comes before any check");
        says(&|s| s.insert(1, s[1].clone()), "subjects are not");
        // Its file, after another check's subject.
        says(&|s| s.swap(1, 2), "cli:test names the file");

        // With no subject of a file it is a run that names none: a result
        // says which files a check made, and nothing beside it says that it
        // made one. The signature is over the subjects, so only the signer
        // can leave one out.
        let mut none = named();
        none["subject"].as_array_mut().unwrap().remove(1);
        assert_eq!(Statement::read(none).unwrap().run().unwrap(), run());
    }

    /// The push comes after the signature, so a signed run says nothing of it,
    /// with files or without. One that does say `pushed` reads as if it did
    /// not: whether its files were pushed is on the record of its end alone.
    #[test]
    fn a_signed_run_says_nothing_of_its_push() {
        for run in [run(), run_with(&[("6de6b709.tar.gz", &sha('a'))])] {
            let mut json = json_of(&run);
            assert!(!json.to_string().contains("pushed"), "{json}");
            for pushed in [true, false] {
                let executor = &mut json["predicate"]["configuration"][1];
                executor["annotations"]["pushed"] = pushed.into();
                assert_eq!(Statement::read(json.clone()).unwrap().run().unwrap(), run);
            }
        }
    }

    /// `a-run-ends-with-the-push-of-its-cache-entries`: files in another form,
    /// files of a check that did not run and pass, and a file named twice are
    /// refused, though the subjects agree with the results.
    #[test]
    fn files_in_another_form_are_refused() {
        let good = sha('a');
        let says = |run: Run, words: &[&str]| {
            let written = serde_json::to_value(Statement::written(&run).unwrap()).unwrap();
            let unsigned = format!("{:#}", Statement::of(&run).unwrap_err());
            for said in [refused(written), unsigned] {
                for w in words {
                    assert!(said.contains(w), "{w:?} is not in {said:?}");
                }
            }
        };
        // Its key alone is a name.
        read_back(&run_with(&[("6de6b709", &good)]));
        for name in [
            "4863a9af.tar.gz",
            "6de6b709/web.js",
            "6de6b709.d/web.js",
            "6de6b709.",
            "6de6b709.tar gz",
            "6de6b709-web",
            "6de6b709.é",
        ] {
            says(
                run_with(&[(name, &good)]),
                &["cli:build", &format!("{name:?}"), "is not its key 6de6b709"],
            );
        }
        for digest in ["", &good[1..], &sha('A'), &sha('g'), &format!("{good}a")] {
            says(
                run_with(&[("6de6b709.tar.gz", digest)]),
                &["cli:build", "6de6b709.tar.gz", "64 lowercase hex digits"],
            );
        }

        let file = |name: &str| BTreeMap::from([(name.to_string(), sha('a'))]);
        let mut failed = run_with(&[]);
        failed.results[1].files = file("4863a9af.tar.gz");
        says(failed, &["cli:test", "4863a9af.tar.gz", "that passed"]);
        let mut replayed = run_with(&[("6de6b709.tar.gz", &good)]);
        replayed.results[0].replayed = true;
        says(replayed, &["cli:build", "6de6b709.tar.gz", "replayed"]);
        let mut twice = run_with(&[("6de6b709.tar.gz", &good)]);
        twice.results[1] = RunResult {
            check: "cli:dist".into(),
            ..twice.results[0].clone()
        };
        says(twice, &["cli:dist", "6de6b709.tar.gz", "another result"]);
    }
}
