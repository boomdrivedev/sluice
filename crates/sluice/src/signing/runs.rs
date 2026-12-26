//! The results of a run, signed and read back: a signer's key as the policy of
//! a branch lists it, the statement of each run that a host signs, and what
//! of a signed run counts, which no reader takes from anywhere but the
//! signature (`a-run-counts-only-through-a-signer-the-gate-trusts`).

use std::collections::BTreeMap;

use anyhow::{anyhow, bail, Context, Result};
use sluice_core::records::{ResultKind, ResultLine, RESULT_SCHEMA};
use sluice_seams::{Enforced, Rev, SignedRun};

use super::dsse::{Envelope, Signature};
use super::ssh;
use super::statement::{Claims, Held, Run, RunResult, Statement};
use crate::profiles::github::keyless;
use crate::signing::sha256_hex;

/// A signer the branch's policy names, as its runs are verified.
#[derive(Clone, Debug)]
pub enum SignerKey {
    /// Its allowed-signers lines, and a digest of them that tells this
    /// key from another the same signer is listed with elsewhere.
    Ssh {
        allowed: Vec<ssh::Allowed>,
        digest: String,
    },
    /// A forge job's keyless identity, its workflow at its ref in the
    /// branch's repository, verified against the roots sluice carries;
    /// `None` where the policy's table or the branch's remote names none,
    /// which verifies nothing.
    Keyless(Option<crate::profiles::github::keyless::Identity>),
}

/// The fingerprint of `key`, `SHA256:…`.
pub fn fingerprint(key: &ssh_key::PublicKey) -> String {
    key.fingerprint(ssh_key::HashAlg::Sha256).to_string()
}

impl SignerKey {
    /// The allowed-signers lines of `text`, `ssh-keygen`'s form.
    pub fn ssh(text: &str) -> Result<SignerKey> {
        let allowed = ssh::allowed(text)?;
        let lines: String = allowed
            .iter()
            .map(|a| format!("{} {}\n", a.principal, fingerprint(&a.key)))
            .collect();
        Ok(SignerKey::Ssh {
            digest: sha256_hex(lines.as_bytes()),
            allowed,
        })
    }

    /// Whether the key of the fingerprint `key` is among those listed: a
    /// signature it makes verifies, and a host may take a run only with a
    /// listed key
    /// (`a-run-is-taken-only-by-its-system-and-a-listed-key`).
    pub fn lists(&self, key: &str) -> bool {
        match self {
            SignerKey::Ssh { allowed, .. } => {
                let mut keys = allowed.iter().map(|a| fingerprint(&a.key));
                keys.any(|listed| listed == key)
            }
            // A pool's job holds no key
            // (`a-launched-run-runs-in-one-job-and-is-signed-in-another`);
            // its signer is listed by its identity, so a job may claim.
            SignerKey::Keyless(identity) => identity.is_some(),
        }
    }

    /// What names this key among every key a signer is listed with: of a
    /// forge's job, its workflow at its ref in its repository.
    pub fn digest(&self) -> &str {
        match self {
            SignerKey::Ssh { digest, .. } => digest,
            SignerKey::Keyless(identity) => identity.as_ref().map_or("", |i| &i.uri),
        }
    }
}

