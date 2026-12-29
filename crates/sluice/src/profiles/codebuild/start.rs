//! What a build of a pool on CodeBuild is started with, and reads.
//!
//! Each text is read in its own form, and one of another form is refused by
//! its variable's name. A build gets its texts from whoever may start it, so
//! none of them is ever a part of a command line
//! (`a-confined-executor-is-started-with-names-alone@64f5ab7b5ac8`).

use std::collections::BTreeMap;

use anyhow::{bail, Context, Result};
use sluice_core::policy::KeyArn;

use super::names;
use crate::pool_hand_over::RunInputs;
use crate::signing::address::Address;
use crate::signing::sha256_hex;

pub const CLAIM: &str = "SLUICE_CLAIM";
pub const RUN: &str = "SLUICE_RUN";
pub const RUN_SHA256: &str = "SLUICE_RUN_SHA256";
pub const SOURCE: &str = "SLUICE_SOURCE";
pub const REPOSITORY: &str = "SLUICE_REPOSITORY";
pub const RUN_BUILD: &str = "SLUICE_RUN_BUILD";

/// The variables that a start gives the run machine.
pub const OF_A_RUN: [&str; 4] = [CLAIM, RUN, RUN_SHA256, SOURCE];

/// The variables that a start gives the sign machine.
pub const OF_A_SIGN: [&str; 5] = [REPOSITORY, CLAIM, RUN, RUN_SHA256, RUN_BUILD];

pub const POOL_NAME: &str = "POOL_NAME";
pub const POOL_BUCKET: &str = "POOL_BUCKET";
pub const POOL_KEY: &str = "POOL_KEY";
pub const POOL_APP_ID: &str = "POOL_APP_ID";
pub const POOL_APP_SECRET: &str = "POOL_APP_SECRET";
pub const POOL_PUSH: &str = "POOL_PUSH";
pub const POOL_REGISTRY: &str = "POOL_REGISTRY";

/// What CodeBuild calls its build, in the build.
const BUILD_ARN: &str = "CODEBUILD_BUILD_ARN";

/// The most bytes of the file that holds a run.
pub const RUN_FILE_MOST: u64 = 4 * 1024 * 1024;

/// The most checks that one run on CodeBuild holds.
const CHECKS_MOST: usize = 10_000;

/// A run as the file `run.json` holds it: the one type that writes the file
/// and reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunFile {
    pub run: RunInputs,
    pub bytes: Vec<u8>,
}

impl RunFile {
    pub fn of(run: RunInputs) -> Result<RunFile> {
        run.check(CHECKS_MOST)?;
        let bytes = serde_json::to_vec(&run)?;
        if bytes.len() as u64 > RUN_FILE_MOST {
            bail!("the run is more than {RUN_FILE_MOST} bytes");
        }
        Ok(RunFile { run, bytes })
    }

    /// The run that `bytes` hold, refused where their SHA-256 is not
    /// `sha256`.
    pub fn read(bytes: Vec<u8>, sha256: &str) -> Result<RunFile> {
        let got = sha256_hex(&bytes);
        if got != sha256 {
            bail!("the run has the SHA-256 {got}, and this build was started with {sha256}");
        }
        let run: RunInputs = serde_json::from_slice(&bytes).context("the run")?;
        run.check(CHECKS_MOST)?;
        Ok(RunFile { run, bytes })
    }

    pub fn sha256(&self) -> String {
        sha256_hex(&self.bytes)
    }
}

/// The variables of a build, each by its name.
pub type Variables = BTreeMap<String, String>;

/// The variable `name`, refused by its name where it is not there or `is`
/// refuses its form. Its text is said, since none of them is a secret, but
/// for `quiet`: an address that reads a file to whoever has it.
fn read(vars: &Variables, name: &str, what: &str, is: impl Fn(&str) -> bool) -> Result<String> {
    match vars.get(name) {
        Some(text) if !text.starts_with('-') && is(text) => Ok(text.clone()),
        Some(_) if matches!(name, RUN | SOURCE) => bail!("{name} is not {what}"),
        Some(text) => bail!("{name} is {text:?}, which is not {what}"),
        None => bail!("{name} is not set, so this is no build of a pool on CodeBuild"),
    }
}

