//! A run signed by a key of AWS's key service: an `ECC_NIST_P256` key signs,
//! by `ECDSA_SHA_256`, the SHA-256 of a DSSE envelope's pre-authentication
//! encoding, sent as a digest. The envelope holds the DER signature as the
//! service answered it, under the key's ARN as its `keyid`. Every host
//! verifies it with the public half that the policy names, and calls nobody.
//! Its S is made low first, since the service does not promise a low one.

use anyhow::{anyhow, bail, Context, Result};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use p256::ecdsa::signature::Verifier as _;
use p256::ecdsa::{Signature, VerifyingKey};
use p256::pkcs8::DecodePublicKey as _;
use sha2::{Digest as _, Sha256};

use super::dsse::Envelope;

/// What a key in a key service signs for `envelope`: the SHA-256 of its
/// pre-authentication encoding, and nothing of its statement.
pub fn digest(envelope: &Envelope) -> Result<[u8; 32]> {
    Ok(Sha256::digest(envelope.signed_bytes()?).into())
}

/// `envelope` with the signature of `signer`, by its key of the ARN `key`:
/// `sign` is given the digest of the envelope's pre-authentication encoding
/// and answers the key's DER signature, which the envelope holds as answered.
pub fn sign_with(
    envelope: &mut Envelope,
    signer: &str,
    key: &str,
    sign: impl FnOnce(&[u8; 32]) -> Result<Vec<u8>>,
) -> Result<()> {
    let der = sign(&digest(envelope)?)?;
    Signature::from_der(&der).map_err(|_| {
        anyhow!("the key {key} answered a signature that is no DER-encoded ECDSA signature")
    })?;
    envelope.sign_with(signer, key, &der);
    Ok(())
}

/// A key-service signer's public half as the policy names it: the base64
/// of its DER SubjectPublicKeyInfo, a P-256 key.
pub fn public_half(listed: &str) -> Result<VerifyingKey> {
    let der = STANDARD
        .decode(listed.trim())
        .context("the public half is not base64")?;
    VerifyingKey::from_public_key_der(&der)
        .map_err(|e| anyhow!("the public half is no P-256 public key: {e}"))
}

