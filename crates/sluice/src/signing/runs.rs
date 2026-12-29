//! The results of a run, signed and read back: a signer's key as the policy of
//! a branch lists it, the statement of each run that a host signs, and what
//! of a signed run counts, which no reader takes from anywhere but the
//! signature (`a-run-counts-only-through-a-signer-the-gate-trusts`).

use std::collections::BTreeMap;

use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use sluice_core::machine::log::results::proof_of;
use sluice_core::machine::report::PROOF_TOO_LARGE;
use sluice_core::records::{Made, ResultKind, ResultLine, RESULT_SCHEMA};
use sluice_seams::{Enforced, Rev, SignedRun};

use super::address::Address;
use super::dsse::{Envelope, Signature};
use super::ssh;
use super::statement::{Claims, Held, Run, RunResult, Statement};
use crate::profiles::github::keyless;
use crate::signing::sha256_hex;

/// The most characters that an event of the store holds of what proves a
/// workflow's signature.
pub const PROOF_MOST: usize = 64_000;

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
    /// A key of AWS's key service, by its ARN, verified with the public half
    /// that the policy names beside it, with no call to AWS.
    Kms {
        arn: String,
        public: Box<p256::ecdsa::VerifyingKey>,
        /// A digest of the ARN and the half as the policy names them.
        digest: String,
    },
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

    /// The key of AWS's key service that a policy names by its ARN and its
    /// public half in base64.
    pub fn kms(arn: &str, public: &str) -> Result<SignerKey> {
        Ok(SignerKey::Kms {
            arn: arn.into(),
            public: Box::new(super::kms::public_half(public)?),
            digest: sha256_hex(format!("{arn}\n{public}\n").as_bytes()),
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
            // The pool's sign project alone uses it, and no host claims a
            // run with it.
            SignerKey::Kms { .. } => false,
        }
    }

    /// What names this key among every key a signer is listed with: of a
    /// forge's job, its workflow at its ref in its repository.
    pub fn digest(&self) -> &str {
        match self {
            SignerKey::Ssh { digest, .. } => digest,
            SignerKey::Keyless(identity) => identity.as_ref().map_or("", |i| &i.uri),
            SignerKey::Kms { digest, .. } => digest,
        }
    }
}

/// Who reads a signed run: what its repository is compared with.
#[derive(Clone, Copy, Debug, Default)]
pub struct Reader<'a> {
    /// The address of the reader's own repository, `None` where it has none.
    pub repository: Option<&'a Address>,
    /// The [`fingerprint`] of the key that the reading computer signs with,
    /// the one key whose runs count where neither repository has an address.
    pub own_key: Option<&'a str>,
}

/// The results of `run`, when `key` signed it and its statement is a run's.
/// The claims are kept as signed: whether they count is the gate's, by what
/// the policy lets the signer claim
/// (`a-claim-counts-only-when-its-signer-may-make-it`). What the executor
/// held the run to and its grant are read from the statement alone, and one
/// that says neither reads with no limits and no grant.
///
/// A key's signature and a workflow's are of one envelope. What proves a
/// workflow's is the material beside it.
///
/// A run counts for the repository that it names and for no other, since one
/// key can sign for many ([`Run::is_of_repository`]).
pub fn verify(
    signer: &str,
    key: &SignerKey,
    reader: Reader<'_>,
    run: &SignedRun,
) -> Result<Vec<ResultLine>> {
    let by = match key {
        SignerKey::Ssh { allowed, .. } => {
            let by = ssh::verify(&envelope(run), allowed)?;
            Some(by.ok_or_else(|| anyhow!("no key {signer} lists signed it"))?)
        }
        // Verified against the roots sluice carries, by the signer's
        // workflow and ref; one that does not verify is left out, naming
        // the identity it carried.
        SignerKey::Keyless(identity) => {
            let identity = identity.as_ref().ok_or_else(|| {
                anyhow!("[signers.{signer}] github names no workflow and ref this host can verify")
            })?;
            keyless::verify(&envelope(run), identity)?;
            None
        }
        SignerKey::Kms { arn, public, .. } => {
            super::kms::verify(&envelope(run), arn, public)?;
            None
        }
    };
    results_in(signer, by, reader, run)
}

