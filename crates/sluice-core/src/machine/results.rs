//! The results of checks, between the events that record them and the lines
//! that a gate reads. A run's results stand in the event that ends it, and
//! those of an agent's own run in one of its own, `SessionChecked`. Each
//! copy of the store reads the same lines from them.

use std::collections::BTreeSet;

use anyhow::{bail, Result};
use sluice_events::v8;
use sluice_seams::{Brought, CheckFigures, Enforced, Network, Outcome, Rev, SignedRun};

use super::record::Files;
use super::things::Thing;
use super::wire::{self, Said};
use super::RunRef;
use crate::records::{RecordedTests, ResultKind, ResultLine, RESULT_SCHEMA};

/// How many results one event holds.
pub(crate) const RESULTS: usize = 200;

/// Where an event that records a result stands: what the result does not say
/// of itself.
#[derive(Clone, Copy, Debug)]
pub struct Stood<'a> {
    pub at: &'a str,
    pub branch: &'a str,
    /// The revision that the checks ran at. An event that says it itself
    /// gives its own.
    pub revision: &'a str,
}

/// The results that `change` records, as the lines that a gate reads. Their
/// signer is what the event claims, and no proof: a gate that asks for
/// signed results reads those that a signature bears out.
///
/// A result of an agent's own run says so by its worktree, which is empty
/// where the event names none.
pub fn lines_of(change: &v8::Change, stood: Stood<'_>, files: &dyn Files) -> Vec<ResultLine> {
    match change {
        v8::Change::ResultRecorded {
            attempts,
            check,
            executor,
            figures,
            host,
            key,
            kind,
            outcome,
            signer,
            system,
            tests,
            took_ms,
            ..
        } => vec![ResultLine {
            schema: RESULT_SCHEMA.into(),
            at: stood.at.into(),
            kind: match kind {
                v8::ResultKind::Ran => ResultKind::Ran,
                v8::ResultKind::Replayed => ResultKind::Replayed,
            },
            task: check.0.clone(),
            hash: key.0.clone(),
            outcome: outcome_of(outcome),
            host: host.0.clone(),
            executor: executor.0.as_ref().map(|e| Enforced {
                kind: kind_of(&e.kind).into(),
                confined: e.confined.0,
                processors: counted(&e.processors),
                memory: counted(&e.memory_bytes),
                network: network(&e.network),
                docker: e.docker.0,
                grant: e.grant.0.clone(),
            }),
            branch: stood.branch.into(),
            combination: Rev::new(stood.revision),
            worktree: None,
            system: system.0.clone(),
            signer: signer.0.clone(),
            took_ms: counted(took_ms),
            attempts: counted(attempts),
            tests: tests_of(tests, files),
            figures: figures_of(figures),
        }],
        v8::Change::SessionChecked {
            executor: e,
            host,
            results,
            revision,
            signer,
            system,
            worktree,
        } => {
            let executor = Enforced {
                kind: kind_of(&e.kind).into(),
                confined: e.confined.0,
                processors: counted(&e.processors),
                memory: counted(&e.memory_bytes),
                network: network(&e.network),
                docker: e.docker.0,
                grant: e.grant.0.clone(),
            };
            let line = |r: &v8::SessionResult| ResultLine {
                schema: RESULT_SCHEMA.into(),
                at: stood.at.into(),
                kind: ResultKind::Ran,
                task: r.check.0.clone(),
                hash: r.key.0.clone(),
                outcome: outcome_of(&r.outcome),
                host: Some(host.0.clone()),
                executor: Some(executor.clone()),
                branch: stood.branch.into(),
                combination: Rev::new(&revision.0),
                worktree: Some(worktree.0.clone().unwrap_or_default()),
                system: system.0.clone(),
                signer: signer.0.clone(),
                took_ms: counted(&r.took_ms),
                attempts: counted(&r.attempts),
                tests: tests_of(&r.tests, files),
                figures: figures_of(&r.figures),
            };
            results.iter().map(line).collect()
        }
        _ => Vec::new(),
    }
}