/// The results of `run`, when `key` signed it and its statement is a run's.
/// The claims are kept as signed: whether they count is the gate's, by what
/// the policy lets the signer claim
/// (`a-claim-counts-only-when-its-signer-may-make-it`). What the executor
/// held the run to and its grant are read from the statement's `held`
/// alone, and a statement with none reads with no limits and no grant.
///
/// A forge's signature is in a bundle beside the statement, which `bundle`
/// gives by its digest, or none where it cannot be had.
pub fn verify(
    signer: &str,
    key: &SignerKey,
    run: &SignedRun,
    bundle: impl Fn(&str) -> Result<Option<Vec<u8>>>,
) -> Result<Vec<ResultLine>> {
    let (s, who) = match key {
        SignerKey::Ssh { allowed, .. } => {
            let envelope = envelope(run);
            let who = ssh::verify(&envelope, allowed)?
                .map(|a| a.principal.clone())
                .ok_or_else(|| anyhow!("no key {signer} lists signed it"))?;
            (Statement::from_envelope(&envelope)?, who)
        }
        // A bundle verified against the roots sluice carries, by the
        // signer's workflow and ref; one that does not verify is left out,
        // naming the identity it carried.
        SignerKey::Keyless(identity) => {
            let identity = identity.as_ref().ok_or_else(|| {
                anyhow!("[signers.{signer}] github names no workflow and ref this host can verify")
            })?;
            let digest = run
                .bundle
                .as_deref()
                .context("the record names no bundle, so no signature bears it out")?;
            let bytes = bundle(digest)?
                .with_context(|| format!("the bundle {digest} of the record is not to be had"))?;
            if sha256_hex(&bytes) != digest {
                bail!("the bundle is not the one that the record names");
            }
            let text = std::str::from_utf8(&bytes).context("not a Sigstore bundle")?;
            let statement = keyless::verify(text, identity)?;
            if crate::pool_hand_over::statement_in(&bytes)? != envelope(run).body()? {
                bail!("the signature is over another statement than the one recorded");
            }
            let s: Statement = serde_json::from_value(statement)
                .context("the bundle's statement is no run's")
                .and_then(Statement::checked)?;
            let who = s
                .predicate
                .claim
                .clone()
                .unwrap_or_else(|| signer.to_string());
            (s, who)
        }
    };
    let run = s.predicate;
    let held = run.held.clone().unwrap_or_default();
    Ok(run
        .results
        .iter()
        .map(|r| ResultLine {
            schema: RESULT_SCHEMA.into(),
            at: run.at.clone(),
            kind: if r.replayed {
                ResultKind::Replayed
            } else {
                ResultKind::Ran
            },
            task: r.check.clone(),
            hash: r.key.clone(),
            outcome: r.outcome,
            host: Some(who.clone()),
            executor: Some(Enforced {
                kind: run.claims.executor.clone(),
                confined: run.claims.confined,
                processors: None,
                memory: held.memory,
                network: held.network,
                docker: held.docker,
                grant: held.grant.clone(),
            }),
            branch: run.branch.clone(),
            combination: run.combination.clone(),
            worktree: None,
            // A run on no named system claims none.
            system: Some(run.claims.system.clone()).filter(|s| !s.is_empty()),
            signer: Some(signer.into()),
            took_ms: r.took_ms,
            attempts: r.attempts,
            tests: r.tests.clone(),
            figures: r.figures.clone(),
        })
        .collect())
}

/// `lines` signed with `key` as `signer`, a statement for each run, and
/// several where one would be past its most bytes. A replay
/// is signed with the run it came in, as a replay: the signer saw it answered
/// from the cache, and it counts only through a pass signed for its key
/// (`a-replay-counts-only-through-a-trusted-pass-for-its-key`). Every
/// statement is held to its most bytes before the key signs any, and one
/// result that is past them by itself is refused, as a
/// [`ResultTooLarge`](sluice_seams::too_large::ResultTooLarge).
pub fn sign(
    signer: &str,
    lines: Vec<ResultLine>,
    key: &ssh_key::PrivateKey,
) -> Result<Vec<SignedRun>> {
    sign_each(signer, lines, |envelope| ssh::sign(envelope, key))
}

/// [`sign`], each envelope signed by `sign`.
fn sign_each(
    signer: &str,
    lines: Vec<ResultLine>,
    mut sign: impl FnMut(&mut Envelope) -> Result<()>,
) -> Result<Vec<SignedRun>> {
    let executor = lines.iter().find_map(|l| l.executor.clone());
    let ran: Vec<ResultLine> = lines
        .into_iter()
        .map(|mut l| {
            if l.executor.is_none() {
                l.executor.clone_from(&executor);
            }
            l
        })
        .collect();
    let of_each = statements(&ran).into_iter();
    let unsigned: Vec<(Statement, Envelope)> = of_each
        .map(|s| s.envelope().map(|envelope| (s, envelope)))
        .collect::<Result<_>>()?;
    let mut runs = Vec::new();
    for (s, mut envelope) in unsigned {
        sign(&mut envelope)?;
        let system = Some(s.predicate.claims.system).filter(|s| !s.is_empty());
        runs.push(signed_run(signer, envelope, system, None));
    }
    Ok(runs)
}

