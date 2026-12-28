//! A run's results as an in-toto statement (v1): one subject per check
//! and system, named `<check>@<system>` with the task runner's key as its
//! digest, each followed by one per file the check's result names, and a
//! predicate holding each outcome and the claims the signer makes of the
//! run. It says nothing of a push, which comes after the signature.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sluice_core::records::RecordedTests;
use sluice_seams::too_large::ResultTooLarge;
use sluice_seams::{Network, Outcome, Rev};

use super::dsse::{Envelope, IN_TOTO};

pub const STATEMENT_TYPE: &str = "https://in-toto.io/Statement/v1";

/// What a run's predicate is.
pub const RUN_PREDICATE: &str = "https://agentplot.github.io/sluice/run/v1";

/// The most bytes that a statement's JSON holds, so that its base64 fits in
/// one event of the store, of 900,000, beside what a publish that carries it
/// adds.
pub const MOST_BYTES: usize = 400_000;

/// The most flaky tests that a result names. Their names tell a reader and
/// decide nothing. The failed ones are named whole: whether each is on the
/// list of quarantined tests decides the check.
pub const MOST_FLAKY: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Statement {
    #[serde(rename = "_type")]
    pub type_: String,
    pub subject: Vec<Subject>,
    pub predicate_type: String,
    pub predicate: Run,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subject {
    pub name: String,
    pub digest: BTreeMap<String, String>,
}

/// The run's predicate: what it observed and what its signer claims of
/// it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub results: Vec<RunResult>,
    pub claims: Claims,
    pub branch: String,
    pub combination: Rev,
    /// The claim it ran under; `None` for a run on a pull request's head
    /// or a session's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claim: Option<String>,
    /// When it finished, RFC 3339, as the signer's host read its clock.
    pub at: String,
    /// What the executor held the run to beyond its claims; `None` on a
    /// statement signed before sluice recorded it, whose results read with
    /// no limits and no grant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<Held>,
}

/// What the executor held a run to beyond the claims, each absent where
/// it held none: its memory, network, container engine and grant
/// (`a-run-is-recorded-with-what-its-executor-enforced`). It is what the
/// executor observed, as the system is, so it needs no allowance of the
/// signer's, and a signed result's limits and grant are read from it
/// alone. One statement holds one executor's limits and grant.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// The most memory the run could use, in bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<u64>,
    /// The network the executor held the run to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<Network>,
    /// The run could reach the host's container engine.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub docker: bool,
    /// What the executor let the run reach.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grant: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunResult {
    pub check: String,
    pub key: String,
    pub outcome: Outcome,
    /// Answered from the task runner's cache, not run: no observation of
    /// the signer's, which counts only through a pass signed for its key
    /// (`a-replay-counts-only-through-a-trusted-pass-for-its-key`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub replayed: bool,
    /// Each file the check made, by its name, the check's key alone or
    /// followed by `.` and an ending, with the SHA-256 of its bytes. Only
    /// a result that ran and passed names any
    /// (`a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, String>,
    /// How long the task runner says it took, in milliseconds, and how
    /// often it tried it. Shown with the result; no verifier or verdict
    /// reads them (`a-runners-own-figures-are-shown-and-never-read`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub took_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempts: Option<u32>,
    /// What the task's test report said of its tests, signed with the
    /// outcome: the tests that failed and were flaky, or why it was unread
    /// (`a-flaky-test-is-quarantined-by-the-gate-and-keeps-running@5fbb3f7f0039`).
    /// `None` for a replay, a task with no report, and every statement
    /// signed before tests were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tests: Option<RecordedTests>,
    /// What the check's processes measured as it ran, its CPU time and its
    /// peak memory, or why they were not, signed beside its time; none for
    /// a replay. No verifier or verdict reads them
    /// (`a-runners-own-figures-are-shown-and-never-read@15463dbdf7a0`).
    #[serde(flatten)]
    pub figures: sluice_seams::CheckFigures,
    /// How many tests were flaky, where `tests` names the first
    /// [`MOST_FLAKY`] of them alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flaky_test_count: Option<u64>,
}

/// What the signer claims of the run; each counts only when the policy
/// lets the signer make it (`a-claim-counts-only-when-its-signer-may-make-it`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claims {
    /// The executor's kind.
    pub executor: String,
    pub confined: bool,
    pub system: String,
}