fn each(text: &str, also: &[u8]) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || also.contains(&b))
}

fn hex(text: &str) -> bool {
    text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Whether `text` is a run's claim: `pool/<pool>/<n>-<revision>`.
pub fn is_claim(text: &str) -> bool {
    let Some((pool, rest)) = text.strip_prefix("pool/").and_then(|t| t.split_once('/')) else {
        return false;
    };
    let run = |rest: &str| {
        rest.split_once('-').is_some_and(|(n, revision)| {
            let digits = !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
            digits && !revision.is_empty() && hex(revision)
        })
    };
    text.len() <= 100 && !pool.starts_with('-') && each(pool, b"-_.") && run(rest)
}

fn is_sha256(text: &str) -> bool {
    text.len() == 64 && hex(text)
}

fn is_address(text: &str) -> bool {
    text.strip_prefix("https://")
        .is_some_and(|rest| each(rest, b"-._~:/?&=%+,@!*"))
}

/// Whether `text` is the ARN of a build of `project`'s own form.
fn is_build(text: &str) -> bool {
    let parts: Vec<&str> = text.split(':').collect();
    let ["arn", partition, "codebuild", region, account, project, id] = parts[..] else {
        return false;
    };
    let project = project.strip_prefix("build/").unwrap_or_default();
    let digits = account.len() == 12 && account.bytes().all(|b| b.is_ascii_digit());
    digits && [partition, region, id].iter().all(|t| each(t, b"-")) && each(project, b"-_")
}

fn is_pool(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_lowercase()) && text.len() <= 30 && each(text, b"-")
}

/// Whether `text` is a registry's host and a path in it, with no scheme.
fn is_registry(text: &str) -> bool {
    let part = |t: &str, also: &[u8]| each(t, also) && !t.starts_with(['-', '.']);
    text.split_once('/').is_some_and(|(host, path)| {
        host.contains('.') && part(host, b"-.:") && path.split('/').all(|p| part(p, b"-_."))
    })
}

fn claim(vars: &Variables) -> Result<String> {
    read(
        vars,
        CLAIM,
        "a run's claim, pool/<pool>/<n>-<revision>",
        is_claim,
    )
}

fn sha256(vars: &Variables) -> Result<String> {
    read(
        vars,
        RUN_SHA256,
        "a SHA-256 in lowercase hexadecimal",
        is_sha256,
    )
}

/// Of which build and pool this process is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Own {
    /// The build, by its ARN.
    pub build: String,
    pub pool: String,
    pub bucket: String,
}

impl Own {
    pub fn of(vars: &Variables) -> Result<Own> {
        Ok(Own {
            build: read(vars, BUILD_ARN, "the ARN of a build", is_build)?,
            pool: read(vars, POOL_NAME, "a pool's name", is_pool)?,
            bucket: read(vars, POOL_BUCKET, "a bucket's name", |t| each(t, b"-."))?,
        })
    }

    pub fn region(&self) -> &str {
        self.build.split(':').nth(3).unwrap_or_default()
    }

    /// The machine that this build is of.
    pub fn machine(&self) -> &str {
        machine_of(&self.build)
    }
}

/// The project of the build `arn`.
pub fn machine_of(arn: &str) -> &str {
    let project = arn.split(':').nth(5).unwrap_or_default();
    project.strip_prefix("build/").unwrap_or_default()
}

/// What the run machine was started with.
#[derive(Clone, PartialEq, Eq)]
pub struct OfRun {
    pub own: Own,
    pub claim: String,
    /// The address that reads the run.
    pub run: String,
    pub sha256: String,
    /// The address that reads the source.
    pub source: String,
}

impl OfRun {
    pub fn read(vars: &Variables) -> Result<OfRun> {
        let address = |name| read(vars, name, "a signed address of a file", is_address);
        Ok(OfRun {
            own: Own::of(vars)?,
            claim: claim(vars)?,
            run: address(RUN)?,
            sha256: sha256(vars)?,
            source: address(SOURCE)?,
        })
    }
}

