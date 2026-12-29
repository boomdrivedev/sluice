//! The results of checks as the lines that a gate reads, from the events that
//! record them: the end of a run, with the parts that came before it, and the
//! end of an agent's own run.

use std::collections::BTreeMap;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};
use sluice_events::v8::{self, RunFinishedCheckResultsItem as Item};
use sluice_seams::{Brought, CheckFigures, Enforced, Network, Outcome, Rev, SignedRun, Source};

use super::super::record::Files;
use super::super::wire::{self, event_id};
use super::super::Change;
use super::write::{in_parts, named, number, same_form};
use crate::line::Line;
use crate::records::{Made, RecordedTests, ResultKind, ResultLine, RESULT_SCHEMA};

/// `of` in the form `T`, whose fields are the same.
fn form<T: DeserializeOwned>(of: impl Serialize) -> Option<T> {
    same_form(of)
}

/// What the computer that ran a run keeps of each check that it has no figures
/// of: why, and the whole run's own. No event says them.
#[derive(Clone, Debug, Default)]
pub(super) struct Unmeasured(Option<BTreeMap<String, CheckFigures>>);

impl Unmeasured {
    /// What this computer keeps of the run `run_id`.
    pub(super) fn of(run_id: &str, files: &dyn Files) -> Unmeasured {
        let kept = files.read(&Unmeasured::name(run_id));
        Unmeasured(kept.and_then(|bytes| serde_json::from_slice(&bytes).ok()))
    }

    /// The name of the file, which no event says: that of the run gives it.
    fn name(run_id: &str) -> String {
        wire::digest(format!("figures of {run_id}").as_bytes())
    }

    /// Has `brought` keep each of `figures`, the checks that `host` ran in the
    /// run `run_id`, that has none. The job of a pool hands over none, which
    /// says why itself.
    pub(super) fn keep<'a>(
        brought: &mut Brought,
        run_id: &str,
        host: &str,
        figures: impl Iterator<Item = (&'a String, &'a CheckFigures)>,
    ) {
        let said = |f: &CheckFigures| *f != CheckFigures::default() || !is_pool(host);
        let none = figures.filter(|(_, f)| f.cpu_ms.is_none() && f.peak_memory.is_none());
        let none: BTreeMap<_, _> = none.filter(|(_, f)| said(f)).collect();
        if !none.is_empty() {
            let document = crate::records::to_document(&none);
            brought.small.insert(Unmeasured::name(run_id), document);
        }
    }

    /// The figures of the check `c`, which `host` ran: where it has none, why,
    /// as the computer that ran it keeps it, or that no other computer has it
    /// (`a-figure-a-tool-cannot-measure-is-absent-with-its-reason`).
    pub(super) fn figures(&self, c: &Item, host: &str) -> CheckFigures {
        let number = |n: Option<i64>| n.and_then(|n| u64::try_from(n).ok());
        let measured = CheckFigures {
            cpu_ms: number(c.cpu_ms),
            peak_memory: number(c.peak_memory_bytes),
            ..CheckFigures::default()
        };
        if c.from_cache || measured != CheckFigures::default() {
            return measured;
        }
        let kept = self.0.as_ref().and_then(|kept| kept.get(&c.check));
        kept.cloned().unwrap_or_else(|| CheckFigures {
            unmeasured: Some(match is_pool(host) {
                true => "not measured in the pool's job".into(),
                false => format!("not measured where it ran, on {host}"),
            }),
            ..CheckFigures::default()
        })
    }
}

/// Whether `host`, as a run's claim names it, is a job of a pool.
fn is_pool(host: &str) -> bool {
    host.starts_with("pool/")
}

/// Has `brought` keep what no event of `events` says of the figures of the
/// results in `changes`, of the runs of `line` that they end.
pub(in crate::machine) fn keep_unmeasured(
    brought: &mut Brought,
    line: &Line,
    events: &[sluice_events::Event],
    changes: &[Change],
) {
    let ends = events.iter().filter_map(|event| match event {
        sluice_events::Event::RunFinished(end) => Some(end),
        _ => None,
    });
    for end in ends {
        let Some(planned) = line.doc.named.runs.get(&end.run_id) else {
            continue;
        };
        let ran = changes.iter().filter_map(|change| match change {
            Change::ResultRecorded { owner, result, .. } if *owner == planned.combination => {
                let ran = matches!(result.source, Source::Ran { .. });
                ran.then_some((&result.task, &result.figures))
            }
            _ => None,
        });
        let owner = line.owner(&planned.combination);
        let holder = owner
            .as_ref()
            .and_then(|c| c.runs.get(planned.run)?.holder());
        Unmeasured::keep(brought, &end.run_id, holder.unwrap_or(&end.host), ran);
    }
}