/// Whether `envelope` is signed by `key`, a key's ARN, whose public half
/// is `public`: one of its signatures names the ARN as its `keyid` and
/// verifies, its S made low, over exactly its payload and payload type.
/// Otherwise why it counts for nothing.
pub fn verify(envelope: &Envelope, key: &str, public: &VerifyingKey) -> Result<()> {
    let signed = envelope.signed_bytes()?;
    let under: Vec<_> = envelope
        .signatures
        .iter()
        .filter(|s| s.keyid == key)
        .collect();
    if under.is_empty() {
        let named: Vec<&str> = envelope
            .signatures
            .iter()
            .map(|s| match s.keyid.as_str() {
                "" => "no key",
                k => k,
            })
            .collect();
        bail!(
            "its signatures name {}, not the key {key}",
            match named.is_empty() {
                true => "nothing".to_string(),
                false => named.join(", "),
            }
        );
    }
    for s in under {
        let Ok(bytes) = s.bytes() else { continue };
        let Ok(sig) = Signature::from_der(&bytes) else {
            continue;
        };
        let sig = sig.normalize_s().unwrap_or(sig);
        if public.verify(&signed, &sig).is_ok() {
            return Ok(());
        }
    }
    bail!("its signature under the key {key} does not verify by the public half the policy lists")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::signing::statement::tests::run;
    use crate::signing::statement::Statement;
    use p256::ecdsa::signature::hazmat::PrehashSigner as _;
    use p256::ecdsa::SigningKey;
    use p256::pkcs8::EncodePublicKey as _;

    pub const KEY: &str =
        "arn:aws:kms:us-west-2:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab";

    /// What the key service does with a digest: an ECDSA signature over it,
    /// in DER.
    pub fn service_signs(key: &SigningKey, digest: &[u8; 32]) -> Vec<u8> {
        let sig: Signature = key.sign_prehash(digest).unwrap();
        sig.to_der().as_bytes().to_vec()
    }

    /// `key`'s public half as the policy names it.
    pub fn listed(key: &SigningKey) -> String {
        let key = p256::PublicKey::from(key.verifying_key());
        STANDARD.encode(key.to_public_key_der().unwrap().as_bytes())
    }

    /// The envelope of [`run`], signed by `sign`.
    fn signed(sign: impl FnOnce(&[u8; 32]) -> Result<Vec<u8>>) -> Result<Envelope> {
        let mut envelope = Statement::of(&run())?.envelope()?;
        sign_with(&mut envelope, "aws", KEY, sign)?;
        Ok(envelope)
    }

    /// The key signs the digest of the encoding alone, the envelope holds its
    /// DER answer in base64 under its ARN, and the public half bears it out;
    /// it bears out no other statement, key or signer's half.
    #[test]
    fn the_key_signs_the_digest_of_the_envelopes_encoding() {
        let key = SigningKey::random(&mut rand_core::OsRng);
        let mut asked = None;
        let envelope = signed(|digest| {
            asked = Some(*digest);
            Ok(service_signs(&key, digest))
        })
        .unwrap();
        assert_eq!(asked.unwrap(), digest(&envelope).unwrap());
        let [signature] = &envelope.signatures[..] else {
            panic!("one signature");
        };
        assert_eq!((&signature.keyid[..], &signature.signer[..]), (KEY, "aws"));
        assert_eq!(signature.material, None);
        Signature::from_der(&signature.bytes().unwrap()).unwrap();
        let half = public_half(&listed(&key)).unwrap();
        verify(&envelope, KEY, &half).unwrap();

        let refused = |e: &Envelope, arn: &str, half: &VerifyingKey| {
            verify(e, arn, half).unwrap_err().to_string()
        };
        let mut forged = envelope.clone();
        forged.payload = STANDARD.encode(b"{\"outcome\":\"pass\"}");
        let e = refused(&forged, KEY, &half);
        assert!(e.contains("does not verify"), "{e}");
        let other = KEY.replace("1234abcd", "9999abcd");
        let e = refused(&envelope, &other, &half);
        assert!(e.contains(KEY) && e.contains(&other), "{e}");
        let stranger = SigningKey::random(&mut rand_core::OsRng);
        let e = refused(&envelope, KEY, stranger.verifying_key());
        assert!(e.contains("does not verify"), "{e}");
        assert!(signed(|_| Ok(b"not der".to_vec())).is_err());
    }

    /// The service does not promise a low S; a signature with a high one
    /// verifies.
    #[test]
    fn a_signature_with_a_high_s_verifies() {
        let key = SigningKey::random(&mut rand_core::OsRng);
        let envelope = signed(|digest| {
            let sig: Signature = key.sign_prehash(digest).unwrap();
            let low = sig.normalize_s().unwrap_or(sig);
            let (r, s) = low.split_scalars();
            let high = Signature::from_scalars(r, -s).unwrap();
            assert!(high.normalize_s().is_some(), "the S made is high");
            Ok(high.to_der().as_bytes().to_vec())
        })
        .unwrap();
        verify(&envelope, KEY, &public_half(&listed(&key)).unwrap()).unwrap();
    }

    /// A public half that is no base64, no key, or no point of the curve is
    /// refused.
    #[test]
    fn a_public_half_is_a_point_of_the_curve() {
        let key = SigningKey::random(&mut rand_core::OsRng);
        let mut der = STANDARD.decode(listed(&key)).unwrap();
        assert_eq!(der.len(), 91);
        *der.last_mut().unwrap() ^= 1;
        for bad in [
            "no base64!".to_string(),
            "c2hvcnQ=".into(),
            STANDARD.encode(der),
        ] {
            assert!(public_half(&bad).is_err(), "{bad}");
        }
    }
}