/// The results of `run`, whose signature by `signer` holds: `by` the key that
/// made it, `None` for a workflow's.
///
/// A result that names files has them, with the [`name`] of the signed result.
/// Whether they were pushed is on the record of the run's end, and never here.
fn results_in(
    signer: &str,
    by: Option<&ssh::Allowed>,
    reader: Reader<'_>,
    run: &SignedRun,
) -> Result<Vec<ResultLine>> {
    let signed = name(run)?;
    let run = Statement::from_envelope(&envelope(run))
        .and_then(|s| s.run())
        .context("the signed statement is no run's")?;
    let by_own_key = by.is_some_and(|by| reader.own_key == Some(&fingerprint(&by.key)));
    run.is_of_repository(reader.repository, by_own_key)?;
    let who = match by {
        Some(allowed) => allowed.principal.clone(),
        None => run.claim.clone().unwrap_or_else(|| signer.to_string()),
    };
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
            made: (!r.files.is_empty()).then(|| Made {
                files: r.files.clone(),
                pushed: false,
                signed: signed.clone(),
            }),
            again: false,
        })
        .collect())
}

/// `lines`, of the repository at `repository`, signed with `key` as `signer`,
/// a statement for each run, and
/// several where one would be past its most bytes. A replay
/// is signed with the run it came in, as a replay: the signer saw it answered
/// from the cache, and it counts only through a pass signed for its key
/// (`a-replay-counts-only-through-a-trusted-pass-for-its-key`). Every
/// statement is held to its most bytes before the key signs any, and one
/// result that is past them by itself is refused, as a
/// [`ResultTooLarge`](sluice_seams::too_large::ResultTooLarge).
pub fn sign(
    signer: &str,
    repository: Option<&Address>,
    lines: Vec<ResultLine>,
    key: &ssh_key::PrivateKey,
) -> Result<Vec<SignedRun>> {
    sign_each(repository, lines, |envelope| {
        ssh::sign(envelope, signer, key)
    })
}

/// [`sign`], each envelope signed by `sign`.
fn sign_each(
    repository: Option<&Address>,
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
    let of_each = statements(repository, &ran)?.into_iter();
    let unsigned: Vec<Envelope> = of_each.map(|s| s.envelope()).collect::<Result<_>>()?;
    let mut runs = Vec::new();
    for mut envelope in unsigned {
        sign(&mut envelope)?;
        runs.extend(signed_runs(envelope));
    }
    Ok(runs)
}

/// Each signature of `envelope` with what it signs, as an event of the
/// results records one.
pub fn signed_runs(envelope: Envelope) -> Vec<SignedRun> {
    let Envelope {
        payload,
        payload_type,
        signatures,
    } = envelope;
    let of_each = signatures.into_iter().map(|s| SignedRun {
        signer: s.signer,
        payload_type: payload_type.clone(),
        payload: payload.clone(),
        signatures: vec![(Some(s.keyid).filter(|id| !id.is_empty()), s.sig)],
        material: s.material,
    });
    of_each.collect()
}

/// The signed results that `bundle` holds, a pool's signature by `signer`
/// of a run, as the event of the results records them: a forge's bundle, or
/// the [`stored`] form that a pool's own key signed, whose one signature names
/// `signer`. Refused where what proves the signature is larger than an event
/// holds.
pub fn bundled_run(signer: &str, bundle: &[u8]) -> Result<SignedRun> {
    let envelope = match serde_json::from_slice::<Envelope>(bundle) {
        Ok(envelope) => {
            let [by] = &envelope.signatures[..] else {
                bail!("the signed result does not hold one signature");
            };
            // Its name is in the bytes that were pushed beside its files.
            if by.signer != signer {
                bail!(
                    "the signed result is signed as {:?}, and its pool signs as {signer:?}",
                    by.signer
                );
            }
            envelope
        }
        Err(_) => keyless::envelope_of(signer, bundle)?,
    };
    let run = signed_runs(envelope).pop();
    let run = run.context("the signed result holds no signature")?;
    let proof = run.material.as_ref().map_or(0, |m| proof_of(m).len());
    if proof > PROOF_MOST {
        bail!(
            "{PROOF_TOO_LARGE}{} characters, more than 64,000",
            thousands(proof)
        );
    }
    Ok(run)
}

/// The one form that `run` is kept in outside the records, which a push
/// writes and which [`name`] is of: JSON with the keys of each object sorted
/// and nothing between its parts, the one envelope whether a host or a forge
/// signed it. What a push wrote is the bytes that any host gives from its
/// records.
pub fn stored(run: &SignedRun) -> Result<Vec<u8>> {
    let whole = serde_json::to_value(envelope(run))?;
    Ok(serde_json::to_vec(&sorted(whole))?)
}