/// The kind of an executor that no event names. No policy trusts it.
pub(super) const UNKNOWN: &str = "unknown";

/// The word of an event for the executor `kind`.
pub(super) fn confinement(kind: &str) -> &str {
    match kind {
        "open" => "none",
        kind => kind,
    }
}

/// What a run's executor held it to, as an event says it.
pub(super) fn executor_of(
    confinement: Option<&str>,
    confined: Option<bool>,
    limits: (Option<i64>, Option<i64>),
    network: Option<&str>,
    docker: Option<bool>,
    grant: Option<&str>,
) -> Enforced {
    Enforced {
        kind: match confinement {
            None => UNKNOWN.into(),
            Some("none") => "open".into(),
            Some(kind) => kind.into(),
        },
        confined: confined.unwrap_or_default(),
        processors: limits.0.and_then(|n| usize::try_from(n).ok()),
        memory: limits.1.and_then(|n| u64::try_from(n).ok()),
        network: network.and_then(|n| match n {
            "denied" => Some(Network::Denied),
            "localhost" => Some(Network::Localhost),
            "allowed" => Some(Network::Allowed),
            _ => None,
        }),
        docker: docker.unwrap_or_default(),
        grant: grant.map(str::to_string),
    }
}

/// The word of an event for a run's reach.
pub(super) fn reach(network: Network) -> String {
    match network {
        Network::Denied => "denied",
        Network::Localhost => "localhost",
        Network::Allowed => "allowed",
    }
    .into()
}

/// Every result of the run that `end` ends, in order, those that came before
/// the end among them. `line` is the branch as it stood before that end.
pub fn all_of(line: &Line, end: &v8::RunFinished) -> Vec<Item> {
    let before = line.doc.named.parts.get(&end.run_id);
    let before = before.into_iter().flatten().cloned();
    let before = before.filter_map(form);
    before.chain(end.check_results.iter().cloned()).collect()
}

/// The results of one run that ended, by what its lines are found by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfRun {
    /// What the run is of, and its place there: `<combination>/<n>`. None for
    /// an agent's own run.
    pub name: Option<String>,
    pub lines: Vec<ResultLine>,
}

/// What every line of one run says alike.
struct Run<'a> {
    at: &'a str,
    branch: &'a str,
    host: &'a str,
    revision: Rev,
    system: Option<&'a str>,
    executor: Enforced,
    unmeasured: Unmeasured,
    /// It is an agent's own.
    own: bool,
    /// It pushed the files that its results name.
    pushed: bool,
    /// It was asked for with `--again`.
    again: bool,
}

/// The lines of the run that `end` ends, which counts in `line`, the branch
/// as it stood before.
pub fn of_run(line: &Line, end: &v8::RunFinished, files: &dyn Files) -> Option<OfRun> {
    let planned = line.doc.named.runs.get(&end.run_id)?;
    let owner = line.owner(&planned.combination)?;
    let run = Run {
        at: &end.at,
        branch: &end.branch,
        host: owner.runs.get(planned.run)?.holder().unwrap_or(&end.host),
        revision: owner.revision.clone(),
        system: end.platform.as_deref(),
        executor: executor_of(
            end.confinement.as_deref(),
            end.isolated_from_agents,
            (end.cpu_limit, end.memory_limit_bytes),
            end.network_access.as_deref(),
            end.docker_access,
            end.executor_grant.as_deref(),
        ),
        unmeasured: Unmeasured::of(&end.run_id, files),
        own: false,
        pushed: end.files_pushed == Some(true),
        again: owner.again,
    };
    let results = all_of(line, end);
    Some(OfRun {
        name: Some(format!("{}/{}", planned.combination, planned.run)),
        lines: results.iter().filter_map(|c| run.line(c, files)).collect(),
    })
}

