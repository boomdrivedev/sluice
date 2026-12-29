//! How the run of a pool that starts a job for each run comes back to the
//! host that leads the branch
//! (`the-leading-host-records-a-pools-signed-result@493f8781b50e`):
//!
//! 1. the call that starts the run job gives it its inputs, [`Start`];
//! 2. the run job leaves its [`HandOver`], and the files its checks made,
//!    as one artifact of its workflow run, which the sign job takes apart
//!    with [`unpack`] and reads as data;
//! 3. the sign job signs a [`SignedRun`], and leaves the bundle as an
//!    artifact of its own of the same workflow run;
//! 4. the leading host reads that artifact with [`verified`], and records
//!    the signed result whole with the run's end;
//! 5. a landing verifies the recorded result again from that record alone.
//!
//! `docs/pool-hand-over.md` is the form of each document, which sluice's
//! action reads too. A change of a form is a change of that page, and the
//! tests here parse its examples.

pub mod documents;

use anyhow::{Context, Result};
use sluice_core::policy::KmsKey;
use sluice_seams::Setting;

use crate::profiles::github::keyless::{self, Identity};
use crate::signing::address::Address;
use crate::signing::dsse::{Envelope, IN_TOTO};
use crate::signing::kms;

pub use documents::{
    keep_files, left_by, results_of, unpack, FailedStart, HandOver, Of, RunEnd, RunInputs,
    SignedRun, Start, Told, Unstarted, FILES, PROOF,
};

/// The bytes of the statement that `bundle` holds, as they were signed. Its
/// signature is not checked here: [`verified`] does.
pub fn statement_in(bundle: &[u8]) -> Result<Vec<u8>> {
    keyless::envelope_of("", bundle)?.payload_of(IN_TOTO)
}

/// The signed result that `bundle` holds, which the sign job left: the
/// signature in it is `signer`'s, and the run is `of`, in the repository at
/// `repository`. Trust comes from the
/// signature alone, and never from where the bundle lay or from a name in it.
pub fn verified(
    bundle: &[u8],
    signer: &Identity,
    repository: Option<&Address>,
    of: &Of<'_>,
) -> Result<SignedRun> {
    let envelope = keyless::envelope_of(&signer.uri, bundle)?;
    keyless::verify(&envelope, signer)?;
    let signed = SignedRun::of_statement(&envelope.payload_of(IN_TOTO)?)?;
    // A workflow's key is no computer's own.
    signed.run.is_of_repository(repository, false)?;
    signed.is_of(of)?;
    Ok(signed)
}

/// [`verified`], of a signed result that a pool's own key signed: `bytes` hold
/// its envelope in the one form that a result is kept in, and `signer` is the
/// identity of the pool's signer.
pub fn verified_by_key(
    bytes: &[u8],
    signer: &(String, Setting),
    repository: &Address,
    of: &Of<'_>,
) -> Result<SignedRun> {
    let key = KmsKey::of(signer)?;
    let envelope: Envelope =
        serde_json::from_slice(bytes).context("the signed result is no envelope")?;
    kms::verify(&envelope, &key.text, &kms::public_half(&key.public)?)?;
    let signed = SignedRun::of_statement(&envelope.payload_of(IN_TOTO)?)?;
    // Nor is a pool's.
    signed.run.is_of_repository(Some(repository), false)?;
    signed.is_of(of)?;
    Ok(signed)
}

#[cfg(test)]
mod tests {
    use super::*;

    use base64::engine::general_purpose::STANDARD;
    use base64::Engine as _;
    use serde_json::Value;
    use sluice_seams::Rev;

    const PAGE: &str = include_str!("../../../../docs/pool-hand-over.md");

    /// The example of the page in the block fenced as `json <name>`.
    fn example(name: &str) -> String {
        let open = format!("```json {name}\n");
        let (_, rest) = PAGE
            .split_once(&open)
            .unwrap_or_else(|| panic!("the page has no block {name}"));
        let (text, _) = rest.split_once("\n```").expect("the block ends");
        text.to_string()
    }