/// Each file that the results of `run` name, with its digest, whoever signed
/// it.
pub fn files_of(run: &SignedRun) -> Result<BTreeMap<String, String>> {
    let results = Statement::from_envelope(&envelope(run))?.run()?.results;
    Ok(results.into_iter().flat_map(|r| r.files).collect())
}

/// The name of the signed result `run`: the SHA-256 of its [`stored`] form.
pub fn name(run: &SignedRun) -> Result<String> {
    Ok(sha256_hex(&stored(run)?))
}

/// `value` with the keys of each object in it in the order of their bytes.
fn sorted(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let each: BTreeMap<String, Value> =
                map.into_iter().map(|(k, v)| (k, sorted(v))).collect();
            Value::Object(each.into_iter().collect())
        }
        Value::Array(all) => all.into_iter().map(sorted).collect(),
        value => value,
    }
}

/// `n` with a comma between its thousands.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// The envelope that `run` was signed in.
pub fn envelope(run: &SignedRun) -> Envelope {
    let signatures = run.signatures.iter();
    Envelope {
        payload: run.payload.clone(),
        payload_type: run.payload_type.clone(),
        signatures: signatures
            .map(|(keyid, sig)| Signature {
                keyid: keyid.clone().unwrap_or_default(),
                sig: sig.clone(),
                signer: run.signer.clone(),
                material: run.material.clone(),
            })
            .collect(),
    }
}

/// What one statement's lines share: their branch, combination, executor
/// kind, confinement, system, what the executor held them to with its grant,
/// and how many results of their check stand before them, since a statement
/// holds a check once.
type RunOf = (String, String, String, bool, String, Option<HeldKey>, usize);

/// A [`Held`] as a key lines are grouped by.
type HeldKey = (Option<u64>, Option<String>, bool, Option<String>);

/// The statements of `lines`, one per run, or as many as hold it: the lines of one combination on
/// one system by one executor, held to one set of limits under one grant,
/// so results under two grants are never weighed together
/// (`a-keys-results-are-weighed-only-under-one-grant`). Of a check that a run
/// reported twice, the result that names files is in the first, which is the
/// one that a push holds.
fn statements(repository: Option<&Address>, lines: &[ResultLine]) -> Result<Vec<Statement>> {
    let mut by: BTreeMap<RunOf, Vec<&ResultLine>> = BTreeMap::new();
    let (made, rest): (Vec<_>, Vec<_>) = lines.iter().partition(|l| l.made.is_some());
    for l in made.into_iter().chain(rest) {
        let e = l.executor.as_ref();
        let mut of = (
            l.branch.clone(),
            l.combination.0.clone(),
            e.map(|e| e.kind.clone()).unwrap_or_default(),
            e.is_some_and(|e| e.confined),
            l.system.clone().unwrap_or_default(),
            e.and_then(held_key),
            0,
        );
        while by
            .get(&of)
            .is_some_and(|ls| ls.iter().any(|x| x.task == l.task))
        {
            of.6 += 1;
        }
        by.entry(of).or_default().push(l);
    }
    let mut all = Vec::new();
    for (of, ls) in &by {
        all.extend(split(repository, of, ls)?);
    }
    Ok(all)
}

/// The statements of `ls`, of the run `of`: one where it holds them. Else the
/// results that name files are the first, whole, since a push holds one signed
/// result, and where they do not fit in it its envelope refuses it. The others
/// follow in their order, halved until each is within its bytes, or holds one
/// result.
fn split(repository: Option<&Address>, of: &RunOf, ls: &[&ResultLine]) -> Result<Vec<Statement>> {
    let whole = statement(repository, of, ls)?;
    if ls.len() < 2 || whole.fits() {
        return Ok(vec![whole]);
    }
    let (made, rest): (Vec<&ResultLine>, Vec<&ResultLine>) =
        ls.iter().partition(|l| l.made.is_some());
    let mut all = Vec::new();
    if !made.is_empty() {
        all.push(statement(repository, of, &made)?);
    }
    if !rest.is_empty() {
        all.extend(halved(repository, of, &rest)?);
    }
    Ok(all)
}

