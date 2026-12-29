//! Each name of the seam between sluice and a pool on CodeBuild. A pool in
//! AWS is made with names that follow from its own, so a policy names its
//! region and its name alone, and any host works out the rest.

use std::collections::BTreeMap;

use anyhow::{bail, Context, Result};
use sha2::{Digest as _, Sha256};
use sluice_core::policy::{KeyArn, POOL_KEY};
use sluice_seams::Setting;

use crate::signing::address::Address;

/// How many times a run's signature is started at most.
pub const SIGNS: usize = 3;

/// The file that holds the run, in the folder of its start.
const RUN: &str = "run.json";

/// The file that holds the run's source, in the same folder.
const SOURCE: &str = "source.pack";

/// What a run build leaves, in the folder of its build.
pub const RUN_ZIP: &str = "sluice-run.zip";

/// What a sign build leaves, in the folder of its build.
pub use crate::run_push::SIGNED_RESULT;

/// The one host whose repositories a pool on CodeBuild serves.
const GITHUB: &str = "https://github.com/";

/// A pool in AWS, by the two that a policy names, its region and its name,
/// and by the account of its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Names {
    pub partition: String,
    pub region: String,
    pub account: String,
    pub pool: String,
}

impl Names {
    /// The pool of `kind`, as a policy that was read has it.
    pub fn of(kind: &(String, Setting)) -> Result<Names> {
        let table = match &kind.1 {
            Setting::Tables(t) => t.first(),
            _ => None,
        };
        let text = |key: &str| match table.and_then(|t| t.get(key)) {
            Some(Setting::Text(text)) => Ok(text.clone()),
            _ => bail!("a {} pool names no {key}", kind.0),
        };
        let key = KeyArn::read(&text(POOL_KEY)?);
        let key = key.context("the pool's key is no ARN of a key")?;
        Ok(Names::with(&key, text("region")?, text("pool")?))
    }

    /// The pool `pool` in `region`, in the account of `key`.
    pub fn with(key: &KeyArn, region: String, pool: String) -> Names {
        Names {
            partition: key.partition.clone(),
            region,
            account: key.account.clone(),
            pool,
        }
    }

    /// The machine that runs the checks on `runner`: its project and its
    /// door.
    pub fn run_machine(&self, runner: &str) -> String {
        format!("{}-run-{runner}", self.pool)
    }

    /// The machine that signs.
    pub fn sign_machine(&self) -> String {
        format!("{}-sign", self.pool)
    }

    pub fn bucket(&self) -> String {
        format!("{}-{}-{}", self.pool, self.account, self.region)
    }

    /// The role that a host takes, by its ARN.
    pub fn starter(&self) -> String {
        let (partition, account) = (&self.partition, &self.account);
        format!("arn:{partition}:iam::{account}:role/{}-starter", self.pool)
    }

    fn states(&self, what: &str) -> String {
        let (partition, region, account) = (&self.partition, &self.region, &self.account);
        format!("arn:{partition}:states:{region}:{account}:{what}")
    }

    /// The door of `machine`, by its ARN.
    pub fn door(&self, machine: &str) -> String {
        self.states(&format!("stateMachine:{machine}"))
    }

    /// The start `name` of the door of `machine`, by its ARN.
    pub fn execution(&self, machine: &str, name: &str) -> String {
        self.states(&format!("execution:{machine}:{name}"))
    }

    /// What the ARN of a build of this account and region begins with.
    pub fn builds(&self) -> String {
        let (partition, region, account) = (&self.partition, &self.region, &self.account);
        format!("arn:{partition}:codebuild:{region}:{account}:build/")
    }

    /// The names of the run under `claim`, of the repository at `address`.
    pub fn start(&self, address: &Address, claim: &str) -> Start {
        // One repository has one address in any case.
        let address = address.as_str().to_lowercase();
        let of = format!("{}\n{address}\n{claim}", self.pool);
        let hex: String = Sha256::digest(of.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Start(hex[..32].into())
    }
}

/// The name of one run's start, and the names made of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start(String);

impl Start {
    /// The name that the run machine is started under.
    pub fn run(&self) -> &str {
        &self.0
    }

    /// The names that the sign machine is started under, in order.
    pub fn signs(&self) -> [String; SIGNS] {
        std::array::from_fn(|n| format!("{}-sign-{}", self.0, n + 1))
    }

    /// The key of the file that holds the run.
    pub fn run_file(&self) -> String {
        format!("in/{}/{RUN}", self.0)
    }