/// The lines of an agent's own run.
pub fn of_agent(end: &v8::AgentRunFinished, files: &dyn Files) -> OfRun {
    let kind = serde_json::to_value(&end.confinement).ok();
    let run = Run {
        at: &end.at,
        branch: &end.branch,
        host: &end.host,
        revision: Rev::new(&end.revision),
        system: end.platform.as_deref(),
        executor: executor_of(
            kind.as_ref().and_then(|kind| kind.as_str()),
            Some(end.isolated_from_agents),
            (end.cpu_limit, end.memory_limit_bytes),
            end.network_access.as_deref(),
            Some(end.docker_access),
            end.executor_grant.as_deref(),
        ),
        unmeasured: Unmeasured::of(&end.run_id, files),
        own: true,
        pushed: false,
        again: false,
    };
    let results = end.check_results.iter().filter_map(form::<Item>);
    let lines = results.filter_map(|c| run.line(&c, files)).collect();
    // A part of the results is missing, so nothing of them is a pass.
    let whole = usize::try_from(end.check_result_count) == Ok(end.check_results.len());
    OfRun {
        name: None,
        lines: if whole { lines } else { Vec::new() },
    }
}

impl Run<'_> {
    /// The line of `c`; none where it gave no result under a key.
    fn line(&self, c: &Item, files: &dyn Files) -> Option<ResultLine> {
        use v8::RunFinishedCheckResultsItemOutcome as Said;
        if super::read::is_unkept(c) {
            return None;
        }
        let number = |n: Option<i64>| n.and_then(|n| u64::try_from(n).ok());
        let ran = !c.from_cache;
        Some(ResultLine {
            schema: RESULT_SCHEMA.into(),
            at: self.at.into(),
            kind: match ran {
                true => ResultKind::Ran,
                false => ResultKind::Replayed,
            },
            task: c.check.clone(),
            hash: c.cache_key.clone()?,
            outcome: match c.outcome {
                Said::Passed => Outcome::Pass,
                Said::Failed => Outcome::Fail,
                Said::NoResult => return None,
            },
            host: ran.then(|| self.host.into()),
            executor: ran.then(|| self.executor.clone()),
            branch: self.branch.into(),
            combination: self.revision.clone(),
            worktree: self.own.then(String::new),
            system: self.system.map(str::to_string),
            signer: None,
            took_ms: number(c.duration_ms),
            attempts: c.attempt_count.and_then(|n| n.try_into().ok()),
            tests: tests_of(c, files).filter(|_| ran),
            figures: self.unmeasured.figures(c, self.host),
            // Which files, the signed result alone says.
            made: self.pushed.then(|| Made {
                pushed: true,
                ..Made::default()
            }),
            again: self.again,
        })
    }
}

/// `lines`, which one signed result of a run bears out, with what the events
/// alone say of that run: whether it pushed its files, and whether it was
/// asked for with `--again`. `ended` are its results as its end records them;
/// a run with no end pushed nothing.
pub fn of_signed(mut lines: Vec<ResultLine>, ended: &[ResultLine]) -> Vec<ResultLine> {
    let pushed = |l: &ResultLine| l.made.as_ref().is_some_and(|made| made.pushed);
    let pushed = ended.iter().any(pushed);
    let again = ended.iter().any(|l| l.again);
    for line in &mut lines {
        line.again = again;
        if let Some(made) = &mut line.made {
            made.pushed = pushed;
        }
    }
    lines
}

/// What the test report of `c` said: the one that is kept, where this
/// computer has it, and else what the event names of it.
pub(super) fn tests_of(c: &Item, files: &dyn Files) -> Option<RecordedTests> {
    let kept = files.read(c.test_report_sha256.as_ref()?);
    let kept = kept.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    Some(kept.unwrap_or_else(|| {
        match c.failed_test_count {
            None => RecordedTests::Unread {
                why: "the computer that ran it keeps why".into(),
            },
            Some(_) => RecordedTests::Read {
                failed: c
                    .failed_tests
                    .iter()
                    .chain(&c.quarantined_tests_failed)
                    .cloned()
                    .collect(),
                flaky: Vec::new(),
            },
        }
    }))
}

/// The version of Sigstore's bundle in whose terms the material of a
/// workflow's signature is, which the material names.
pub const BUNDLE: &str = "application/vnd.dev.sigstore.bundle.v0.3+json";

/// The material of a signature that `verification`, the
/// `verificationMaterial` of Sigstore's bundle, bears out: that bundle without
/// its envelope.
pub fn material_of(verification: Value) -> Value {
    json!({ "mediaType": BUNDLE, "verificationMaterial": verification })
}

/// Whether `material` is in the one form that [`material_of`] gives: the
/// version of the bundle by name, its verification material, and nothing else.
pub fn is_material(material: &Value) -> bool {
    let two =
        |m: &serde_json::Map<String, Value>| m.len() == 2 && m.contains_key("verificationMaterial");
    material["mediaType"] == BUNDLE && material.as_object().is_some_and(two)
}