/// The statements of `ls`, of which none names a file, in their order: halved
/// until each is within its bytes, or holds one result.
fn halved(repository: Option<&Address>, of: &RunOf, ls: &[&ResultLine]) -> Result<Vec<Statement>> {
    let s = statement(repository, of, ls)?;
    if ls.len() < 2 || s.fits() {
        return Ok(vec![s]);
    }
    let (first, rest) = ls.split_at(ls.len() / 2);
    let mut both = halved(repository, of, first)?;
    both.extend(halved(repository, of, rest)?);
    Ok(both)
}

/// The statement of `ls`, at least one line, of the run `of`, on this host's
/// own platform: a host signs what it ran itself.
fn statement(repository: Option<&Address>, of: &RunOf, ls: &[&ResultLine]) -> Result<Statement> {
    let (branch, combination, executor, confined, system, _, _) = of.clone();
    Statement::of(&Run {
        repository: repository.cloned(),
        results: ls.iter().map(|l| result(l)).collect(),
        claims: Claims {
            executor,
            confined,
            system,
        },
        platform: crate::instance::this_platform(),
        branch,
        combination: Rev::new(combination),
        claim: None,
        at: ls.iter().map(|l| l.at.clone()).max().unwrap_or_default(),
        // One held key, so the first line holds it for all.
        held: ls[0].executor.as_ref().and_then(held_of),
    })
}