/// What an agent's own run found at one commit, for one event: `lines`, at
/// most [`RESULTS`] results that ran, all of one executor, kept by `host`.
/// Where the branch has signers, `signed` holds exactly those results.
pub(crate) fn session_checked(
    lines: &[ResultLine],
    signed: &[SignedRun],
    host: &str,
) -> Result<(Vec<v8::Change>, Brought)> {
    let mut said = Said::default();
    let Some(first) = lines.first() else {
        return Ok((said.changes, said.files));
    };
    let executor = first.executor.as_ref();
    let Some(executor) = executor.and_then(wire::held_to) else {
        let kind = executor.map_or("none", |e| e.kind.as_str());
        bail!("a run's executor is open, sandbox or container, and this one's is {kind}");
    };
    let mut results = Vec::new();
    for l in lines {
        let tests = l.tests.as_ref().map(|tests| {
            let v8::File { digest, host } = said.file(crate::records::to_document(tests), host);
            v8::FileOrNoneInner { digest, host }
        });
        results.push(v8::SessionResult {
            attempts: wire::count_or_none(l.attempts),
            check: v8::Check(l.task.clone()),
            figures: v8::FiguresOrNone(Some(wire::figures(&l.figures))),
            key: v8::Key(l.hash.clone()),
            outcome: wire::outcome(l.outcome),
            tests: v8::FileOrNone(tests),
            took_ms: wire::count_or_none(l.took_ms),
        });
    }
    let folder = first.worktree.clone().filter(|name| !name.is_empty());
    said.changes.push(v8::Change::SessionChecked {
        executor: v8::Executor {
            confined: executor.confined,
            docker: executor.docker,
            grant: executor.grant,
            kind: executor.kind,
            memory_bytes: executor.memory_bytes,
            network: executor.network,
            processors: executor.processors,
        },
        host: v8::Name(first.host.clone().unwrap_or_else(|| host.into())),
        results,
        revision: v8::Revision(first.combination.0.clone()),
        signer: v8::NameOrNone(signed.first().map(|s| s.signer.clone())),
        system: v8::NameOrNone(first.system.clone()),
        worktree: v8::WorkOrNone(folder),
    });
    let at = &first.combination.0;
    said.changes
        .extend(signed.iter().map(|s| result_signed(s, None, Some(at))));
    Ok((said.changes, said.files))
}

/// The signed results `signed`: of a run, by its id and its combination's
/// where it is one's, or of an agent's own run at `revision`.
pub(super) fn result_signed(
    signed: &SignedRun,
    run: Option<(&v8::Id, Option<&str>)>,
    revision: Option<&str>,
) -> v8::Change {
    let (run, combination) = match run {
        Some((run, combination)) => (Some(run.0.clone()), combination.map(str::to_string)),
        None => (None, None),
    };
    let signatures = signed.signatures.iter();
    v8::Change::ResultSigned {
        bundle: v8::FileOrNone(signed.bundle.as_ref().map(|digest| v8::FileOrNoneInner {
            digest: v8::Digest(digest.clone()),
            host: v8::NameOrNone(None),
        })),
        combination: v8::IdOrNone(combination),
        payload: v8::Base64(signed.payload.clone()),
        payload_type: v8::Name(signed.payload_type.clone()),
        revision: v8::RevisionOrNone(revision.map(str::to_string)),
        run: v8::IdOrNone(run),
        signatures: signatures
            .map(|(keyid, sig)| v8::Signature {
                keyid: v8::NameOrNone(keyid.clone()),
                sig: v8::Sig(sig.clone()),
            })
            .collect(),
        signer: v8::Name(signed.signer.clone()),
        system: v8::NameOrNone(signed.system.clone()),
    }
}

/// The run whose claim `decided` rests on: the one whose results it records.
pub fn run_of(decided: &v8::Decided) -> Option<RunRef> {
    decided
        .read
        .iter()
        .find_map(|read| match Thing::of(read).0 {
            Thing::Claim(run) => wire::run_ref(&run),
            _ => None,
        })
}

/// `changes` in the events that hold them, at most [`RESULTS`] results in
/// each: those before the last, which hold results alone, and the last. The
/// results that the run's end says more of stay with it, as long as they
/// fit: those that failed, and those of a check that nothing proves.
pub(super) fn parted(changes: Vec<v8::Change>) -> (Vec<Vec<v8::Change>>, Vec<v8::Change>) {
    let recorded = |c: &&v8::Change| matches!(c, v8::Change::ResultRecorded { .. });
    let mut over = changes.iter().filter(recorded).count();
    if over <= RESULTS {
        return (Vec::new(), changes);
    }
    over -= RESULTS;
    let ends = changes.iter().filter_map(|c| match c {
        v8::Change::RunEnded { outcomes, .. } => Some(outcomes),
        _ => None,
    });
    let unproven = ends.flatten();
    let unproven = unproven.filter(|e| matches!(e.outcome, v8::EndOutcome::Unproven));
    let unproven: BTreeSet<String> = unproven.map(|e| e.check.0.clone()).collect();
    let said_more = |c: &v8::Change| match c {
        v8::Change::ResultRecorded { check, outcome, .. } => {
            matches!(outcome, v8::Outcome::Fail) || unproven.contains(&check.0)
        }
        _ => false,
    };
    let mut before = Vec::new();
    let mut last = changes;
    for passed_alone in [true, false] {
        let mut kept = Vec::new();
        for change in last {
            let goes = matches!(change, v8::Change::ResultRecorded { .. })
                && !(passed_alone && said_more(&change));
            if over > 0 && goes {
                over -= 1;
                before.push(change);
            } else {
                kept.push(change);
            }
        }
        last = kept;
    }
    let mut parts = Vec::new();
    while !before.is_empty() {
        let rest = before.split_off(before.len().min(RESULTS));
        parts.push(std::mem::replace(&mut before, rest));
    }
    (parts, last)
}