/// `material` as the field `sigstore_bundle` of an event holds it: its JSON
/// in base64.
pub fn proof_of(material: &Value) -> String {
    STANDARD.encode(material.to_string())
}

/// The material that [`proof_of`] wrote; `None` where there is none to read,
/// so the signature has nothing that bears it out.
fn material_in(proof: &str) -> Option<Value> {
    let material: Value = serde_json::from_slice(&STANDARD.decode(proof).ok()?).ok()?;
    Some(material).filter(is_material)
}

/// The signed results that `e` holds, with its one signature.
pub fn signed_of(e: &v8::RunResultSigned) -> SignedRun {
    SignedRun {
        signer: e.signer.clone(),
        payload_type: e.payload_type.clone(),
        payload: e.payload.clone(),
        signatures: vec![(e.key_id.clone(), e.signature.clone())],
        material: e.sigstore_bundle.as_deref().and_then(material_in),
    }
}

/// What every event of one agent's own run says alike.
#[derive(Clone, Copy, Debug)]
pub struct AgentRun<'a> {
    pub repository: &'a str,
    pub branch: &'a str,
    pub has_remote: bool,
    pub host: &'a str,
    /// The id that the ids of its events come from.
    pub id: &'a str,
    /// What ran it.
    pub executor: &'a Enforced,
    /// The checks whose passes are never saved for another commit.
    pub never_cached: &'a [String],
}

/// The parts of `lines`, what an agent's own run found at one commit, that
/// one event each can hold. Each part is a run of its own, so that none
/// waits for another and each has a signature of its own.
pub fn agent_parts(lines: &[ResultLine]) -> Vec<Vec<ResultLine>> {
    let parts = in_parts(lines.iter().map(item).collect());
    let mut rest = lines.iter().cloned();
    let sizes = parts.iter().map(Vec::len);
    sizes
        .map(|n| rest.by_ref().take(n).collect())
        .filter(|part: &Vec<ResultLine>| !part.is_empty())
        .collect()
}

/// The events of one part of an agent's own run: its signatures, and then
/// its end; with the files that they name.
pub fn agent_run(
    of: AgentRun<'_>,
    lines: &[ResultLine],
    signed: &[SignedRun],
) -> (Vec<sluice_events::Event>, Brought) {
    let mut events = Vec::new();
    let mut files = Brought::default();
    let Some(first) = lines.first() else {
        return (events, files);
    };
    for tests in lines.iter().filter_map(|l| l.tests.as_ref()) {
        let document = crate::records::to_document(tests);
        files.small.insert(wire::tests_digest(tests), document);
    }
    let id =
        |part: &str, n: usize| event_id(&[of.id.as_bytes(), part.as_bytes(), &n.to_be_bytes()]);
    let run_id = id("run", 0);
    let ran = lines.iter().filter(|l| l.kind == ResultKind::Ran);
    let figures = ran.map(|l| (&l.task, &l.figures));
    Unmeasured::keep(&mut files, &run_id, of.host, figures);
    let mut signature_event_ids = Vec::new();
    for run in signed {
        for (key_id, signature) in &run.signatures {
            let event_id = id("signature", signature_event_ids.len());
            signature_event_ids.push(event_id.clone());
            events.push(sluice_events::Event::RunResultSigned(v8::RunResultSigned {
                at: first.at.clone(),
                branch: of.branch.into(),
                branch_has_remote: of.has_remote,
                cause: None,
                event_id,
                host: of.host.into(),
                repository: of.repository.into(),
                run_id: run_id.clone(),
                signer: run.signer.clone(),
                payload_type: run.payload_type.clone(),
                payload: run.payload.clone(),
                key_id: key_id.clone(),
                signature: signature.clone(),
                sigstore_bundle: run.material.as_ref().map(proof_of),
                claim_event_id: None,
            }));
        }
    }
    let executor = of.executor;
    let results = lines.iter().map(|line| Item {
        never_cached: of.never_cached.contains(&line.task),
        ..item(line)
    });
    let results: Vec<_> = results.filter_map(form).collect();
    events.push(sluice_events::Event::AgentRunFinished(
        v8::AgentRunFinished {
            at: first.at.clone(),
            branch: of.branch.into(),
            branch_has_remote: of.has_remote,
            cause: None,
            event_id: id("end", 0),
            host: of.host.into(),
            repository: of.repository.into(),
            run_id,
            revision: first.combination.0.clone(),
            platform: first.system.clone(),
            confinement: match confinement(&executor.kind) {
                "sandbox" => v8::AgentRunFinishedConfinement::Sandbox,
                "container" => v8::AgentRunFinishedConfinement::Container,
                "virtual_machine" => v8::AgentRunFinishedConfinement::VirtualMachine,
                _ => v8::AgentRunFinishedConfinement::None,
            },
            isolated_from_agents: executor.confined,
            network_access: executor.network.map(reach),
            docker_access: executor.docker,
            cpu_limit: executor.processors.map(number),
            memory_limit_bytes: executor.memory.map(number),
            executor_grant: executor.grant.clone(),
            check_result_count: number(results.len()),
            check_results: results,
            signature_event_ids,
        },
    ));
    (events, files)
}