impl Statement {
    /// The statement of one run's results on `claims.system`: a subject for
    /// each result, followed by one for each file it names, in the byte
    /// order of their names.
    pub fn of(run: Run) -> Statement {
        let subject = run
            .results
            .iter()
            .flat_map(|r| {
                let check = format!("{}@{}", r.check, run.claims.system);
                std::iter::once(Subject::of(&check, &r.key))
                    .chain(r.files.iter().map(|(name, sha)| Subject::of(name, sha)))
            })
            .collect();
        Statement {
            type_: STATEMENT_TYPE.into(),
            subject,
            predicate_type: RUN_PREDICATE.into(),
            predicate: run,
        }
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
        for r in &self.predicate.results {
            largest = largest.max((serde_json::to_vec(r)?.len(), r.check.as_str()));
        }
        let (of_it, check) = largest;
        let checks = self.predicate.results.len();
        Ok(format!(
            "the results of {checks} check{} make a statement of {bytes} bytes, and one of \
             more than {MOST_BYTES} is not signed: {check} alone takes {of_it}",
            if checks == 1 { "" } else { "s" }
        ))
    }

    /// The statement an envelope holds, checked for being a run's: its
    /// files in the form a run's take, no word of a push, and its subjects
    /// exactly its results on its system and their files, so neither can
    /// say what the other does not.
    pub fn from_envelope(e: &Envelope) -> Result<Statement> {
        let body = e.payload_of(IN_TOTO)?;
        let s: Value =
            serde_json::from_slice(&body).context("the envelope holds no in-toto statement")?;
        Statement::read(s)
    }

    /// The statement `s`, checked as [`Statement::from_envelope`] checks an
    /// envelope's: a keyless bundle's statement is held to the same.
    pub fn read(s: Value) -> Result<Statement> {
        says_no_push(&s)?;
        Statement::checked(serde_json::from_value(s).context("the statement is no run's")?)
    }

    /// `s`, checked for being a run's statement.
    pub fn checked(s: Statement) -> Result<Statement> {
        if s.type_ != STATEMENT_TYPE {
            bail!("the statement is {}, not {STATEMENT_TYPE}", s.type_);
        }
        if s.predicate_type != RUN_PREDICATE {
            bail!(
                "the statement's predicate is {}, not a run",
                s.predicate_type
            );
        }
        s.predicate.files_checked()?;
        if Statement::of(s.predicate.clone()).subject != s.subject {
            bail!("the statement's subjects are not its results and their files");
        }
        Ok(s)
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
            digest: BTreeMap::from([("sha256".to_string(), sha256.into())]),
        }
    }
}

impl Run {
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

/// Refuses the statement `s` where its predicate has `pushed`. The push comes
/// after the signature, so no signature can say how it went
/// (`a-run-ends-with-the-push-of-its-cache-entries@76a42a521111`, point 4).
pub fn says_no_push(s: &Value) -> Result<()> {
    if s["predicate"].get("pushed").is_some() {
        bail!("a signed run says nothing of its push, and this one has `pushed`");
    }
    Ok(())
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

    pub fn run() -> Run {
        Run {
            results: vec![
                RunResult {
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
                },
                RunResult {
                    check: "cli:test".into(),
                    key: "4863a9af".into(),
                    outcome: Outcome::Fail,
                    replayed: false,
                    files: BTreeMap::new(),
                    took_ms: None,
                    attempts: None,
                    tests: None,
                    figures: Default::default(),
                    flaky_test_count: None,
                },
            ],
            claims: Claims {
                executor: "container".into(),
                confined: true,
                system: "linux-x64".into(),
            },
            branch: "main".into(),
            combination: Rev::new("c0ffee"),
            claim: Some("main/c3/linux-x64".into()),
            at: "2026-10-19T12:00:00Z".into(),
            held: None,
        }
    }

    /// A statement signed with no limits and no grant reads with none and
    /// is written without them; one with limits and a grant reads them
    /// back.
    #[test]
    fn a_statement_with_no_grant_reads_with_none() {
        let s = Statement::of(run());
        let json = serde_json::to_value(&s).unwrap();
        assert!(json["predicate"].get("held").is_none(), "{json}");
        let read = Statement::from_envelope(&s.envelope().unwrap()).unwrap();
        assert_eq!(read.predicate.held, None);
        assert_eq!(serde_json::to_value(&read).unwrap(), json);

        let held = Held {
            memory: Some(8 << 30),
            network: Some(Network::Localhost),
            docker: true,
            grant: Some("sb1:0123456789abcdef0123456789abcdef".into()),
        };
        let s = Statement::of(Run {
            held: Some(held.clone()),
            ..run()
        });
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["predicate"]["held"]["network"], "localhost");
        assert_eq!(json["predicate"]["held"]["docker"], true);
        let read = Statement::from_envelope(&s.envelope().unwrap()).unwrap();
        assert_eq!(read.predicate.held, Some(held));

        let bare = Statement::of(Run {
            held: Some(Held::default()),
            ..run()
        });
        let json = serde_json::to_value(&bare).unwrap();
        assert_eq!(json["predicate"]["held"], serde_json::json!({}));
    }