/// The result of `l`, with the first of its flaky tests and their count.
fn result(l: &ResultLine) -> RunResult {
    RunResult {
        check: l.task.clone(),
        key: l.hash.clone(),
        outcome: l.outcome,
        replayed: l.kind == ResultKind::Replayed,
        files: l.made.as_ref().map(|m| m.files.clone()).unwrap_or_default(),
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
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    use serde_json::json;
    use sluice_core::records::RecordedTests;
    use sluice_seams::too_large::result_too_large;
    use sluice_seams::Outcome;

    use crate::signing::statement::tests::shop;
    use crate::signing::statement::MOST_BYTES;

    /// [`super::sign`] for the repository of these tests.
    fn sign(
        signer: &str,
        lines: Vec<ResultLine>,
        key: &ssh_key::PrivateKey,
    ) -> Result<Vec<SignedRun>> {
        super::sign(signer, Some(&shop()), lines, key)
    }

    /// A reader in the repository at `address`, whose computer signs nothing.
    fn of(address: &Address) -> Reader<'_> {
        Reader {
            repository: Some(address),
            own_key: None,
        }
    }

    /// [`super::verify`] in the repository of these tests.
    fn verify(signer: &str, key: &SignerKey, run: &SignedRun) -> Result<Vec<ResultLine>> {
        super::verify(signer, key, of(&shop()), run)
    }

    /// The results of `envelope`, whose one signature is of `key`'s signer.
    fn verified(key: &SignerKey, envelope: Envelope) -> Vec<ResultLine> {
        let [run] = &signed_runs(envelope)[..] else {
            panic!("one signature");
        };
        verify(&run.signer, key, run).unwrap()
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
            made: None,
            again: false,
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
            out.extend(verify("box", key, run)?);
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
        let lines = read(&runs, &listed("exec@build-1", &key)).unwrap();
        for line in &lines {
            assert_eq!(line.system.as_deref(), Some("linux-x64"), "{line:?}");
        }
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

    /// `each-claim-that-timber-signs-names-its-repository-and-its-component@073e6f40211d`,
    /// for sluice's own records: a key's signature over another repository's
    /// run is true, and the run is refused by that repository's name. One that
    /// names none is refused by the field.
    #[test]
    fn a_run_of_another_repository_is_refused_though_its_signature_holds() {
        let key = ssh_key();
        let listed = listed("box", &key);
        let site = Address::parse("https://github.com/acme/site").unwrap();
        let line = || vec![ran("a:test", Outcome::Pass)];
        let own = sign("box", line(), &key).unwrap().remove(0);
        assert_eq!(verify("box", &listed, &own).unwrap().len(), 1);
        let theirs = super::sign("box", Some(&site), line(), &key).unwrap();
        assert_eq!(
            super::verify("box", &listed, of(&site), &theirs[0])
                .unwrap()
                .len(),
            1,
            "its own repository counts it"
        );
        let said = format!("{:#}", verify("box", &listed, &theirs[0]).unwrap_err());
        assert!(said.contains("https://github.com/acme/site"), "{said}");

        let body = envelope(&own).body().unwrap();
        let mut said: Value = serde_json::from_slice(&body).unwrap();
        let executor = &mut said["predicate"]["configuration"][1]["annotations"];
        assert_eq!(executor["repository"], "https://github.com/acme/shop");
        executor.as_object_mut().unwrap().remove("repository");
        let body = serde_json::to_vec(&said).unwrap();
        let mut unnamed = Envelope::new(super::super::dsse::IN_TOTO, &body);
        ssh::sign(&mut unnamed, "box", &key).unwrap();
        let unnamed = signed_runs(unnamed).remove(0);
        let said = format!("{:#}", verify("box", &listed, &unnamed).unwrap_err());
        assert!(said.contains("missing field `repository`"), "{said}");
    }

    /// Two repositories with no address take none of each other's runs but the
    /// reading computer's own: a run that names none counts by the reader's own
    /// key, and by no other that the policy lists.
    #[test]
    fn a_run_with_no_address_counts_by_the_readers_own_key_alone() {
        let (own, other) = (ssh_key(), ssh_key());
        let line = || vec![ran("a:test", Outcome::Pass)];
        let fingerprint = fingerprint(own.public_key());
        let reads = |k: &ssh_key::PrivateKey, own_key: Option<&str>| {
            let run = super::sign("box", None, line(), k).unwrap().remove(0);
            let reader = Reader {
                repository: None,
                own_key,
            };
            super::verify("box", &listed("box", k), reader, &run)
        };
        assert_eq!(reads(&own, Some(&fingerprint)).unwrap().len(), 1);
        for (k, own_key) in [(&other, Some(&*fingerprint)), (&own, None)] {
            let said = format!("{:#}", reads(k, own_key).unwrap_err());
            assert!(said.contains("another key than this computer's"), "{said}");
        }
    }

    /// A workflow that another repository calls signs as the repository that
    /// holds it, so its signature is the signer's own and true, and the run is
    /// of the caller. It counts there and nowhere else, and never where neither
    /// has an address. No test can sign as a workflow, so this one begins where
    /// the signature is found to hold.
    #[test]
    fn a_workflows_run_of_another_repository_is_refused_though_its_signature_holds() {
        let site = Address::parse("https://github.com/acme/site").unwrap();
        let signed_for = |repository: Option<&Address>| {
            let lines = [ran("a:test", Outcome::Pass)];
            let statement = statements(repository, &lines).unwrap().remove(0);
            let mut envelope = statement.envelope().unwrap();
            envelope.signatures.push(Signature {
                keyid: String::new(),
                sig: "c2ln".into(),
                signer: "forge".into(),
                material: Some(json!({})),
            });
            signed_runs(envelope).remove(0)
        };
        let theirs = signed_for(Some(&site));
        let counts = |reader: Reader<'_>, run: &SignedRun| results_in("forge", None, reader, run);
        assert_eq!(counts(of(&site), &theirs).unwrap().len(), 1);
        let said = format!("{:#}", counts(of(&shop()), &theirs).unwrap_err());
        assert!(said.contains("https://github.com/acme/site"), "{said}");
        let nowhere = Reader {
            repository: None,
            own_key: Some("SHA256:own"),
        };
        assert!(counts(nowhere, &signed_for(None)).is_err());
    }

    /// run-signing's "A run that names its files counts as the same run
    /// without them": a signed run that names a file reads line for line as
    /// the same run signed with none, but for the file.
    #[test]
    fn a_run_that_names_its_files_counts_as_one_that_names_none() {
        // The key that signed the example alone, as a policy lists it.
        let example = SignerKey::ssh(
            "exec@build-1 ssh-ed25519 \
             AAAAC3NzaC1lZDI1NTE5AAAAIGKGSYkJgfajyKcE7coKhy6s1odEih8LGO/BEXZURwrB",
        )
        .unwrap();
        let signed: Envelope =
            serde_json::from_str(crate::signing::statement::tests::SIGNED_RUN).unwrap();
        let run = Statement::from_envelope(&signed).unwrap().run().unwrap();
        let of_it = name(&signed_runs(signed.clone())[0]).unwrap();
        let mut lines = verified(&example, signed);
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

        let made = lines[0].made.take().expect("the file it made");
        assert_eq!(made.files, run.results[0].files);
        assert_eq!(made.signed, of_it);
        let key = ssh_key();
        let read = |run: Run| {
            let mut e = Statement::of(&run).unwrap().envelope().unwrap();
            ssh::sign(&mut e, "box", &key).unwrap();
            verified(&listed("exec@build-1", &key), e)
        };
        let mut none = run.clone();
        for r in &mut none.results {
            r.files.clear();
        }
        assert_eq!(lines, read(none));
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

    /// A run that a key of AWS's key service signed reads verified from the
    /// ARN and the public half that the policy names, and nothing else; one
    /// that another key signed, under either ARN, counts for nothing; and a
    /// half that is no point of the curve makes no signer.
    #[test]
    fn a_kms_signers_run_verifies_from_the_policy_alone() {
        use crate::signing::kms::{
            self,
            tests::{listed, service_signs, KEY},
        };
        let new = || p256::ecdsa::SigningKey::random(&mut rand_core::OsRng);
        let (key, stranger) = (new(), new());
        let signed = |by: &p256::ecdsa::SigningKey, arn: &str| {
            let mut e = Statement::of(&crate::signing::statement::tests::run())
                .unwrap()
                .envelope()
                .unwrap();
            kms::sign_with(&mut e, "aws", arn, |d| Ok(service_signs(by, d))).unwrap();
            signed_runs(e).pop().unwrap()
        };
        let policys = SignerKey::kms(KEY, &listed(&key)).unwrap();
        let lines = verify("aws", &policys, &signed(&key, KEY)).unwrap();
        let seen: Vec<(&str, Outcome)> = lines.iter().map(|l| (&l.task[..], l.outcome)).collect();
        assert_eq!(
            seen,
            [("cli:build", Outcome::Pass), ("cli:test", Outcome::Fail)]
        );
        assert!(lines.iter().all(|l| l.signer.as_deref() == Some("aws")));
        // As an event keeps it, with no proof beside it.
        assert_eq!(signed(&key, KEY).material, None);

        let other = KEY.replace("1234abcd", "9999abcd");
        for run in [signed(&stranger, KEY), signed(&key, &other)] {
            assert!(verify("aws", &policys, &run).is_err());
        }
        let theirs = SignerKey::kms(KEY, &listed(&stranger)).unwrap();
        assert_ne!(
            theirs.digest(),
            policys.digest(),
            "another half, another key"
        );
        assert!(!policys.lists(KEY));
        let mut off = STANDARD.decode(listed(&key)).unwrap();
        *off.last_mut().unwrap() ^= 1;
        assert!(SignerKey::kms(KEY, &STANDARD.encode(off)).is_err());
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
        let run = bundled_run("forge", PUBLIC_GOOD.as_bytes()).unwrap();

        let said = format!("{:#}", verify("forge", &ours, &run).unwrap_err());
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
        let said = format!("{:#}", verify("forge", &theirs, &run).unwrap_err());
        assert!(said.contains("the signed statement is no run's"), "{said}");

        let said = format!(
            "{:#}",
            verify("forge", &SignerKey::Keyless(None), &run).unwrap_err()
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
        statement["subject"][0]["annotations"]["tests"] = json!({"read": {"failed": []}});
        let forged = serde_json::to_vec(&statement).unwrap();
        let forged = SignedRun {
            payload: STANDARD.encode(forged),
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
        let refused = sign_each(Some(&shop()), lines(&large), |_| {
            asked += 1;
            Ok(())
        });
        assert_eq!(asked, 0, "nothing is signed");
        let refused = refused.unwrap_err();
        let why = result_too_large(&refused).expect("told apart by its type");
        assert!(why.0.contains("b:test alone takes"), "{why}");

        large.tests = None;
        let signed = sign_each(Some(&shop()), lines(&large), |envelope| {
            asked += 1;
            envelope.sign_with("box", "", b"sig");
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
        let passed = said["predicate"]["failedTests"].take();
        said["predicate"]["passedTests"] = passed;
        said["predicate"]["failedTests"] = json!([]);
        said["predicate"]["result"] = json!("PASSED");
        let said = serde_json::to_vec(&said).unwrap();
        let forged = SignedRun {
            payload: STANDARD.encode(said),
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

    /// A forge's signature verifies again from its record alone. A record with
    /// no material, and one whose statement is not the one that was signed,
    /// count for nothing.
    #[test]
    fn a_workflows_signature_verifies_again_from_its_record() {
        let theirs = SignerKey::Keyless(Some(Identity::workflow(
            "prefix-dev",
            "sigstore-example",
            ".github/workflows/action.yaml",
            "refs/heads/main",
        )));
        let run = bundled_run("forge", PUBLIC_GOOD.as_bytes()).unwrap();
        assert_eq!((run.signer.as_str(), run.signatures.len()), ("forge", 1));
        assert_eq!(signed_runs(envelope(&run)), std::slice::from_ref(&run));
        let said = |run: &SignedRun| format!("{:#}", verify("forge", &theirs, run).unwrap_err());
        // The signature holds, and what is left to refuse is the statement.
        let read = said(&run);
        assert!(read.contains("the signed statement is no run's"), "{read}");
        let none = said(&SignedRun {
            material: None,
            ..run.clone()
        });
        assert!(none.contains("has no material"), "{none}");
        let body = envelope(&run).body().unwrap();
        let body = String::from_utf8(body)
            .unwrap()
            .replacen("2.1.0", "2.1.1", 1);
        let forged = said(&SignedRun {
            payload: STANDARD.encode(body),
            ..run
        });
        assert!(forged.contains("does not verify"), "{forged}");
        assert!(bundled_run("forge", b"{}").is_err());
    }

    /// A signature is recorded where what proves it is at most 64,000
    /// characters in its event, and a larger one is refused with its size.
    #[test]
    fn a_proof_larger_than_an_event_holds_is_refused() {
        let with = |pad: usize| {
            let mut bundle: serde_json::Value = serde_json::from_str(PUBLIC_GOOD).unwrap();
            bundle["verificationMaterial"]["pad"] = "x".repeat(pad).into();
            bundled_run("forge", bundle.to_string().as_bytes())
        };
        let proof = |pad: usize| proof_of(&with(pad).unwrap().material.unwrap());
        let own = STANDARD.decode(proof(0)).unwrap();
        let most = PROOF_MOST / 4 * 3 - own.len();
        assert_eq!(proof(most).len(), 64_000);
        assert_eq!(
            with(most + 1).unwrap_err().to_string(),
            "the proof of its signature has 64,004 characters, more than 64,000"
        );
    }

    /// A check that a run reported twice is signed in two statements, since
    /// one holds a check once, and both results read.
    #[test]
    fn a_check_reported_twice_is_signed_in_two_statements() {
        let key = ssh_key();
        let lines = vec![
            ran("a:test", Outcome::Fail),
            ran("a:test", Outcome::Pass),
            ran("b:test", Outcome::Pass),
        ];
        let runs = sign("box", lines, &key).unwrap();
        assert_eq!(runs.len(), 2, "{runs:?}");
        let read = read(&runs, &listed("box", &key)).unwrap();
        let seen: Vec<_> = read.iter().map(|l| (l.task.as_str(), l.outcome)).collect();
        assert_eq!(
            seen,
            [
                ("a:test", Outcome::Fail),
                ("a:test", Outcome::Pass),
                ("b:test", Outcome::Pass),
            ]
        );

        // The one that names a file is in the first, which a push holds.
        let made = making(ran("a:test", Outcome::Pass), 'a');
        let runs = sign("box", vec![ran("a:test", Outcome::Fail), made], &key).unwrap();
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert_eq!(files_of(&runs[0]).unwrap().len(), 1);
        assert_eq!(files_of(&runs[1]).unwrap().len(), 0);
    }

    /// `line` naming the file of its key, of the bytes that `sha256` is of.
    fn making(mut line: ResultLine, sha256: char) -> ResultLine {
        line.hash = key_of(&line.task);
        line.made = Some(Made {
            files: BTreeMap::from([(
                format!("{}.tar.gz", line.hash),
                sha256.to_string().repeat(64),
            )]),
            ..Made::default()
        });
        line
    }

    /// A key of `task`, in the letters that a file's name takes.
    fn key_of(task: &str) -> String {
        sha256_hex(task.as_bytes())
    }

    /// A signed result has one form outside the records, the envelope of a
    /// host's and of a forge's, whatever order and spacing the forge's bundle
    /// came in.
    /// Another host that reads it back from the events gives the same bytes,
    /// and each other signature has another name.
    #[test]
    fn a_signed_result_has_one_stored_form_on_every_host() {
        use sluice_core::machine::log::results::{agent_run, signed_of, AgentRun};
        let read_back = |run: &SignedRun| {
            let lines = [ran("a:test", Outcome::Pass)];
            let of = AgentRun {
                repository: "acme/widget",
                branch: "main",
                has_remote: true,
                host: "box",
                id: "one",
                executor: lines[0].executor.as_ref().unwrap(),
                never_cached: &[],
            };
            let (events, _) = agent_run(of, &lines, std::slice::from_ref(run));
            let said = serde_json::to_value(match &events[0] {
                sluice_events::Event::RunResultSigned(e) => e,
                other => panic!("{other:?}"),
            });
            signed_of(&serde_json::from_value(said.unwrap()).unwrap())
        };
        let line = || vec![making(ran("cli:build", Outcome::Pass), 'a')];
        let host = sign("box", line(), &ssh_key()).unwrap().remove(0);
        let form = String::from_utf8(stored(&host).unwrap()).unwrap();
        assert!(form.starts_with("{\"payload\":\""), "{form}");
        assert!(!form.contains([' ', '\n']), "{form}");
        let again: Envelope = serde_json::from_str(&form).unwrap();
        assert_eq!(signed_runs(again), std::slice::from_ref(&host));

        // The same bundle, its keys turned about, and spaces between them.
        let bundle: Value = serde_json::from_str(PUBLIC_GOOD).unwrap();
        let parts = bundle.as_object().unwrap().iter().rev();
        let parts = parts.map(|(k, v)| format!("{k:?} :\n {v}"));
        let other = format!("{{ {} }}", parts.collect::<Vec<_>>().join(" , "));
        assert_ne!(other, PUBLIC_GOOD);
        let forge = bundled_run("forge", PUBLIC_GOOD.as_bytes()).unwrap();
        let turned = bundled_run("forge", other.as_bytes()).unwrap();
        assert_eq!(stored(&forge).unwrap(), stored(&turned).unwrap());
        let whole: Value = serde_json::from_slice(&stored(&forge).unwrap()).unwrap();
        let left = &bundle["dsseEnvelope"];
        assert_eq!(
            whole,
            json!({
                "payload": left["payload"],
                "payloadType": left["payloadType"],
                "signatures": [{
                    "sig": left["signatures"][0]["sig"],
                    "signer": "forge",
                    "material": {
                        "mediaType": "application/vnd.dev.sigstore.bundle.v0.3+json",
                        "verificationMaterial": bundle["verificationMaterial"],
                    },
                }],
            }),
            "the one envelope, with the material beside the signature"
        );

        for run in [&host, &forge] {
            let back = read_back(run);
            assert_eq!(stored(&back).unwrap(), stored(run).unwrap());
            assert_eq!(name(&back).unwrap(), sha256_hex(&stored(run).unwrap()));
        }
        let another = sign("box", line(), &ssh_key()).unwrap().remove(0);
        assert_eq!(another.payload, host.payload);
        assert_ne!(name(&another).unwrap(), name(&host).unwrap());
    }

    /// Where a run takes several statements, the results that name files are in
    /// the first, which alone is pushed. A run whose such results do not fit in
    /// one is refused whole, with the size and the bound.
    #[test]
    fn the_results_that_name_files_are_in_one_statement() {
        let key = ssh_key();
        let mut lines: Vec<ResultLine> = (0..5)
            .map(|n| failed(&format!("{n}:test"), MOST_BYTES / 3))
            .collect();
        lines.insert(2, making(ran("cli:build", Outcome::Pass), 'a'));
        lines.push(making(ran("site:archive", Outcome::Pass), 'b'));
        let runs = sign("box", lines, &key).unwrap();
        assert!(runs.len() > 2, "{}", runs.len());
        let listed = listed("box", &key);
        let of = |run: &SignedRun| read(std::slice::from_ref(run), &listed).unwrap();
        let first: Vec<String> = of(&runs[0]).into_iter().map(|l| l.task).collect();
        assert_eq!(first, ["cli:build", "site:archive"]);
        for run in &runs[1..] {
            assert!(of(run).iter().all(|l| l.made.is_none()));
        }
        assert_eq!(read(&runs, &listed).unwrap().len(), 7);

        let large = |task: &str| {
            let mut line = making(failed(task, MOST_BYTES / 2), 'a');
            line.outcome = Outcome::Pass;
            line
        };
        let lines = vec![
            large("a:build"),
            ran("a:test", Outcome::Pass),
            large("b:build"),
        ];
        let refused = sign("box", lines, &key).unwrap_err();
        let why = result_too_large(&refused).expect("told apart by its type");
        assert!(why.0.contains("the results of 2 checks"), "{why}");
        assert!(why.0.contains("more than 400000"), "{why}");
    }
}
