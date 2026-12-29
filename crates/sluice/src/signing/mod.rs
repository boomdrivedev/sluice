//! Signed run records: a run's results as an in-toto statement in a DSSE
//! envelope (`a-run-record-is-an-in-toto-statement-in-a-dsse-envelope`),
//! which every host verifies from the records and the policy alone
//! (`a-run-counts-only-through-a-signer-the-gate-trusts`).
//!
//! This module knows the envelope and the statement, and how an SSH key and
//! a key of AWS's key service sign one. Which identities a branch's policy names, and a forge's
//! keyless signatures, are the records seam's and the forge profile's.

pub mod address;
pub mod dsse;
pub mod kms;
pub mod runs;
pub mod ssh;
pub mod statement;

/// The SHA-256 of `bytes`, as hexadecimal digits.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