/// What the sign machine was started with, and what its project gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfSign {
    pub own: Own,
    pub repository: Address,
    pub claim: String,
    /// The key of the file that holds the run.
    pub run: String,
    pub sha256: String,
    /// The build that ran the checks, by its ARN.
    pub run_build: String,
    /// The pool's key, by its ARN.
    pub key: String,
    pub app: u64,
    /// The name of the secret that holds the App's key.
    pub secret: String,
    /// The one push command that this machine runs, where the pool has one.
    pub push: Option<String>,
    /// The one registry that the push writes to, and the path in it.
    pub registry: String,
}

impl OfSign {
    pub fn read(vars: &Variables) -> Result<OfSign> {
        let on_github = |text: &str| {
            let address = Address::parse(text);
            names::on_github(address.as_ref()).is_ok_and(|(owner, name)| {
                let named = |t: &str| !t.starts_with(['-', '.']) && each(t, b"-_.");
                named(owner) && named(name)
            })
        };
        let what = "the address of a repository, https://github.com/<owner>/<name>";
        let repository = read(vars, REPOSITORY, what, on_github)?;
        let digits = |t: &str| t.parse::<u64>().is_ok() && t.bytes().all(|b| b.is_ascii_digit());
        let what = "the ARN of a key, and no alias";
        Ok(OfSign {
            own: Own::of(vars)?,
            repository: Address::parse(&repository).context("its address")?,
            claim: claim(vars)?,
            run: read(vars, RUN, "the key of a run's file", names::is_run_file)?,
            sha256: sha256(vars)?,
            run_build: read(vars, RUN_BUILD, "the ARN of a build", is_build)?,
            key: read(vars, POOL_KEY, what, |t| KeyArn::read(t).is_some())?,
            app: read(vars, POOL_APP_ID, "the id of a GitHub App", digits)?.parse()?,
            secret: read(vars, POOL_APP_SECRET, "a secret's name", |t| {
                each(t, b"-/_+=.@:")
            })?,
            push: match vars.get(POOL_PUSH).map(String::as_str) {
                None | Some("") => None,
                Some(push) => Some(crate::run_push::no_shell(push).context(POOL_PUSH)?.into()),
            },
            registry: read(
                vars,
                POOL_REGISTRY,
                "a registry and a path in it",
                is_registry,
            )?,
        })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use sluice_seams::Rev;

    pub fn run() -> RunInputs {
        RunInputs {
            branch: "main".into(),
            base: Rev::new("a".repeat(40)),
            combination: Some("12".into()),
            revision: Rev::new("b".repeat(40)),
            checks: vec!["a:test".into(), "b:test".into()],
            since: Some(Rev::new("a".repeat(40))),
            always: Vec::new(),
            system: Some("linux-x64".into()),
            no_replay: false,
        }
    }

    const ARN: &str = "arn:aws:codebuild:us-west-2:111122223333:build/acme-pool";

    /// The variables of a sign build, and those of a run build.
    fn variables() -> (Variables, Variables) {
        let of = |pairs: &[(&str, &str)]| -> Variables {
            pairs
                .iter()
                .map(|(n, v)| (n.to_string(), v.to_string()))
                .collect()
        };
        let sha256 = "0".repeat(64);
        let file = format!("in/{}/run.json", "1".repeat(32));
        let (run_build, sign_build) = (format!("{ARN}-run-linux-x64:1-a"), format!("{ARN}-sign:2"));
        let shared = [
            (POOL_NAME, "acme-pool"),
            (POOL_BUCKET, "acme-pool-111122223333-us-west-2"),
            (CLAIM, "pool/aws/12-4f2c9e1b7a30"),
            (RUN_SHA256, &sha256),
        ];
        let mut run = of(&shared);
        run.extend(of(&[
            (BUILD_ARN, &run_build),
            (
                RUN,
                "https://b.s3.us-west-2.amazonaws.com/in/1/run.json?X-Amz-Date=1&X=a%2Fb",
            ),
            (
                SOURCE,
                "https://b.s3.us-west-2.amazonaws.com/in/1/source.pack?X-Amz-Date=1",
            ),
        ]));
        let mut sign = of(&shared);
        sign.extend(of(&[
            (BUILD_ARN, &sign_build),
            (REPOSITORY, "https://github.com/acme/shop"),
            (RUN, &file),
            (RUN_BUILD, &run_build),
            (
                POOL_KEY,
                "arn:aws:kms:us-west-2:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab",
            ),
            (POOL_APP_ID, "4242"),
            (POOL_APP_SECRET, "acme-pool/app"),
            (POOL_PUSH, "timber push {folder}"),
            (
                POOL_REGISTRY,
                "111122223333.dkr.ecr.us-west-2.amazonaws.com/acme",
            ),
        ]));
        (sign, run)
    }

    #[test]
    fn each_text_of_a_start_is_read_in_its_own_form() {
        let (sign, run) = variables();
        let read = OfRun::read(&run).ok().unwrap();
        assert_eq!(read.own.region(), "us-west-2");
        assert_eq!(read.own.machine(), "acme-pool-run-linux-x64");
        let read = OfSign::read(&sign).unwrap();
        assert_eq!((read.app, read.own.machine()), (4242, "acme-pool-sign"));
        assert_eq!(read.push.as_deref(), Some("timber push {folder}"));
        let mut no_push = sign.clone();
        no_push.insert(POOL_PUSH.into(), String::new());
        assert_eq!(OfSign::read(&no_push).unwrap().push, None);

        let said = |vars: &Variables, name: &str| {
            let read = match vars.contains_key(REPOSITORY) || name == REPOSITORY {
                true => OfSign::read(vars).map(|_| ()),
                false => OfRun::read(vars).map(|_| ()),
            };
            let said = format!("{:#}", read.expect_err(name));
            assert!(said.starts_with(name), "{name}: {said}");
            said
        };
        for vars in [&sign, &run] {
            for (name, text) in vars {
                for other in [
                    format!("{text}'"),
                    format!("{text}\""),
                    format!("{text};touch y"),
                    format!("{text}$(touch y)"),
                    format!("{text}\n"),
                    format!("-{text}"),
                    "--upload-pack=x".to_string(),
                ] {
                    let mut vars = vars.clone();
                    vars.insert(name.clone(), other);
                    let said = said(&vars, name);
                    if text.starts_with("https://b.s3") {
                        assert!(!said.contains("X-Amz"), "an address is not said: {said}");
                    }
                }
                if name != POOL_PUSH && name != REPOSITORY {
                    let mut vars = vars.clone();
                    vars.remove(name);
                    assert!(said(&vars, name).contains("is not set"));
                }
            }
        }
        for (name, other) in [
            (REPOSITORY, "https://git.example.com/acme/shop"),
            (REPOSITORY, "https://github.com/acme/-shop"),
            (RUN, "in/../../run.json"),
            (POOL_KEY, "arn:aws:kms:us-west-2:111122223333:alias/pool"),
            (POOL_PUSH, "timber push {folder} | tee x"),
            (POOL_REGISTRY, ""),
            (POOL_REGISTRY, "registry.example.com"),
            (POOL_REGISTRY, "https://registry.example.com/acme"),
            (POOL_REGISTRY, "registry.example.com/../acme"),
        ] {
            let mut vars = sign.clone();
            vars.insert(name.into(), other.into());
            said(&vars, name);
        }

        let file = RunFile::of(super::tests::run()).unwrap();
        let read = RunFile::read(file.bytes.clone(), &file.sha256()).unwrap();
        assert_eq!(read, file);
        let mut other = file.bytes.clone();
        other.push(b' ');
        let e = RunFile::read(other, &file.sha256())
            .unwrap_err()
            .to_string();
        assert!(e.contains(&file.sha256()), "{e}");
        let mut many = super::tests::run();
        many.checks = (0..1_000).map(|n| format!("p{n}:test")).collect();
        let many = RunFile::of(many).unwrap();
        assert!(RunFile::read(many.bytes.clone(), &many.sha256()).is_ok());
        let mut branch = super::tests::run();
        branch.branch = "--upload-pack=x".into();
        assert!(RunFile::of(branch).is_err());
    }
}
