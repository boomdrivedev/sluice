//! AWS CodeBuild as a pool: one build runs a run's checks, and another signs
//! what it came to. `docs/codebuild-pool.md` says what sluice and the pool in
//! AWS ask of each other.

pub mod aws;
pub mod sdk;

#[cfg(test)]
pub(crate) mod fake;
#[cfg(test)]
mod suite;

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use p256::ecdsa::SigningKey;

    use super::fake::{Fake, ACCOUNT, REGION};
    use super::suite::{holds, On};

    #[test]
    fn the_fake_of_aws_keeps_what_aws_promises() {
        let key = SigningKey::random(&mut rand_core::OsRng);
        let arn = format!("arn:aws:kms:{REGION}:{ACCOUNT}:key/1234abcd");
        let fake = Fake::default()
            .with_project("acme-pool-sign", &[("POOL_NAME", "acme-pool")])
            .with_key(&arn, key.clone())
            .with_secret("the-app", "a key");
        let states = format!("arn:aws:states:{REGION}:{ACCOUNT}");
        let dir = tempfile::tempdir().unwrap();
        holds(&On {
            aws: &fake,
            addresses: &fake,
            door: &format!("{states}:stateMachine:acme-pool-sign"),
            execution: &|name| format!("{states}:execution:acme-pool-sign:{name}"),
            project: "acme-pool-sign",
            bucket: "a-bucket",
            key: (&arn, key.verifying_key()),
            secret: ("the-app", "a key"),
            pass: &|by: Duration| fake.pass(by),
            dir: dir.path(),
        });
    }
}