    /// The key of the file that holds the source.
    pub fn source(&self) -> String {
        format!("in/{}/{SOURCE}", self.0)
    }
}

/// Whether `key` is one that [`Start::run_file`] makes.
pub fn is_run_file(key: &str) -> bool {
    let start = key
        .strip_prefix("in/")
        .and_then(|k| k.strip_suffix(RUN)?.strip_suffix('/'));
    start
        .is_some_and(|s| s.len() == 32 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// The key of the file `name` that the build `arn` leaves.
pub fn result(arn: &str, name: &str) -> String {
    format!("runs/{arn}/{name}")
}

/// What a start gives its build: each variable by its name.
pub type Input = BTreeMap<&'static str, String>;

/// The owner and the name of the repository at `address`, or why a pool on
/// CodeBuild serves none there.
pub fn on_github(address: Option<&Address>) -> Result<(&str, &str)> {
    let Some(address) = address else {
        bail!("a pool on CodeBuild reads repositories on github.com alone, and this one has no address");
    };
    let repository = address
        .as_str()
        .strip_prefix(GITHUB)
        .and_then(|path| path.split_once('/'))
        .filter(|(_, name)| !name.contains('/'));
    match repository {
        Some(repository) => Ok(repository),
        None => bail!(
            "a pool on CodeBuild reads repositories on github.com alone, and this one is at \
             {address}"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "arn:aws:kms:us-west-2:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab";

    fn names() -> Names {
        let key = KeyArn::read(KEY).unwrap();
        Names::with(&key, "us-west-2".into(), "acme-pool".into())
    }

    #[test]
    fn every_name_of_a_pool_follows_from_its_own() {
        let names = names();
        assert_eq!(names.run_machine("linux-x64"), "acme-pool-run-linux-x64");
        assert_eq!(names.sign_machine(), "acme-pool-sign");
        assert_eq!(names.bucket(), "acme-pool-111122223333-us-west-2");
        assert_eq!(
            names.starter(),
            "arn:aws:iam::111122223333:role/acme-pool-starter"
        );
        assert_eq!(
            names.door("acme-pool-sign"),
            "arn:aws:states:us-west-2:111122223333:stateMachine:acme-pool-sign"
        );
        assert_eq!(
            names.execution("acme-pool-sign", "x-sign-1"),
            "arn:aws:states:us-west-2:111122223333:execution:acme-pool-sign:x-sign-1"
        );
        let gov = KeyArn::read(&KEY.replace("arn:aws:", "arn:aws-us-gov:")).unwrap();
        let gov = Names::with(&gov, "us-gov-west-1".into(), "p".into());
        assert_eq!(
            gov.builds(),
            "arn:aws-us-gov:codebuild:us-gov-west-1:111122223333:build/"
        );

        let claim = "pool/aws/12-4f2c9e1b7a30";
        let of = |remote: &str| {
            let address = Address::of_remote(remote).unwrap();
            on_github(Some(&address)).unwrap();
            names.start(&address, claim)
        };
        let start = of("https://github.com/acme/shop");
        // What `printf 'acme-pool\nhttps://github.com/acme/shop\n<claim>' |
        // shasum -a 256` begins with, so another program makes the same.
        assert_eq!(start.run(), "65ed806a20ef9413761a9f4e4f3377b3");
        for remote in [
            "git@github.com:acme/shop.git",
            "ssh://git@github.com/Acme/Shop.git",
            "https://GitHub.com/ACME/shop.git/",
        ] {
            assert_eq!(of(remote), start, "{remote}");
        }
        assert_ne!(of("https://github.com/acme/site"), start);
        let address = Address::parse("https://github.com/acme/shop").unwrap();
        assert_ne!(names.start(&address, "pool/aws/13-4f2c9e1b7a30"), start);
        assert_eq!(start.signs()[2], format!("{}-sign-3", start.run()));
        assert_eq!(start.source(), format!("in/{}/source.pack", start.run()));
        assert!(is_run_file(&start.run_file()));
        assert!(!is_run_file("in/../run.json") && !is_run_file(&start.source()));

        for (remote, said) in [
            (
                "https://git.example.com/acme/shop",
                "is at https://git.example.com/acme/shop",
            ),
            ("https://github.com/acme", "is at https://github.com/acme"),
            ("/srv/git/shop.git", "has no address"),
        ] {
            let e = on_github(Address::of_remote(remote).as_ref()).unwrap_err();
            let e = e.to_string();
            assert!(e.contains("github.com alone") && e.contains(said), "{e}");
        }
    }
}
