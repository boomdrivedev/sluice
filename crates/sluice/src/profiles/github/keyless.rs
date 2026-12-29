//! A GitHub Actions job's keyless signature, verified on any host from the
//! records alone.
//!
//! A pool's sign job signs its run's statement with the job's own identity,
//! a short-lived certificate for the workflow and ref it ran from. The
//! signature stands in the run's envelope with its material beside it: the
//! certificate and the transparency log's entry or a timestamp. A host verifies it against the
//! trusted roots sluice carries, the public-good instance's for a signature
//! with a log entry and GitHub's for one with a timestamp and none, calling
//! no service: a root GitHub rotates after sluice's release leaves new
//! signatures unverified, missing and never a pass, until the next release
//! carries it. The certificate counts only when its identity is the
//! signer's: `https://github.com/<owner>/<repo>/<workflow>@<ref>`, issued
//! by GitHub's token service.

use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use sigstore_trust_root::{SigstoreInstance, TrustedRoot};
use sigstore_verify::types::{Bundle, Sha256Hash, SignatureContent};
use sigstore_verify::{verify as verify_bundle, VerificationPolicy};
use sluice_core::machine::log::results::{is_material, material_of, BUNDLE};

use crate::signing::dsse::{Envelope, Signature, IN_TOTO};

/// The issuer of a GitHub Actions job's identity token.
pub const GITHUB_ISSUER: &str = "https://token.actions.githubusercontent.com";

/// Whose signature an envelope must bear: the certificate's subject, a URI,
/// and its issuer, where one is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub uri: String,
    pub issuer: Option<String>,
}

impl Identity {
    /// A GitHub Actions workflow's identity: `workflow`, a path in the
    /// repository, run from `git_ref` of `owner/repo`, issued by GitHub's
    /// token service.
    pub fn workflow(owner: &str, repo: &str, workflow: &str, git_ref: &str) -> Identity {
        Identity {
            uri: format!("https://github.com/{owner}/{repo}/{workflow}@{git_ref}"),
            issuer: Some(GITHUB_ISSUER.into()),
        }
    }
}

/// A bundle that sluice's action left, before any of it is trusted.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Left {
    media_type: String,
    verification_material: Value,
    dsse_envelope: LeftEnvelope,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LeftEnvelope {
    payload: String,
    payload_type: String,
    signatures: Vec<LeftSignature>,
}

#[derive(Deserialize)]
struct LeftSignature {
    sig: String,
}

/// The envelope of `bundle`, whose one signature is `signer`'s, with the
/// bundle's material beside it. It verifies nothing.
pub fn envelope_of(signer: &str, bundle: &[u8]) -> Result<Envelope> {
    let left: Left =
        serde_json::from_slice(bundle).context("the signed result is no bundle of a statement")?;
    if left.media_type != BUNDLE {
        bail!("the signed result is {}, not {BUNDLE}", left.media_type);
    }
    let [LeftSignature { sig }] = &left.dsse_envelope.signatures[..] else {
        bail!("the signed result does not hold one signature");
    };
    Ok(Envelope {
        payload: left.dsse_envelope.payload,
        payload_type: left.dsse_envelope.payload_type,
        signatures: vec![Signature {
            keyid: String::new(),
            sig: sig.clone(),
            signer: signer.into(),
            material: Some(material_of(left.verification_material)),
        }],
    })
}

/// `envelope` as the bundle that Sigstore's verifier reads: its signature's
/// material with the envelope beside it. A material in another form than
/// [`material_of`] gives is refused.
fn bundle_of(envelope: &Envelope) -> Result<Bundle> {
    let [signature] = &envelope.signatures[..] else {
        bail!("the envelope does not hold one signature");
    };
    let material = signature
        .material
        .as_ref()
        .context("the signature has no material, so nothing bears it out")?;
    if !is_material(material) {
        bail!(
            "the signature's material is not {BUNDLE} as mediaType and a verificationMaterial alone"
        );
    }
    let mut bundle = material.clone();
    bundle["dsseEnvelope"] = json!({
        "payload": envelope.payload,
        "payloadType": envelope.payload_type,
        "signatures": [{ "sig": signature.sig }],
    });
    Bundle::from_json(&bundle.to_string())
        .map_err(|e| anyhow!("reading the signature's material: {e}"))
}

/// Whether a workflow signed `envelope`: the signature verified against the
/// roots sluice carries, its certificate's identity `identity`; otherwise why
/// it counts for nothing, naming the identity it carried. A signature with a
/// transparency log entry is verified against the public-good instance's
/// root, one with none, timestamped, against GitHub's.
pub fn verify(envelope: &Envelope, identity: &Identity) -> Result<()> {
    let statement: Value = serde_json::from_slice(&envelope.payload_of(IN_TOTO)?)
        .context("the envelope holds no statement")?;
    let parsed = bundle_of(envelope)?;
    // The statement binds itself: its first subject with a SHA-256 digest
    // is the artifact the signature is checked against.
    let digest = statement["subject"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|s| s["digest"]["sha256"].as_str())
        .ok_or_else(|| anyhow!("the statement names no subject by SHA-256"))?;
    let digest = Sha256Hash::from_hex(digest).map_err(|e| anyhow!("{digest}: {e}"))?;
    let logged = !parsed.verification_material.tlog_entries.is_empty();
    let (instance, name) = match logged {
        true => (SigstoreInstance::PublicGood, "the public-good instance"),
        false => (SigstoreInstance::GitHub, "GitHub's instance"),
    };
    let root =
        TrustedRoot::from_embedded(instance).map_err(|e| anyhow!("reading {name}'s root: {e}"))?;
    let mut policy = VerificationPolicy::any_identity().require_identity(identity.uri.as_str());
    if let Some(issuer) = &identity.issuer {
        policy = policy.require_issuer(issuer.as_str());
    }
    if !logged {
        // GitHub's instance keeps no transparency log and gives no
        // certificate timestamps: its RFC 3161 timestamp stands for them.
        policy = policy.skip_tlog_unsafe().skip_sct();
    }
    match verify_bundle(digest, &parsed, &policy, &root) {
        Ok(_) => Ok(()),
        Err(e) => bail!(
            "a signature whose certificate carries {} does not verify against {name}'s root \
             for {}: {e}",
            carried(&parsed).unwrap_or_else(|| "no identity".into()),
            identity.uri
        ),
    }
}