    fn value(name: &str) -> Value {
        serde_json::from_str(&example(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    /// Each example of the page reads as the type that sluice writes, and
    /// is what sluice writes of it; and all of them are of one run.
    #[test]
    fn the_documents_of_the_pool_hand_over_parse() {
        let sent = value("start");
        let run = value("run");
        let text = sent["run"].as_str().expect("the run input is text");
        assert_eq!(serde_json::from_str::<Value>(text).unwrap(), run);
        let start = Start::read(
            sent["claim"].as_str().unwrap(),
            sent["runner"].as_str().unwrap(),
            text,
        )
        .unwrap();
        assert_eq!(serde_json::to_value(&start.run).unwrap(), run);
        assert_eq!(serde_json::to_value(start.inputs().unwrap()).unwrap(), sent);

        for name in ["reported", "unstarted", "refused"] {
            let text = example(name);
            let handed = HandOver::read(text.as_bytes(), &start.claim).unwrap();
            assert_eq!(
                serde_json::to_value(&handed).unwrap(),
                value(name),
                "{name}"
            );
        }

        let of = Of {
            claim: &start.claim,
            branch: &start.run.branch,
            revision: &start.run.revision,
            system: start.run.system.as_deref(),
            checks: &start.run.checks,
            bases: std::slice::from_ref(&start.run.base),
            sinces: start.run.since.as_slice(),
        };
        for name in ["statement", "statement-unstarted"] {
            let signed = SignedRun::of_statement(example(name).as_bytes()).unwrap();
            signed.is_of(&of).unwrap();
            let shop = Address::parse("https://github.com/acme/shop").unwrap();
            assert_eq!(signed.run.repository, Some(shop), "{name}");
            let written = serde_json::to_value(signed.statement().unwrap()).unwrap();
            assert_eq!(written, value(name), "{name}");
        }
        use crate::profiles::github::actions::{BUNDLE, SIGNED_ARTIFACT};
        let named = format!("`{BUNDLE}` of the artifact `{SIGNED_ARTIFACT}`");
        assert!(PAGE.contains(&named), "{named}");
    }

    /// A bundle that no signature bears out is no result, whatever its
    /// statement says of its signer.
    #[test]
    fn a_statement_nobody_signed_is_no_result() {
        let statement = example("statement");
        let payload = STANDARD.encode(&statement);
        let bundle = serde_json::json!({
            "mediaType": "application/vnd.dev.sigstore.bundle.v0.3+json",
            "verificationMaterial": {},
            "dsseEnvelope": {
                "payloadType": "application/vnd.in-toto+json",
                "payload": payload,
                "signatures": [{ "sig": "c2ln" }],
            },
        });
        let revision = Rev::new("4f2c9e1b7a30d5c86e0f1a2b3c4d5e6f70819203");
        let of = Of {
            claim: "pool/github/12-4f2c9e1b7a30",
            branch: "main",
            revision: &revision,
            system: Some("linux-x64"),
            checks: &[],
            bases: &[],
            sinces: &[],
        };
        let signer =
            Identity::workflow("o", "r", ".github/workflows/sluice.yml", "refs/heads/main");
        let bundle = bundle.to_string();
        let held = statement_in(bundle.as_bytes()).unwrap();
        assert_eq!(held, statement.as_bytes());
        assert!(verified(bundle.as_bytes(), &signer, None, &of).is_err());
    }

    /// A signature that verifies bears out the statement that it is over and
    /// no other, and one that is no pool's run is refused.
    #[test]
    fn a_signature_bears_out_its_own_statement_alone() {
        let bundle = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/profiles/forge/public-good.sigstore.json"),
        )
        .unwrap();
        let signer = Identity::workflow(
            "prefix-dev",
            "sigstore-example",
            ".github/workflows/action.yaml",
            "refs/heads/main",
        );
        let revision = Rev::new("4f2c9e1b7a30d5c86e0f1a2b3c4d5e6f70819203");
        let of = Of {
            claim: "pool/github/12-4f2c9e1b7a30",
            branch: "main",
            revision: &revision,
            system: Some("linux-x64"),
            checks: &[],
            bases: &[],
            sinces: &[],
        };
        let refused = |bundle: &[u8]| {
            let e = verified(bundle, &signer, None, &of).unwrap_err();
            format!("{e:#}")
        };
        let e = refused(&bundle);
        assert!(e.contains("no pool's run"), "{e}");
        let mut other: Value = serde_json::from_slice(&bundle).unwrap();
        other["dsseEnvelope"]["payload"] = STANDARD.encode(example("statement")).into();
        let e = refused(other.to_string().as_bytes());
        assert!(e.contains("does not verify"), "{e}");
    }
}