/// `envelope` by `signer`, as the event of the results holds it, with the
/// digest of the bundle that signs it where a forge does.
pub fn signed_run(
    signer: &str,
    envelope: Envelope,
    system: Option<String>,
    bundle: Option<String>,
) -> SignedRun {
    let signatures = envelope.signatures.into_iter();
    SignedRun {
        signer: signer.into(),
        payload_type: envelope.payload_type,
        payload: envelope.payload,
        signatures: signatures
            .map(|s| (Some(s.keyid).filter(|id| !id.is_empty()), s.sig))
            .collect(),
        system,
        bundle,
    }
}

/// The signed results that `bundle` holds, a forge's signature by `signer`
/// of a run on `system`, as the event of the results records them: the
/// statement as it was signed, and the digest that the bundle is read by
/// when they are verified again ([`verify`]).
pub fn bundled_run(signer: &str, bundle: &[u8], system: Option<String>) -> Result<SignedRun> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Bundle {
        dsse_envelope: Envelope,
    }
    let held: Bundle =
        serde_json::from_slice(bundle).context("the signed result holds no statement")?;
    let digest = sha256_hex(bundle);
    Ok(signed_run(signer, held.dsse_envelope, system, Some(digest)))
}

/// The envelope that `run` was signed in.
fn envelope(run: &SignedRun) -> Envelope {
    let signatures = run.signatures.iter();
    Envelope {
        payload: run.payload.clone(),
        payload_type: run.payload_type.clone(),
        signatures: signatures
            .map(|(keyid, sig)| Signature {
                keyid: keyid.clone().unwrap_or_default(),
                sig: sig.clone(),
            })
            .collect(),
    }
}

/// What one statement's lines share: their branch, combination, executor
/// kind, confinement, system, and what the executor held them to with
/// its grant.
type RunOf = (String, String, String, bool, String, Option<HeldKey>);

/// A [`Held`] as a key lines are grouped by.
type HeldKey = (Option<u64>, Option<String>, bool, Option<String>);

/// The statements of `lines`, one per run, or as many as hold it: the lines of one combination on
/// one system by one executor, held to one set of limits under one grant,
/// so results under two grants are never weighed together
/// (`a-keys-results-are-weighed-only-under-one-grant`).
fn statements(lines: &[ResultLine]) -> Vec<Statement> {
    let mut by: BTreeMap<RunOf, Vec<&ResultLine>> = BTreeMap::new();
    for l in lines {
        let e = l.executor.as_ref();
        by.entry((
            l.branch.clone(),
            l.combination.0.clone(),
            e.map(|e| e.kind.clone()).unwrap_or_default(),
            e.is_some_and(|e| e.confined),
            l.system.clone().unwrap_or_default(),
            e.and_then(held_key),
        ))
        .or_default()
        .push(l);
    }
    by.iter().flat_map(|(of, ls)| split(of, ls)).collect()
}

/// The statements of `ls`, of the run `of`, in their order: halved until each
/// is within its bytes, or holds one result.
fn split(of: &RunOf, ls: &[&ResultLine]) -> Vec<Statement> {
    let s = statement(of, ls);
    if ls.len() < 2 || s.fits() {
        return vec![s];
    }
    let (first, rest) = ls.split_at(ls.len() / 2);
    let mut both = split(of, first);
    both.extend(split(of, rest));
    both
}

/// The statement of `ls`, at least one line, of the run `of`.
fn statement(of: &RunOf, ls: &[&ResultLine]) -> Statement {
    let (branch, combination, executor, confined, system, _) = of.clone();
    Statement::of(Run {
        results: ls.iter().map(|l| result(l)).collect(),
        claims: Claims {
            executor,
            confined,
            system,
        },
        branch,
        combination: Rev::new(combination),
        claim: None,
        at: ls.iter().map(|l| l.at.clone()).max().unwrap_or_default(),
        // One held key, so the first line holds it for all.
        held: ls[0].executor.as_ref().and_then(held_of),
        pushed: None,
    })
}

/// The result of `l`, with the first of its flaky tests and their count.
fn result(l: &ResultLine) -> RunResult {
    RunResult {
        check: l.task.clone(),
        key: l.hash.clone(),
        outcome: l.outcome,
        replayed: l.kind == ResultKind::Replayed,
        files: BTreeMap::new(),
        took_ms: l.took_ms,
        attempts: l.attempts,
        tests: l.tests.clone(),
        figures: l.figures.clone(),
        flaky_test_count: None,
    }
    .bounded()
}