/// The identity a bundle's certificate carries, as its subject names it,
/// for a refusal's words.
fn carried(bundle: &Bundle) -> Option<String> {
    let any = VerificationPolicy::any_identity()
        .skip_tlog_unsafe()
        .skip_sct()
        .skip_certificate_chain();
    for instance in [SigstoreInstance::PublicGood, SigstoreInstance::GitHub] {
        let root = TrustedRoot::from_embedded(instance).ok()?;
        let SignatureContent::DsseEnvelope(envelope) = &bundle.content else {
            return None;
        };
        let statement: Value = serde_json::from_slice(envelope.payload.as_bytes()).ok()?;
        let digest = statement["subject"]
            .as_array()?
            .iter()
            .find_map(|s| s["digest"]["sha256"].as_str())?;
        let digest = Sha256Hash::from_hex(digest).ok()?;
        if let Ok(r) = verify_bundle(digest, bundle, &any, &root) {
            return r.identity().map(|i| format!("{i:?}"));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bundle that the action leaves becomes the one envelope: the payload
    /// once, and the signature with its signer and its material. Another
    /// version of a bundle, one with no envelope and one with no signature
    /// are none.
    #[test]
    fn a_workflows_bundle_becomes_the_one_envelope() {
        let bundle = json!({
            "mediaType": BUNDLE,
            "verificationMaterial": { "certificate": { "rawBytes": "AA==" } },
            "dsseEnvelope": {
                "payload": "e30=",
                "payloadType": IN_TOTO,
                "signatures": [{ "sig": "c2ln" }],
            },
        });
        let read = |bundle: &Value| envelope_of("forge", bundle.to_string().as_bytes());
        assert_eq!(
            serde_json::to_value(read(&bundle).unwrap()).unwrap(),
            json!({
                "payload": "e30=",
                "payloadType": IN_TOTO,
                "signatures": [{
                    "sig": "c2ln",
                    "signer": "forge",
                    "material": {
                        "mediaType": "application/vnd.dev.sigstore.bundle.v0.3+json",
                        "verificationMaterial": { "certificate": { "rawBytes": "AA==" } },
                    },
                }],
            })
        );
        let refused = |change: &dyn Fn(&mut Value)| {
            let mut bundle = bundle.clone();
            change(&mut bundle);
            format!("{:#}", read(&bundle).unwrap_err())
        };
        let older = "application/vnd.dev.sigstore.bundle+json;version=0.2";
        assert!(refused(&|b| b["mediaType"] = json!(older)).contains(older));
        let signatures = refused(&|b| b["dsseEnvelope"]["signatures"] = json!([]));
        assert!(signatures.contains("one signature"), "{signatures}");
        let none = refused(&|b| drop(b.as_object_mut().unwrap().remove("dsseEnvelope")));
        assert!(none.contains("no bundle of a statement"), "{none}");
    }

    /// A signature that verifies is refused where its material is in another
    /// form: the bare verification material, another version of the bundle,
    /// or one with a member more.
    #[test]
    fn a_material_in_another_form_is_refused() {
        let bundle = include_bytes!("../../../tests/profiles/forge/public-good.sigstore.json");
        let signer = Identity::workflow(
            "prefix-dev",
            "sigstore-example",
            ".github/workflows/action.yaml",
            "refs/heads/main",
        );
        let envelope = envelope_of("forge", bundle).unwrap();
        verify(&envelope, &signer).unwrap();
        let changes: [&dyn Fn(&mut Value); 3] = [
            &|m| *m = m["verificationMaterial"].take(),
            &|m| m["mediaType"] = json!("application/vnd.dev.sigstore.bundle.v0.2+json"),
            &|m| m["dsseEnvelope"] = json!({}),
        ];
        for change in changes {
            let mut other = envelope.clone();
            change(other.signatures[0].material.as_mut().unwrap());
            let said = format!("{:#}", verify(&other, &signer).unwrap_err());
            assert!(said.contains("the signature's material is not"), "{said}");
        }
    }

    #[test]
    fn a_workflows_identity_is_its_path_at_its_ref() {
        assert_eq!(
            Identity::workflow("o", "r", ".github/workflows/sluice.yml", "refs/heads/main").uri,
            "https://github.com/o/r/.github/workflows/sluice.yml@refs/heads/main"
        );
    }
}