/// `line` as an event says it.
fn item(line: &ResultLine) -> Item {
    use v8::RunFinishedCheckResultsItemOutcome as Said;
    use v8::RunFinishedCheckResultsItemOutcomeForGate as Gate;
    let failed = line.tests.iter().flat_map(RecordedTests::failed);
    let failed: Vec<&String> = failed.collect();
    Item {
        check: crate::told::name(&line.task),
        cache_key: Some(line.hash.clone()),
        outcome: match line.outcome {
            Outcome::Pass => Said::Passed,
            Outcome::Fail => Said::Failed,
        },
        outcome_for_gate: match line.outcome {
            Outcome::Pass => Gate::Passed,
            Outcome::Fail => Gate::Failed,
        },
        not_counted_reason: None,
        from_cache: line.kind == ResultKind::Replayed,
        never_cached: false,
        failed_dependencies: Vec::new(),
        missing_input_file: None,
        error_message: None,
        duration_ms: line.took_ms.map(number),
        attempt_count: line.attempts.map(i64::from),
        cpu_ms: line.figures.cpu_ms.map(number),
        peak_memory_bytes: line.figures.peak_memory.map(number),
        failed_test_count: match line.tests {
            Some(RecordedTests::Read { .. }) => Some(number(failed.len())),
            Some(RecordedTests::Unread { .. }) | None => None,
        },
        failed_tests: named(failed),
        test_report_sha256: line.tests.as_ref().map(wire::tests_digest),
        quarantined_tests_passed: Vec::new(),
        quarantined_tests_failed: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enforced() -> Enforced {
        Enforced {
            kind: "open".into(),
            confined: false,
            processors: Some(4),
            memory: Some(8 << 30),
            network: Some(Network::Allowed),
            docker: true,
            grant: Some("sandbox:5c5c".into()),
        }
    }

    fn line() -> ResultLine {
        ResultLine {
            schema: RESULT_SCHEMA.into(),
            at: "2026-12-25T12:00:00Z".into(),
            kind: ResultKind::Ran,
            task: "a:test".into(),
            hash: "k1".into(),
            outcome: Outcome::Fail,
            host: Some("studio".into()),
            executor: Some(enforced()),
            branch: "main".into(),
            combination: Rev::new("b".repeat(40)),
            worktree: Some(String::new()),
            system: Some("linux-x64".into()),
            signer: None,
            took_ms: Some(1200),
            attempts: Some(2),
            tests: Some(RecordedTests::Read {
                failed: vec!["it_fails".into()],
                flaky: vec!["it_wavers".into()],
            }),
            figures: CheckFigures {
                cpu_ms: Some(900),
                peak_memory: Some(2048),
                ..CheckFigures::default()
            },
            made: None,
            again: false,
        }
    }

    /// The material of a workflow's signature reads back from what an event
    /// holds of it, and a proof with one character changed is another, or none.
    #[test]
    fn a_signatures_material_reads_back_from_its_event() {
        let verification = json!({ "certificate": { "rawBytes": "AA==" } });
        let material = material_of(verification.clone());
        let proof = proof_of(&material);
        assert_eq!(material_in(&proof), Some(material.clone()));
        let held: Value = serde_json::from_slice(&STANDARD.decode(&proof).unwrap()).unwrap();
        assert_eq!(
            held,
            json!({
                "mediaType": "application/vnd.dev.sigstore.bundle.v0.3+json",
                "verificationMaterial": verification,
            })
        );
        assert_eq!(material_in(&proof_of(&verification)), None, "no version");
        assert_eq!(material_in("no base64"), None);
        assert_eq!(material_in(&STANDARD.encode("{}")), None);
    }

    /// An agent's own run is read back as the results that it found, each
    /// under the executor that the policy trusts by name, and beside each
    /// signature of it.
    #[test]
    fn an_agents_own_run_is_read_back_whole() {
        let signed = SignedRun {
            signer: "box".into(),
            payload_type: "application/vnd.in-toto+json".into(),
            payload: "e30=".into(),
            signatures: vec![(Some("studio".into()), "c2ln".into())],

            material: None,
        };
        let of = AgentRun {
            repository: "o/r",
            branch: "main",
            has_remote: true,
            host: "studio",
            id: "1",
            executor: &enforced(),
            never_cached: &["c0:test".into()],
        };
        let found: Vec<ResultLine> = (0..201)
            .map(|n| ResultLine {
                task: format!("c{n}:test"),
                ..line()
            })
            .collect();
        let parts = agent_parts(&found);
        assert_eq!(parts.iter().map(Vec::len).collect::<Vec<_>>(), [200, 1]);
        let mut read = Vec::new();
        for part in &parts {
            let (events, files) = agent_run(of, part, std::slice::from_ref(&signed));
            for event in &events {
                event.clone().input().unwrap();
            }
            let [sluice_events::Event::RunResultSigned(by), sluice_events::Event::AgentRunFinished(end)] =
                &events[..]
            else {
                panic!("{events:?}");
            };
            assert_eq!(signed_of(by), signed);
            assert_eq!(end.signature_event_ids, std::slice::from_ref(&by.event_id));
            assert_eq!(end.run_id, by.run_id);
            let never = end.check_results.iter().filter(|c| c.never_cached);
            let never: Vec<&str> = never.map(|c| c.check.as_str()).collect();
            let first = end.check_results[0].check == "c0:test";
            assert_eq!(never, ["c0:test"][..usize::from(first)]);
            read.extend(of_agent(end, &files).lines);
        }
        assert_eq!(read, found);
    }

    /// `a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`: a line
    /// names its files by its signed result, and says whether they were pushed
    /// and whether `--again` asked for them by the events alone, whatever the
    /// signed result says of it. A run with no end pushed nothing.
    #[test]
    fn a_result_line_says_what_its_run_pushed() {
        let run = |pushed, again| Run {
            at: "2026-12-25T12:00:00Z",
            branch: "main",
            host: "studio",
            revision: Rev::new("b".repeat(40)),
            system: Some("linux-x64"),
            executor: enforced(),
            unmeasured: Unmeasured::default(),
            own: false,
            pushed,
            again,
        };
        let none = Brought::default();
        let made = |pushed| Made {
            files: BTreeMap::from([("k1.tar.gz".into(), "d".repeat(64))]),
            pushed,
            signed: "e".repeat(64),
        };
        // What the signed result says of the push is what its reader made up.
        let signed = [
            ResultLine {
                made: Some(made(true)),
                ..line()
            },
            ResultLine {
                task: "a:lint".into(),
                ..line()
            },
        ];
        for (pushed, again) in [(true, false), (false, false), (true, true), (false, true)] {
            let ended = run(pushed, again).line(&item(&line()), &none).unwrap();
            assert_eq!(ended.again, again);
            let read = of_signed(signed.to_vec(), std::slice::from_ref(&ended));
            assert_eq!(read[0].made, Some(made(pushed)));
            assert_eq!(read[1].made, None, "it made no file");
            assert!(read.iter().all(|l| l.again == again));
        }
        let read = of_signed(signed.to_vec(), &[]);
        assert_eq!(read[0].made, Some(made(false)));
        assert!(!read[0].again);
    }

    /// What is not known is said as that: no count of failed tests with no
    /// report, no executor that the policy trusts, and no figure that the
    /// store does not take.
    #[test]
    fn what_is_not_known_is_not_made_up() {
        let said = item(&ResultLine {
            tests: None,
            took_ms: Some(u64::MAX),
            ..line()
        });
        assert_eq!(said.failed_test_count, None);
        assert_eq!(said.duration_ms, Some((1 << 53) - 1));
        // The store takes a task's name that reads as a secret of a vendor.
        let task = "data:sk-4f8a1c9b2d7e6a5f3b0c8d1e".to_string();
        let said = item(&ResultLine { task, ..line() });
        assert_eq!(
            said.check,
            crate::told::name("data:sk-4f8a1c9b2d7e6a5f3b0c8d1e")
        );
        assert!(!said.check.contains("sk-4f8a"), "{}", said.check);
        let unknown = executor_of(None, None, (None, None), None, None, None);
        assert_eq!(unknown.kind, UNKNOWN);
        assert!(!unknown.confined);
    }
}
