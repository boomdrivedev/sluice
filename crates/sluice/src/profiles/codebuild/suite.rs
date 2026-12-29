//! What each way of reaching AWS promises, whoever stands behind it.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use p256::ecdsa::signature::hazmat::PrehashVerifier as _;
use p256::ecdsa::{Signature, VerifyingKey};
use p256::pkcs8::DecodePublicKey as _;

use super::aws::{Addresses, Aws, Content, Made};

/// The things of one pool that the promises are read on.
pub struct On<'a> {
    pub aws: &'a dyn Aws,
    pub addresses: &'a dyn Addresses,
    /// A door by its ARN, the ARN of its start `name`, and its project.
    pub door: &'a str,
    pub execution: &'a dyn Fn(&str) -> String,
    pub project: &'a str,
    pub bucket: &'a str,
    pub key: (&'a str, &'a VerifyingKey),
    /// A secret by its name, and its text.
    pub secret: (&'a str, &'a str),
    /// Moves the clock on.
    pub pass: &'a dyn Fn(Duration),
    /// A folder to read files into.
    pub dir: &'a Path,
}

pub fn holds(on: &On<'_>) {
    a_name_starts_once(on);
    a_file_is_written_once(on);
    an_address_reads_one_file_until_its_end(on);
    a_signature_verifies(on);
}

fn a_name_starts_once(on: &On<'_>) {
    let started = |name: &str| on.aws.describe_execution(&(on.execution)(name)).unwrap();
    assert_eq!(started("one"), None);
    let input = r#"{"SLUICE_CLAIM":"pool/aws/1"}"#;
    assert_eq!(
        on.aws.start_execution(on.door, "one", input).unwrap(),
        Made::New
    );
    let other = r#"{"SLUICE_CLAIM":"pool/aws/2"}"#;
    assert_eq!(
        on.aws.start_execution(on.door, "one", other).unwrap(),
        Made::There
    );
    let one = started("one").expect("the start");
    assert_eq!((one.going, &one.input[..], &one.why), (false, input, &None));

    let arn = one.build.expect("its build");
    let builds = on.aws.batch_get_builds(std::slice::from_ref(&arn)).unwrap();
    let [build] = &builds[..] else {
        panic!("{builds:?}");
    };
    assert_eq!((&build.arn, &build.project[..]), (&arn, on.project));
    let claim = &build.settings.variables["SLUICE_CLAIM"];
    assert_eq!(
        (&claim.value[..], &claim.kind[..]),
        ("pool/aws/1", "PLAINTEXT")
    );
    let projects = on
        .aws
        .batch_get_projects(&[on.project.into(), "none".into()]);
    let projects = projects.unwrap();
    let [project] = &projects[..] else {
        panic!("{projects:?}");
    };
    assert_eq!(project.settings.each, build.settings.each);
    let unknown = format!("{arn}0");
    assert!(on.aws.batch_get_builds(&[unknown]).unwrap().is_empty());
    assert!(on.aws.batch_get_builds(&[]).unwrap().is_empty());
}

fn a_file_is_written_once(on: &On<'_>) {
    let none = BTreeMap::new();
    let named = BTreeMap::from([("policy".to_string(), "abc".to_string())]);
    let put = |bytes: &[u8], metadata| {
        let content = Content::Bytes(bytes);
        on.aws
            .put_new(on.bucket, "in/a", content, metadata)
            .unwrap()
    };
    assert_eq!(put(b"first", &named), Made::New);
    assert_eq!(put(b"second", &none), Made::There);
    let get = |key: &str, to: &str, most| on.aws.get_object(on.bucket, key, &on.dir.join(to), most);
    assert_eq!(get("in/a", "a", 5).unwrap(), Some(named));
    assert_eq!(std::fs::read(on.dir.join("a")).unwrap(), b"first");
    assert!(
        get("in/a", "short", 4).is_err(),
        "more bytes than asked for"
    );
    assert_eq!(get("in/none", "none", 5).unwrap(), None);

    let file = on.dir.join("file");
    std::fs::write(&file, b"of a file").unwrap();
    let put = on
        .aws
        .put_new(on.bucket, "in/file", Content::File(&file), &none);
    assert_eq!(put.unwrap(), Made::New);
    assert_eq!(get("in/file", "again", 9).unwrap(), Some(none));
    assert_eq!(std::fs::read(on.dir.join("again")).unwrap(), b"of a file");
}

fn an_address_reads_one_file_until_its_end(on: &On<'_>) {
    let hour = Duration::from_secs(3600);
    let address = on.aws.signed_address(on.bucket, "in/a", hour).unwrap();
    let read = |address: &str, to: &str, most| on.addresses.read(address, &on.dir.join(to), most);
    read(&address, "by-address", 5).unwrap();
    assert_eq!(std::fs::read(on.dir.join("by-address")).unwrap(), b"first");
    assert!(read(&address, "too-short", 4).is_err());
    let other = address.replace("in/a", "in/file");
    assert_ne!(other, address);
    assert!(
        read(&other, "other", 9).is_err(),
        "it reads its own file alone"
    );
    (on.pass)(hour + Duration::from_secs(1));
    let ended = format!("{:#}", read(&address, "ended", 5).unwrap_err());
    assert!(!ended.contains(&address), "{ended}");
}

fn a_signature_verifies(on: &On<'_>) {
    let (key, public) = on.key;
    let digest = [7; 32];
    let der = on.aws.sign(key, &digest).unwrap();
    let signature = Signature::from_der(&der).unwrap();
    let low = signature.normalize_s().unwrap_or(signature);
    public.verify_prehash(&digest, &low).unwrap();
    assert!(on.aws.sign(&format!("{key}0"), &digest).is_err());
    let half = on.aws.public_half(key).unwrap();
    assert_eq!(&VerifyingKey::from_public_key_der(&half).unwrap(), public);
    assert_eq!(on.aws.key_state(key).unwrap(), "Enabled");
    assert!(on.aws.public_half(&format!("{key}0")).is_err());
    assert!(on.aws.key_state(&format!("{key}0")).is_err());
    let (name, text) = on.secret;
    assert_eq!(on.aws.secret(name).unwrap(), text);
    assert!(on.aws.secret("none").is_err());
}
