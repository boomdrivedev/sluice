//! How the run of a pool that starts a job for each run comes back to the
//! host that leads the branch
//! (`a-pools-run-hands-over-through-the-drives-registry@002bfd75f72e`,
//! `the-leading-host-records-a-pools-signed-result@493f8781b50e`):
//!
//! 1. the call that starts the run job gives it its inputs, [`Start`];
//! 2. the run job leaves its [`HandOver`], and the files its checks made,
//!    as one artifact of its workflow run, which the sign job takes apart
//!    with [`unpack`] and reads as data;
//! 3. the sign job signs a [`SignedRun`], and leaves the bundle in the
//!    registry under its [`ResultName`];
//! 4. the leading host pulls the bundle by that name and reads it with
//!    [`verified`];
//! 5. a landing verifies the recorded result again with the bundle that
//!    [`bundles()`] reads by its digest.
//!
//! `docs/pool-hand-over.md` is the form of each document, which sluice's
//! action reads too. A change of a form is a change of that page, and the
//! tests here parse its examples.

pub mod bundles;
pub mod documents;
pub mod registry;

use anyhow::{bail, Context, Result};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde_json::Value;

use crate::profiles::github::keyless::{self, Identity};

pub use bundles::bundles;
pub use documents::{
    keep_files, results_of, unpack, FailedStart, HandOver, Of, RunEnd, RunInputs, SignedRun, Start,
    ToSign, Unstarted, FILES, PROOF,
};
pub use registry::{Https, Login, Pulled, Registry, Repository, ResultName};

/// The bytes of the statement that `bundle` holds, as they were signed. Its
/// signature is not checked here: [`verified`] does.
pub fn statement_in(bundle: &[u8]) -> Result<Vec<u8>> {
    let bundle: Value = serde_json::from_slice(bundle).context("the signed result is no JSON")?;
    let payload = bundle["dsseEnvelope"]["payload"]
        .as_str()
        .context("the signed result holds no statement")?;
    STANDARD
        .decode(payload)
        .context("the statement of the signed result")
}

/// The signed result `statement`: the signature in `bundle` is `signer`'s
/// over exactly those bytes, and it is of the run `of`. Trust comes from
/// the signature alone, and never from where the bundle lay or from a name
/// in it.
///
/// The leading host reads both from the bundle that [`Registry::pull`]
/// gave. A landing reads the statement from the record of the result, and
/// the bundle from the registry by its digest ([`Registry::bundle`]).
pub fn verified(
    bundle: &[u8],
    statement: &[u8],
    signer: &Identity,
    of: &Of<'_>,
) -> Result<SignedRun> {
    let text = std::str::from_utf8(bundle).context("the signed result is no text")?;
    keyless::verify(text, signer)?;
    if statement_in(bundle)? != statement {
        bail!("the signature is over another statement than the one given");
    }
    let statement = serde_json::from_slice(statement).context("the statement is no JSON")?;
    let signed = SignedRun::of_statement(statement)?;
    signed.is_of(of)?;
    Ok(signed)
}

#[cfg(test)]
mod tests {
    use super::*;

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
            since: start.run.since.as_ref(),
        };
        for name in ["statement", "statement-unstarted"] {
            let signed = SignedRun::of_statement(value(name)).unwrap();
            signed.is_of(&of).unwrap();
            assert_eq!(signed.statement().unwrap(), value(name), "{name}");
        }

        let manifest: registry::Manifest = serde_json::from_value(value("manifest")).unwrap();
        manifest.layer().unwrap();
        assert_eq!(serde_json::to_value(&manifest).unwrap(), value("manifest"));
        let name = ResultName::new(17_600_000_001, 2, start.run.system.as_deref()).unwrap();
        assert!(PAGE.contains(&format!("runs:{name}")), "{name}");
    }

    /// A bundle that no signature bears out is no result, whatever its
    /// statement says of its signer.
    #[test]
    fn a_statement_nobody_signed_is_no_result() {
        let statement = example("statement");
        let payload = STANDARD.encode(&statement);
        let bundle = serde_json::json!({ "dsseEnvelope": {
            "payloadType": "application/vnd.in-toto+json",
            "payload": payload,
            "signatures": [],
        } });
        let revision = Rev::new("4f2c9e1b7a30d5c86e0f1a2b3c4d5e6f70819203");
        let of = Of {
            claim: "pool/github/12-4f2c9e1b7a30",
            branch: "main",
            revision: &revision,
            system: Some("linux-x64"),
            checks: &[],
            since: None,
        };
        let signer =
            Identity::workflow("o", "r", ".github/workflows/sluice.yml", "refs/heads/main");
        let bundle = bundle.to_string();
        let held = statement_in(bundle.as_bytes()).unwrap();
        assert_eq!(held, statement.as_bytes());
        assert!(verified(bundle.as_bytes(), &held, &signer, &of).is_err());
    }

    /// A signature that verifies is over its own statement alone: another
    /// statement beside it is refused, and so is one that is no pool's run.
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
            since: None,
        };
        let refused = |statement: &[u8]| {
            let e = verified(&bundle, statement, &signer, &of).unwrap_err();
            format!("{e:#}")
        };
        let e = refused(example("statement").as_bytes());
        assert!(e.contains("over another statement"), "{e}");
        let e = refused(&statement_in(&bundle).unwrap());
        assert!(e.contains("no pool's run"), "{e}");
    }
}