/// What `e` held a run to beyond the claims, `None` where it held nothing
/// and named no grant.
fn held_of(e: &Enforced) -> Option<Held> {
    let held = Held {
        memory: e.memory,
        network: e.network,
        docker: e.docker,
        grant: e.grant.clone(),
    };
    (held != Held::default()).then_some(held)
}

fn held_key(e: &Enforced) -> Option<HeldKey> {
    held_of(e).map(|h| {
        (
            h.memory,
            h.network.map(|n| format!("{n:?}")),
            h.docker,
            h.grant,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::github::keyless::Identity;
    use base64::Engine as _;
    use sluice_core::records::RecordedTests;
    use sluice_seams::too_large::result_too_large;
    use sluice_seams::Outcome;

    use crate::signing::statement::MOST_BYTES;

    /// The results of the record `bytes`, an envelope's or a bundle's, as
    /// `signer` listed as `key` signed it.
    fn verify(signer: &str, key: &SignerKey, bytes: &[u8]) -> Result<Vec<ResultLine>> {
        let run = match serde_json::from_slice::<Envelope>(bytes) {
            Ok(envelope) => signed_run(signer, envelope, None, None),
            Err(_) => {
                let payload = crate::pool_hand_over::statement_in(bytes)?;
                let envelope = Envelope::new(crate::signing::dsse::IN_TOTO, &payload);
                signed_run(signer, envelope, None, Some(sha256_hex(bytes)))
            }
        };
        super::verify(signer, key, &run, |_| Ok(Some(bytes.to_vec())))
    }

    /// A result of `task` on `main`'s combination `c0ffee`, run by a
    /// confined container on `linux-x64`.
    fn ran(task: &str, outcome: Outcome) -> ResultLine {
        ResultLine {
            schema: RESULT_SCHEMA.into(),
            at: "2026-10-19T12:00:00Z".into(),
            kind: ResultKind::Ran,
            task: task.into(),
            hash: format!("{task}-key"),
            outcome,
            host: Some("box".into()),
            executor: Some(Enforced {
                kind: "container".into(),
                confined: true,
                processors: None,
                memory: None,
                network: None,
                docker: false,
                grant: None,
            }),
            branch: "main".into(),
            combination: Rev::new("c0ffee"),
            worktree: None,
            system: Some("linux-x64".into()),
            signer: None,
            took_ms: None,
            attempts: None,
            tests: None,
            figures: Default::default(),
        }
    }

    /// A failed result of `task` whose one failed test has a name of
    /// `bytes`.
    fn failed(task: &str, bytes: usize) -> ResultLine {
        let mut line = ran(task, Outcome::Fail);
        line.tests = Some(RecordedTests::Read {
            failed: vec!["t".repeat(bytes)],
            flaky: vec![],
        });
        line
    }

    fn ssh_key() -> ssh_key::PrivateKey {
        ssh_key::PrivateKey::random(&mut rand_core::OsRng, ssh_key::Algorithm::Ed25519).unwrap()
    }

    /// `key`'s public half as a policy lists it for `principal`.
    fn listed(principal: &str, key: &ssh_key::PrivateKey) -> SignerKey {
        SignerKey::ssh(&format!(
            "{principal} {}",
            key.public_key().to_openssh().unwrap()
        ))
        .unwrap()
    }

    /// Every result of `runs`, as `box` listed as `key` signed them.
    fn read(runs: &[SignedRun], key: &SignerKey) -> Result<Vec<ResultLine>> {
        let mut out = Vec::new();
        for run in runs {
            out.extend(super::verify("box", key, run, |_| Ok(None))?);
        }
        out.sort_by(|a, b| a.task.cmp(&b.task));
        Ok(out)
    }

    /// `a-run-counts-only-through-a-signer-the-gate-trusts`: a host signs
    /// its runs; they read verified, by the signer, named by the principal
    /// its key is listed under, a replay signed with its run, as a replay;
    /// and a record no listed key signed counts as nothing.
    #[test]
    fn signed_runs_are_read_verified_by_the_listed_key() {
        let (key, stranger) = (ssh_key(), ssh_key());
        let mut replay = ran("c:test", Outcome::Pass);
        replay.kind = ResultKind::Replayed;
        replay.host = None;
        replay.executor = None;
        let runs = sign(
            "box",
            vec![
                ran("a:test", Outcome::Pass),
                ran("b:test", Outcome::Fail),
                replay,
            ],
            &key,
        )
        .unwrap();
        assert_eq!(runs.len(), 1, "one run: {runs:?}");
        assert_eq!(runs[0].system.as_deref(), Some("linux-x64"));
        let lines = read(&runs, &listed("exec@build-1", &key)).unwrap();
        let seen: Vec<(&str, ResultKind, Outcome)> = lines
            .iter()
            .map(|l| (l.task.as_str(), l.kind, l.outcome))
            .collect();
        assert_eq!(
            seen,
            [
                ("a:test", ResultKind::Ran, Outcome::Pass),
                ("b:test", ResultKind::Ran, Outcome::Fail),
                ("c:test", ResultKind::Replayed, Outcome::Pass),
            ]
        );
        assert!(lines.iter().all(|l| l.signer.as_deref() == Some("box")
            && l.host.as_deref() == Some("exec@build-1")
            && l.system.as_deref() == Some("linux-x64")
            && l.executor.as_ref().is_some_and(|e| e.confined)));
        assert!(read(&runs, &listed("other", &stranger)).is_err());
    }

    /// run-signing's "A run that names its files counts as the same run
    /// without them": a signed run that names a file and says it pushed it
    /// reads line for line as the same run signed with neither, and so does
    /// one that says it did not push it.
    #[test]
    fn a_run_that_names_its_files_counts_as_one_that_names_none() {
        // The key that signed the example alone, as a policy lists it.
        let example = SignerKey::ssh(
            "exec@build-1 ssh-ed25519 \
             AAAAC3NzaC1lZDI1NTE5AAAAIKsPoRE1n3H/52LTPidFwYDcHGgPs2xXBYxBVWai5Qp6",
        )
        .unwrap();
        let signed = crate::signing::statement::tests::SIGNED_RUN.as_bytes();
        let lines = verify("box", &example, signed).unwrap();
        let seen: Vec<(&str, ResultKind, Outcome)> = lines
            .iter()
            .map(|l| (l.task.as_str(), l.kind, l.outcome))
            .collect();
        assert_eq!(
            seen,
            [
                ("cli:build", ResultKind::Ran, Outcome::Pass),
                ("cli:lint", ResultKind::Ran, Outcome::Pass),
                ("cli:test", ResultKind::Ran, Outcome::Fail),
                ("site:archive", ResultKind::Replayed, Outcome::Pass),
            ]
        );

        let envelope: Envelope = serde_json::from_slice(signed).unwrap();
        let run = Statement::from_envelope(&envelope).unwrap().predicate;
        assert_eq!(run.pushed, Some(true));
        let key = ssh_key();
        let read = |run: Run| {
            let mut e = Statement::of(run).envelope().unwrap();
            ssh::sign(&mut e, &key).unwrap();
            let bytes = serde_json::to_vec(&e).unwrap();
            verify("box", &listed("exec@build-1", &key), &bytes).unwrap()
        };
        let mut none = run.clone();
        none.pushed = None;
        for r in &mut none.results {
            r.files.clear();
        }
        assert_eq!(lines, read(none));
        let unpushed = Run {
            pushed: Some(false),
            ..run
        };
        assert_eq!(lines, read(unpushed));
    }

    /// `a-keys-results-are-weighed-only-under-one-grant`: one combination's
    /// results run under two grants, held to `network = "localhost"` and
    /// the container engine, are signed as two statements, and each reads
    /// back with those limits and the grant it was run under.
    #[test]
    fn a_signed_runs_grant_is_read_from_its_statement() {
        let key = ssh_key();
        let under = |task: &str, grant: &str| {
            let mut l = ran(task, Outcome::Pass);
            l.executor = Some(Enforced {
                network: Some(sluice_seams::Network::Localhost),
                docker: true,
                grant: Some(grant.into()),
                ..l.executor.unwrap()
            });
            l
        };
        let runs = sign(
            "box",
            vec![
                under("a:test", "sb1:g1"),
                under("b:test", "sb1:g2"),
                under("c:test", "sb1:g1"),
            ],
            &key,
        )
        .unwrap();
        assert_eq!(runs.len(), 2, "{runs:?}");
        let held: Vec<(String, Option<sluice_seams::Network>, bool, Option<String>)> =
            read(&runs, &listed("box", &key))
                .unwrap()
                .into_iter()
                .map(|l| {
                    let e = l.executor.unwrap();
                    (l.task, e.network, e.docker, e.grant)
                })
                .collect();
        let localhost = Some(sluice_seams::Network::Localhost);
        assert_eq!(
            held,
            [
                ("a:test".into(), localhost, true, Some("sb1:g1".into())),
                ("b:test".into(), localhost, true, Some("sb1:g2".into())),
                ("c:test".into(), localhost, true, Some("sb1:g1".into())),
            ]
        );
    }

    /// A bundle of the public-good instance, issued to prefix-dev's
    /// workflow `action.yaml` on its `main`, its statement a conda
    /// package's: the recorded one the forge tests read.
    const PUBLIC_GOOD: &str = include_str!("../../tests/profiles/forge/public-good.sigstore.json");

    /// `a-run-counts-only-through-a-signer-the-gate-trusts`: a `github`
    /// signer lists a pool's job, which holds no key, so its job may claim,
    /// and one whose table or remote names no workflow lists nothing; a
    /// bundle issued to another workflow is left out, naming the identity
    /// it carried; one issued to the signer's own workflow that holds no
    /// run's statement counts for nothing; and a signer with no identity
    /// verifies nothing.
    #[test]
    fn a_github_signers_record_counts_only_from_its_own_workflow() {
        let ours = SignerKey::Keyless(Some(Identity::workflow(
            "acme",
            "widgets",
            ".github/workflows/sluice.yml",
            "refs/heads/main",
        )));
        let key = ssh_key::PrivateKey::random(&mut rand_core::OsRng, ssh_key::Algorithm::Ed25519)
            .unwrap();
        let key = fingerprint(key.public_key());
        assert!(ours.lists(&key));
        assert!(!SignerKey::Keyless(None).lists(&key));

        let said = format!(
            "{:#}",
            verify("forge", &ours, PUBLIC_GOOD.as_bytes()).unwrap_err()
        );
        assert!(
            said.contains(
                "prefix-dev/sigstore-example/.github/workflows/action.yaml@refs/heads/main"
            ),
            "the identity it carried: {said}"
        );

        let theirs = SignerKey::Keyless(Some(Identity::workflow(
            "prefix-dev",
            "sigstore-example",
            ".github/workflows/action.yaml",
            "refs/heads/main",
        )));
        let said = format!(
            "{:#}",
            verify("forge", &theirs, PUBLIC_GOOD.as_bytes()).unwrap_err()
        );
        assert!(
            said.contains("the bundle's statement is no run's"),
            "{said}"
        );

        let said = format!(
            "{:#}",
            verify("forge", &SignerKey::Keyless(None), PUBLIC_GOOD.as_bytes()).unwrap_err()
        );
        assert!(
            said.contains("[signers.forge] github names no workflow and ref"),
            "{said}"
        );
    }

    /// A failed result's tests are signed with its outcome, and a statement
    /// whose tests were changed after it was signed does not verify.
    #[test]
    fn a_signed_result_names_its_failed_test() {
        let key = ssh_key();
        let mut failed = ran("app:test", Outcome::Fail);
        failed.tests = Some(RecordedTests::Read {
            failed: vec!["app::cli::totals_add_up".into()],
            flaky: vec!["app::cli::a_refund_is_refused".into()],
        });
        let runs = sign("box", vec![failed], &key).unwrap();
        let lines = read(&runs, &listed("box", &key)).unwrap();
        let [line] = &lines[..] else {
            panic!("{lines:?}");
        };
        assert_eq!(line.signer.as_deref(), Some("box"));
        let tests = line.tests.as_ref().expect("the signed line's tests");
        assert_eq!(tests.failed(), ["app::cli::totals_add_up"]);
        assert_eq!(tests.flaky(), ["app::cli::a_refund_is_refused"]);

        let body = envelope(&runs[0]).body().unwrap();
        let mut statement: serde_json::Value = serde_json::from_slice(&body).unwrap();
        statement["predicate"]["results"][0]["tests"] = serde_json::json!({"read": {"failed": []}});
        let forged = serde_json::to_vec(&statement).unwrap();
        let forged = SignedRun {
            payload: base64::engine::general_purpose::STANDARD.encode(forged),
            ..runs[0].clone()
        };
        assert!(read(&[forged], &listed("box", &key)).is_err());
    }

    /// Where one result of several is too large, none is signed, and the
    /// words name its check. The one that fits would be signed first.
    #[test]
    fn a_result_too_large_is_refused_before_any_is_signed() {
        let mut large = failed("b:test", MOST_BYTES);
        large.system = Some("macos-arm64".into());
        let lines = |large: &ResultLine| vec![ran("a:test", Outcome::Pass), large.clone()];
        let mut asked = 0;
        let refused = sign_each("box", lines(&large), |_| {
            asked += 1;
            Ok(())
        });
        assert_eq!(asked, 0, "nothing is signed");
        let refused = refused.unwrap_err();
        let why = result_too_large(&refused).expect("told apart by its type");
        assert!(why.0.contains("b:test alone takes"), "{why}");

        large.tests = None;
        let signed = sign_each("box", lines(&large), |_| {
            asked += 1;
            Ok(())
        });
        assert_eq!((signed.unwrap().len(), asked), (2, 2));
    }

    /// The results of one run that no one statement holds are signed in
    /// several, each within its bytes, and read back as the same run signed
    /// in one: each result once, at the one combination.
    #[test]
    fn a_run_signed_in_several_statements_counts_as_one() {
        let key = ssh_key();
        let lines: Vec<ResultLine> = (0..5)
            .map(|n| failed(&format!("{n}:test"), MOST_BYTES / 3))
            .collect();
        let runs = sign("box", lines.clone(), &key).unwrap();
        assert!(runs.len() > 1, "{}", runs.len());
        for run in &runs {
            assert_eq!(run.signatures.len(), 1);
            assert!(envelope(run).body().unwrap().len() <= MOST_BYTES);
        }
        let listed = listed("box", &key);
        let mut in_one = Vec::new();
        for line in lines {
            in_one.extend(read(&sign("box", vec![line], &key).unwrap(), &listed).unwrap());
        }
        assert_eq!(read(&runs, &listed).unwrap(), in_one);
        assert_eq!(in_one.len(), 5);
    }

    /// Where one of a run's statements is lost, or changed after it was
    /// signed, its checks have no signed result, and those of the others
    /// count as before.
    #[test]
    fn a_lost_or_forged_statement_leaves_its_checks_alone_unsigned() {
        let key = ssh_key();
        let lines = ["a:test", "b:test"].map(|task| failed(task, MOST_BYTES / 2 + 1));
        let runs = sign("box", lines.to_vec(), &key).unwrap();
        assert_eq!(runs.len(), 2);
        let listed = listed("box", &key);
        // What verifies, as a gate reads it: a statement that does not is
        // left out.
        let signed = |runs: &[SignedRun]| -> Vec<String> {
            let each = runs
                .iter()
                .map(|run| read(std::slice::from_ref(run), &listed));
            each.flatten().flatten().map(|line| line.task).collect()
        };
        assert_eq!(signed(&runs), ["a:test", "b:test"]);
        assert_eq!(signed(&runs[1..]), ["b:test"]);

        let body = envelope(&runs[0]).body().unwrap();
        let mut said: serde_json::Value = serde_json::from_slice(&body).unwrap();
        said["predicate"]["results"][0]["outcome"] = serde_json::json!("pass");
        let said = serde_json::to_vec(&said).unwrap();
        let forged = SignedRun {
            payload: base64::engine::general_purpose::STANDARD.encode(said),
            ..runs[0].clone()
        };
        assert_eq!(signed(&[forged, runs[1].clone()]), ["b:test"]);
    }

    /// A statement names the first 50 flaky tests of a result and counts
    /// them all, and names each failed one, since those decide.
    #[test]
    fn a_statement_names_the_first_flaky_tests_and_counts_them() {
        let names = |of: &str, n: usize| (0..n).map(|i| format!("{of}{i}")).collect::<Vec<_>>();
        let with = |flaky: usize| {
            let mut line = ran("a:test", Outcome::Fail);
            line.tests = Some(RecordedTests::Read {
                failed: names("failed", 60),
                flaky: names("flaky", flaky),
            });
            result(&line)
        };
        let most = with(50);
        assert_eq!(most.flaky_test_count, None);
        let past = with(51);
        assert_eq!(past.flaky_test_count, Some(51));
        assert_eq!(past.tests, most.tests, "the first 50");
        assert_eq!(past.tests.unwrap().failed().len(), 60);
    }

    /// Two computers of one signer each have a key of their own, and the
    /// runs of both read where the signer lists both keys.
    #[test]
    fn the_runs_of_each_key_of_a_signer_read() {
        let (ka, kb) = (ssh_key(), ssh_key());
        let mut runs = sign("box", vec![ran("a:test", Outcome::Pass)], &ka).unwrap();
        runs.extend(sign("box", vec![ran("b:test", Outcome::Pass)], &kb).unwrap());
        let both = SignerKey::ssh(&format!(
            "a {}\nb {}\n",
            ka.public_key().to_openssh().unwrap(),
            kb.public_key().to_openssh().unwrap()
        ))
        .unwrap();
        let hosts: Vec<_> = read(&runs, &both)
            .unwrap()
            .into_iter()
            .map(|l| l.host)
            .collect();
        assert_eq!(hosts, [Some("a".into()), Some("b".into())]);
        assert!(read(&runs, &listed("a", &ka)).is_err());
    }

    /// A forge's bundle is recorded with the statement and the signature
    /// that it holds, under its own digest, so a later read verifies the
    /// record with that bundle; this one is refused as no run's alone.
    #[test]
    fn a_recorded_bundle_verifies_again_by_its_digest() {
        let theirs = SignerKey::Keyless(Some(Identity::workflow(
            "prefix-dev",
            "sigstore-example",
            ".github/workflows/action.yaml",
            "refs/heads/main",
        )));
        let bytes = PUBLIC_GOOD.as_bytes();
        let run = bundled_run("forge", bytes, Some("linux-x64".into())).unwrap();
        assert_eq!(run.signer, "forge");
        assert_eq!(run.system.as_deref(), Some("linux-x64"));
        assert_eq!(run.bundle, Some(sha256_hex(bytes)));
        assert_eq!(run.signatures.len(), 1);
        let held = crate::pool_hand_over::statement_in(bytes).unwrap();
        assert_eq!(envelope(&run).body().unwrap(), held);
        let asked = std::cell::RefCell::new(Vec::new());
        let read = super::verify("forge", &theirs, &run, |digest| {
            asked.borrow_mut().push(digest.to_string());
            Ok(Some(bytes.to_vec()))
        });
        let said = format!("{:#}", read.unwrap_err());
        assert!(
            said.contains("the bundle's statement is no run's"),
            "{said}"
        );
        assert_eq!(asked.into_inner(), [sha256_hex(bytes)]);
        assert!(bundled_run("forge", b"{}", None).is_err());
    }

    /// A bundle counts only as the one that the record names, over the
    /// statement that the record holds, and a record with none counts for
    /// nothing.
    #[test]
    fn a_record_counts_only_with_its_own_bundle() {
        let theirs = SignerKey::Keyless(Some(Identity::workflow(
            "prefix-dev",
            "sigstore-example",
            ".github/workflows/action.yaml",
            "refs/heads/main",
        )));
        let bytes = PUBLIC_GOOD.as_bytes();
        let payload = crate::pool_hand_over::statement_in(bytes).unwrap();
        let of = |payload: &[u8], bundle: Option<String>| {
            let envelope = Envelope::new(crate::signing::dsse::IN_TOTO, payload);
            signed_run("forge", envelope, None, bundle)
        };
        let said = |run: &SignedRun, held: Option<&[u8]>| {
            let read = super::verify("forge", &theirs, run, |_| Ok(held.map(<[u8]>::to_vec)));
            format!("{:#}", read.unwrap_err())
        };
        let named = Some(sha256_hex(bytes));
        let none = said(&of(&payload, None), Some(bytes));
        assert!(none.contains("names no bundle"), "{none}");
        let gone = said(&of(&payload, named.clone()), None);
        assert!(gone.contains("is not to be had"), "{gone}");
        let other = said(&of(&payload, Some(sha256_hex(b"other"))), Some(bytes));
        assert!(
            other.contains("not the one that the record names"),
            "{other}"
        );
        let forged = said(&of(b"{}", named), Some(bytes));
        assert!(forged.contains("over another statement"), "{forged}");
    }
}