/// The signed results that `change` holds.
pub fn signed_of(change: &v8::Change) -> Option<SignedRun> {
    let v8::Change::ResultSigned {
        bundle,
        payload,
        payload_type,
        signatures,
        signer,
        system,
        ..
    } = change
    else {
        return None;
    };
    let signatures = signatures.iter();
    Some(SignedRun {
        signer: signer.0.clone(),
        payload_type: payload_type.0.clone(),
        payload: payload.0.clone(),
        signatures: signatures
            .map(|s| (s.keyid.0.clone(), s.sig.0.clone()))
            .collect(),
        system: system.0.clone(),
        bundle: bundle.0.as_ref().map(|file| file.digest.0.clone()),
    })
}

fn counted<T: TryFrom<i64>>(n: &v8::CountOrNone) -> Option<T> {
    n.0.and_then(|n| n.try_into().ok())
}

fn outcome_of(outcome: &v8::Outcome) -> Outcome {
    match outcome {
        v8::Outcome::Pass => Outcome::Pass,
        v8::Outcome::Fail => Outcome::Fail,
    }
}

fn kind_of(kind: &v8::ExecutorKind) -> &'static str {
    match kind {
        v8::ExecutorKind::Open => "open",
        v8::ExecutorKind::Sandbox => "sandbox",
        v8::ExecutorKind::Container => "container",
    }
}

fn network(held: &v8::NetworkOrNone) -> Option<Network> {
    match held.0.as_deref()? {
        "denied" => Some(Network::Denied),
        "localhost" => Some(Network::Localhost),
        "allowed" => Some(Network::Allowed),
        _ => None,
    }
}

fn tests_of(file: &v8::FileOrNone, files: &dyn Files) -> Option<RecordedTests> {
    let bytes = files.read(&file.0.as_ref()?.digest.0)?;
    serde_json::from_slice(&bytes).ok()
}

fn figures_of(figures: &v8::FiguresOrNone) -> CheckFigures {
    let Some(f) = &figures.0 else {
        return CheckFigures::default();
    };
    CheckFigures {
        cpu_ms: counted(&f.cpu_ms),
        peak_memory: counted(&f.peak_memory_bytes),
        unmeasured: f.unmeasured.0.clone(),
        run_cpu_ms: counted(&f.run_cpu_ms),
        run_peak_memory: counted(&f.run_peak_memory_bytes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line() -> ResultLine {
        ResultLine {
            schema: RESULT_SCHEMA.into(),
            at: "2026-12-25T12:00:00Z".into(),
            kind: ResultKind::Ran,
            task: "a:test".into(),
            hash: "k1".into(),
            outcome: Outcome::Fail,
            host: Some("studio".into()),
            executor: Some(Enforced {
                kind: "sandbox".into(),
                confined: true,
                processors: Some(4),
                memory: Some(1 << 30),
                network: Some(Network::Localhost),
                docker: true,
                grant: Some("sb2:1f".into()),
            }),
            branch: "main".into(),
            combination: Rev::new("b".repeat(40)),
            worktree: Some("unit-a".into()),
            system: Some("linux-x64".into()),
            signer: None,
            took_ms: Some(1200),
            attempts: Some(2),
            tests: Some(RecordedTests::Read {
                failed: vec!["it_fails".into()],
                flaky: Vec::new(),
            }),
            figures: CheckFigures {
                cpu_ms: Some(900),
                peak_memory: Some(2048),
                unmeasured: None,
                run_cpu_ms: None,
                run_peak_memory: None,
            },
        }
    }

    /// An agent's own run is read back as the results that it was recorded
    /// with, each marked as one of an agent's own.
    #[test]
    fn an_agents_own_run_is_read_back_whole() {
        let run = SignedRun {
            signer: "box".into(),
            payload_type: "application/vnd.in-toto+json".into(),
            payload: "e30=".into(),
            signatures: vec![(Some("studio".into()), "c2ln".into())],
            system: Some("linux-x64".into()),
            bundle: None,
        };
        let (changes, files) =
            session_checked(&[line()], std::slice::from_ref(&run), "studio").unwrap();
        let stood = Stood {
            at: "2026-12-25T12:00:00Z",
            branch: "main",
            revision: "",
        };
        let [checked, signed] = &changes[..] else {
            panic!("{changes:?}");
        };
        let read = lines_of(checked, stood, &files);
        let whole = ResultLine {
            signer: Some("box".into()),
            ..line()
        };
        assert_eq!(read, vec![whole.clone()]);
        assert_eq!(signed_of(signed), Some(run));
        // A computer that lacks the file reads the result without it.
        let elsewhere = lines_of(checked, stood, &Brought::default());
        assert_eq!(
            elsewhere,
            [ResultLine {
                tests: None,
                ..whole
            }]
        );
    }
}