    #[test]
    fn a_runs_statement_names_each_check_on_its_system() {
        let s = Statement::of(run());
        assert_eq!(s.subject[0].name, "cli:build@linux-x64");
        assert_eq!(s.subject[0].digest["sha256"], "6de6b709");
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["_type"], STATEMENT_TYPE);
        assert_eq!(json["predicateType"], RUN_PREDICATE);
        assert_eq!(json["predicate"]["claims"]["system"], "linux-x64");
        let back = Statement::from_envelope(&s.envelope().unwrap()).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn a_runners_detail_travels_signed_and_is_optional() {
        let s = Statement::of(run());
        let back = Statement::from_envelope(&s.envelope().unwrap()).unwrap();
        assert_eq!(back.predicate.results[0].took_ms, Some(2_000));
        assert_eq!(back.predicate.results[0].attempts, Some(2));
        let json = serde_json::to_value(&s).unwrap();
        assert!(json["predicate"]["results"][1].get("took_ms").is_none());
        // A statement signed before the detail existed reads without it.
        let mut old = json.clone();
        old["predicate"]["results"][0]
            .as_object_mut()
            .unwrap()
            .retain(|k, _| k != "took_ms" && k != "attempts");
        let e = Envelope::new(IN_TOTO, &serde_json::to_vec(&old).unwrap());
        let read = Statement::from_envelope(&e).unwrap();
        assert_eq!(read.predicate.results[0].took_ms, None);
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
            Statement::of(run)
        };
        let bytes = |s: &Statement| serde_json::to_vec(s).unwrap().len();
        let fits = MOST_BYTES - bytes(&sized(0));
        let most = sized(fits);
        assert_eq!(bytes(&most), 400_000);
        let envelope = most.envelope().unwrap();
        assert_eq!(envelope.payload.len(), 533_336);

        let said = sized(fits + 1).envelope().unwrap_err().to_string();
        for named in ["cli:test", "400001 bytes", "more than 400000"] {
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

    /// Why `s` counts for nothing.
    fn refused(s: Statement) -> String {
        let e = Envelope::new(IN_TOTO, &serde_json::to_vec(&s).unwrap());
        match Statement::from_envelope(&e) {
            Ok(_) => panic!("it was read: {s:?}"),
            Err(e) => format!("{e:#}"),
        }
    }

    /// `a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`:
    /// a signed run that this code did not write reads with its file and the
    /// file's digest, and is what this code would write of it.
    #[test]
    fn a_run_that_names_its_files_reads_whole() {
        let envelope: Envelope = serde_json::from_str(SIGNED_RUN).unwrap();
        let written: serde_json::Value = serde_json::from_str(STATEMENT).unwrap();
        let read = Statement::from_envelope(&envelope).unwrap();
        assert_eq!(serde_json::to_value(&read).unwrap(), written);
        let build = &read.predicate.results[0];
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
        assert!(read.predicate.results[1..]
            .iter()
            .all(|r| r.files.is_empty()));
        let of = Statement::of(read.predicate);
        assert_eq!(serde_json::to_value(&of).unwrap(), written);
    }

    /// A run that names no file is written with no `files`, and a statement
    /// with none reads with none.
    #[test]
    fn a_run_with_no_files_says_nothing_of_them() {
        let s = Statement::of(run());
        let json = serde_json::to_value(&s).unwrap();
        for r in json["predicate"]["results"].as_array().unwrap() {
            assert!(r.get("files").is_none(), "{r}");
        }
        assert_eq!(s.subject.len(), 2, "a subject for each check alone");
        let read = Statement::from_envelope(&s.envelope().unwrap()).unwrap();
        assert!(read.predicate.results.iter().all(|r| r.files.is_empty()));
        assert_eq!(read, s);
    }

    /// A check's files are subjects right after its own, in the byte order
    /// of their names.
    #[test]
    fn each_file_is_a_subject_after_its_check() {
        // `Z` is before `a` in byte order.
        let (a, z) = (sha('a'), sha('b'));
        let run = run_with(&[("6de6b709.a.tar.gz", &a), ("6de6b709.Z.tar.gz", &z)]);
        let s = Statement::of(run);
        let subjects: Vec<(&str, &str)> = s
            .subject
            .iter()
            .map(|s| (s.name.as_str(), s.digest["sha256"].as_str()))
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
        let read = Statement::from_envelope(&s.envelope().unwrap()).unwrap();
        assert_eq!(read, s);
    }

    #[test]
    fn subjects_that_say_other_than_the_results_are_refused() {
        let mut s = Statement::of(run());
        s.subject[0].digest.insert("sha256".into(), "beef".into());
        let e = Envelope::new(IN_TOTO, &serde_json::to_vec(&s).unwrap());
        assert!(Statement::from_envelope(&e).is_err());
        let mut s = Statement::of(run());
        s.predicate_type = "https://slsa.dev/provenance/v1".into();
        let e = Envelope::new(IN_TOTO, &serde_json::to_vec(&s).unwrap());
        assert!(Statement::from_envelope(&e).is_err());

        // The run's files and their subjects say one thing, or it is refused.
        let words = "the statement's subjects are not its results and their files";
        let named = || Statement::of(run_with(&[("6de6b709.tar.gz", &sha('a'))]));
        Statement::checked(named()).unwrap();
        for mut s in [Statement::of(run()), named()] {
            s.subject.push(Subject::of("notes.txt", &sha('c')));
            assert_eq!(refused(s), words, "a subject no result names");
        }
        let mut s = named();
        s.subject[1] = Subject::of("6de6b709.tar.gz", &sha('c'));
        assert_eq!(refused(s), words, "another digest");
        let mut s = named();
        s.subject.remove(1);
        assert_eq!(refused(s), words, "a file with no subject");
        let mut s = named();
        s.subject.swap(0, 1);
        assert_eq!(refused(s), words, "a file before its check");
    }

    /// The push comes after the signature, so a signed run that has `pushed`,
    /// whatever it says, counts for nothing, with why. A run that names a file
    /// and has no word of a push reads.
    #[test]
    fn a_statement_that_says_pushed_counts_for_nothing() {
        for files in [&[][..], &[("6de6b709.tar.gz", sha('a'))]] {
            let files: Vec<(&str, &str)> = files.iter().map(|(n, s)| (*n, s.as_str())).collect();
            let said = serde_json::to_value(Statement::of(run_with(&files))).unwrap();
            let read = |s: &serde_json::Value| {
                let e = Envelope::new(IN_TOTO, &serde_json::to_vec(s).unwrap());
                let of_a_bundle = Statement::read(s.clone());
                let read = Statement::from_envelope(&e);
                assert_eq!(read.is_ok(), of_a_bundle.is_ok());
                read
            };
            assert_eq!(serde_json::to_value(read(&said).unwrap()).unwrap(), said);
            for pushed in [true, false] {
                let mut says = said.clone();
                says["predicate"]["pushed"] = pushed.into();
                let why = format!("{:#}", read(&says).unwrap_err());
                assert!(
                    why.contains("a signed run says nothing of its push"),
                    "{why}"
                );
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
            let said = refused(Statement::of(run));
            for w in words {
                assert!(said.contains(w), "{w:?} is not in {said:?}");
            }
        };
        // Its key alone is a name.
        Statement::checked(Statement::of(run_with(&[("6de6b709", &good)]))).unwrap();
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
