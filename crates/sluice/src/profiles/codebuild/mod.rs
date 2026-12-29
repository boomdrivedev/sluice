//! AWS CodeBuild as a pool: one build runs a run's checks, and another signs
//! what it came to. `docs/codebuild-pool.md` says what sluice and the pool in
//! AWS ask of each other.
//!
//! [`Builds`] starts both on the host that leads a branch. Each start has a
//! name that follows from the claim, so a round that repeats starts nothing
//! twice, and any host finds what another started. Nothing of it is kept on
//! the host.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{bail, Context, Result};
use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use sluice_seams::{Job, Launch, Rev, Setting};

use crate::pool_hand_over::{verified_by_key, RunInputs};
use crate::profiles::checks::{AddressOf, Asked, Gone, Handed, Launcher, Signed};
use crate::signing::address::Address;
use crate::signing::sha256_hex;
use crate::source_pack::Source;
use aws::{Aws, Build, Content, Execution, Made, Reach, Session};
use names::{Names, Start};
use start::RunFile;

pub mod aws;
pub mod forge;
pub mod names;
pub mod proof;
pub mod sdk;
pub mod start;

#[cfg(test)]
mod builds_tests;
#[cfg(test)]
mod documents_tests;
#[cfg(test)]
pub(crate) mod fake;
#[cfg(test)]
mod suite;

/// How long the addresses of a start read their files.
const ADDRESS_LASTS: Duration = Duration::from_secs(60 * 60);

/// How long before its end a session is used no more.
const SESSION_LEFT: TimeDelta = TimeDelta::minutes(5);

/// The most bytes read of a signed result.
pub const RESULT_MOST: u64 = 16 * 1024 * 1024;

/// The metadata of a signed result that names the commit whose policy its
/// build pushed by.
pub const POLICY: &str = "policy";

/// The clock that a session's end is read against.
type Clock = Box<dyn Fn() -> DateTime<Utc> + Send + Sync>;

/// The pools on CodeBuild that a host starts builds on.
pub struct Builds {
    reach: Box<dyn Reach>,
    source: Box<dyn Source>,
    /// The repository's common git directory.
    common: PathBuf,
    address: AddressOf,
    now: Clock,
    /// The newest session of each role that a read may still use.
    held: Mutex<BTreeMap<String, Session>>,
}

/// Where the run machine's build of a claim stands.
enum Ran {
    /// No start of this claim is there.
    No,
    /// Its start goes, or its build waits for a machine.
    Waits,
    /// It ended with no build, for why.
    Unstarted(String),
    Runs(DateTime<Utc>),
    /// Its build ended, and not as succeeded.
    Failed(Build),
    /// Its build ended well, started with this input.
    Succeeded(Build, BTreeMap<String, String>),
}

/// Where the signature of a run whose build succeeded stands.
enum Signature {
    /// It is to be started, under this name.
    Owed(String),
    Goes,
    Signed(Build),
    /// Each start that it may have failed, the last with this log.
    Failed(Option<String>),
}

/// The input that `execution` was started with; none where it is no build's.
fn input_of(execution: &Execution) -> BTreeMap<String, String> {
    serde_json::from_str(&execution.input).unwrap_or_default()
}

/// Whether `input` started the run of `claim`, and of `sha256` where given.
fn is_of(input: &BTreeMap<String, String>, claim: &str, sha256: Option<&str>) -> bool {
    let has = |name: &str, text: &str| input.get(name).is_some_and(|t| t == text);
    has(start::CLAIM, claim) && sha256.is_none_or(|sha256| has(start::RUN_SHA256, sha256))
}

impl Builds {
    /// The pools of the repository whose common git directory is `common` and
    /// whose address at a remote `address` reads, reached through `reach`.
    pub fn new(
        reach: Box<dyn Reach>,
        source: Box<dyn Source>,
        common: PathBuf,
        address: AddressOf,
        now: Clock,
    ) -> Builds {
        Builds {
            reach,
            source,
            common,
            address,
            now,
            held: Mutex::default(),
        }
    }

    /// The address of the repository of `remote`, or why no pool on CodeBuild
    /// serves it. The sign build signs for the repository that this names, so
    /// it is the one that git reaches from here.
    fn address(&self, remote: Option<&str>) -> Result<Address> {
        let address = (self.address)(remote.unwrap_or("origin"))?;
        names::on_github(address.as_ref())?;
        address.context("an address on GitHub")
    }

    /// The names of the pool of `kind` and those of the run under `claim`.
    fn named(
        &self,
        kind: &(String, Setting),
        claim: &str,
        remote: Option<&str>,
    ) -> Result<(Names, Start)> {
        let names = Names::of(kind)?;
        let start = names.start(&self.address(remote)?, claim);
        Ok((names, start))
    }

    /// A session of the pool's starter that was just taken.
    fn new_session(&self, names: &Names) -> Result<Arc<dyn Aws>> {
        let role = names.starter();
        let session = self.reach.session(&names.region, &role)?;
        let aws = session.aws.clone();
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        held.insert(format!("{} {role}", names.region), session);
        Ok(aws)
    }

    /// A session of the pool's starter: the one that is held, until five
    /// minutes before its end.
    fn session(&self, names: &Names) -> Result<Arc<dyn Aws>> {
        let key = format!("{} {}", names.region, names.starter());
        let held = {
            let held = self.held.lock().unwrap_or_else(|e| e.into_inner());
            held.get(&key).cloned()
        };
        match held.filter(|s| (self.now)() < s.until - SESSION_LEFT) {
            Some(session) => Ok(session.aws),
            None => self.new_session(names),
        }
    }

    /// Where the run of `claim` stands on the machine of one of `runners`. A
    /// start under its name that was given another claim is none of it.
    fn ran<'r>(
        &self,
        aws: &dyn Aws,
        (names, start): (&Names, &Start),
        runners: impl Iterator<Item = &'r String>,
        claim: &str,
    ) -> Result<Ran> {
        for runner in runners {
            let execution = names.execution(&names.run_machine(runner), start.run());
            let Some(execution) = aws.describe_execution(&execution)? else {
                continue;
            };
            let input = input_of(&execution);
            if !is_of(&input, claim, None) {
                continue;
            }
            return Ok(match self.build_of(aws, &execution)? {
                None if execution.going => Ran::Waits,
                None => Ran::Unstarted(no_build(&execution)),
                Some(build) => match (build.status.as_str(), build.left_queue) {
                    ("IN_PROGRESS", None) => Ran::Waits,
                    ("IN_PROGRESS", Some(since)) => Ran::Runs(since),
                    ("SUCCEEDED", _) => Ran::Succeeded(build, input),
                    _ => Ran::Failed(build),
                },
            });
        }
        Ok(Ran::No)
    }

    /// The build that `execution` started; none where it started none, or
    /// none yet.
    fn build_of(&self, aws: &dyn Aws, execution: &Execution) -> Result<Option<Build>> {
        let Some(arn) = &execution.build else {
            return Ok(None);
        };
        let build = aws.batch_get_builds(std::slice::from_ref(arn))?.pop();
        match build {
            Some(build) => Ok(Some(build)),
            None => bail!("CodeBuild knows no build {arn}, which a start of this run names"),
        }
    }

    /// Where the signature of the run of `start` stands. One that failed is
    /// started again under the next name, and the run's checks never are.
    fn signature(&self, aws: &dyn Aws, names: &Names, start: &Start) -> Result<Signature> {
        let mut log = None;
        for name in start.signs() {
            let execution = names.execution(&names.sign_machine(), &name);
            let Some(execution) = aws.describe_execution(&execution)? else {
                return Ok(Signature::Owed(name));
            };
            match self.build_of(aws, &execution)? {
                None if execution.going => return Ok(Signature::Goes),
                None => log = Some(no_build(&execution)),
                Some(build) => match build.status.as_str() {
                    "IN_PROGRESS" => return Ok(Signature::Goes),
                    "SUCCEEDED" => return Ok(Signature::Signed(build)),
                    _ => log = build.log,
                },
            }
        }
        Ok(Signature::Failed(log))
    }

    /// Send what `launch` starts its build with, and answer the run's
    /// SHA-256. A file that is there already is this start's own, since its
    /// folder is named by the claim, but one that holds another run refuses
    /// the start.
    fn sent(&self, launch: &Launch, names: &Names, start: &Start) -> Result<String> {
        let run = RunFile::of(RunInputs {
            branch: launch.branch.clone(),
            base: launch.base.clone(),
            combination: launch.candidate.clone(),
            revision: launch.combination.clone(),
            checks: launch.checks.clone(),
            since: launch.since.clone(),
            always: launch.always.clone(),
            system: launch.system.clone(),
            no_replay: launch.no_replay,
        })?;
        let dir = tempfile::tempdir().context("making a folder for the run's source")?;
        let packed = dir.path().join("source.pack");
        self.source
            .pack(&self.common, &launch.base, &launch.combination, &packed)?;
        let (aws, bucket) = (self.session(names)?, names.bucket());
        let none = BTreeMap::new();
        aws.put_new(&bucket, &start.source(), Content::File(&packed), &none)?;
        let at = start.run_file();
        if aws.put_new(&bucket, &at, Content::Bytes(&run.bytes), &none)? == Made::There {
            let there = dir.path().join("run.json");
            let read = aws.get_object(&bucket, &at, &there, start::RUN_FILE_MOST)?;
            if read.is_none() || sha256_hex(&std::fs::read(&there)?) != run.sha256() {
                bail!("the file {at} of the bucket {bucket} holds another run");
            }
        }
        Ok(run.sha256())
    }
}

/// Why `execution` started no build.
fn no_build(execution: &Execution) -> String {
    let why = execution.why.as_deref();
    why.unwrap_or("AWS started no build, and says no reason")
        .into()
}

/// Where `log` is, as a sentence's last part.
fn log_at(what: &str, log: Option<&str>) -> String {
    log.map(|log| format!("; {what} is at {log}"))
        .unwrap_or_default()
}

fn rfc3339(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

impl Launcher for Builds {
    /// A remote that is not on github.com is served by no such pool, and
    /// neither is one from which git reaches another repository.
    fn cannot_ask(&self, pool: &str, remote: Option<&str>) -> Option<String> {
        let name = remote.unwrap_or("origin");
        let address = match (self.address)(name) {
            Ok(address) => address,
            Err(e) => return Some(format!("{e:#}")),
        };
        names::on_github(address.as_ref()).err()?;
        let host = address
            .as_ref()
            .and_then(|a| a.as_str().split('/').nth(2))
            .filter(|host| *host != "github.com");
        Some(format!(
            "[pools.{pool}] reads repositories on github.com alone, and {name} is {}",
            match host {
                Some(host) => format!("on {host}"),
                None => "no repository there".into(),
            }
        ))
    }

    /// Send the source and the run, sign their two addresses with a session
    /// that was just taken, since an address ends with its session, and start
    /// the run machine under the run's own name. A start that is there
    /// already is this one, where it was given this run.
    fn launch(&self, launch: &Launch) -> Result<()> {
        let remote = launch.remote.as_deref();
        let (names, start) = self.named(&launch.kind, &launch.claim, remote)?;
        let sha256 = self.sent(launch, &names, &start)?;
        let (aws, bucket) = (self.new_session(&names)?, names.bucket());
        let address = |key: String| aws.signed_address(&bucket, &key, ADDRESS_LASTS);
        let input = names::Input::from([
            (start::CLAIM, launch.claim.clone()),
            (start::RUN, address(start.run_file())?),
            (start::RUN_SHA256, sha256.clone()),
            (start::SOURCE, address(start.source())?),
        ]);
        let machine = names.run_machine(&launch.runner);
        let input = serde_json::to_string(&input)?;
        if aws.start_execution(&names.door(&machine), start.run(), &input)? == Made::There {
            let there = aws.describe_execution(&names.execution(&machine, start.run()))?;
            let there = there.as_ref().map(input_of).unwrap_or_default();
            if !is_of(&there, &launch.claim, Some(&sha256)) {
                bail!("{machine} was started as {} with another run", start.run());
            }
        }
        Ok(())
    }

    fn job(
        &self,
        kind: &(String, Setting),
        runners: &BTreeMap<String, String>,
        claim: &str,
        remote: Option<&str>,
    ) -> Result<Job> {
        let (names, start) = self.named(kind, claim, remote)?;
        let aws = self.session(&names)?;
        let lost = |why: String| Job::Ended {
            recorded: false,
            why: Some(why),
        };
        let build = match self.ran(&*aws, (&names, &start), runners.values(), claim)? {
            Ran::No => return Ok(Job::None),
            Ran::Waits => return Ok(Job::Queued),
            Ran::Unstarted(why) => return Ok(Job::Unstarted { why }),
            Ran::Runs(since) => {
                return Ok(Job::Running {
                    since: rfc3339(since),
                })
            }
            Ran::Failed(build) => {
                return Ok(lost(format!(
                    "{claim}'s build ended with no result{}",
                    log_at("its log", build.log.as_deref())
                )))
            }
            Ran::Succeeded(build, _) => build,
        };
        Ok(match self.signature(&*aws, &names, &start)? {
            Signature::Owed(_) | Signature::Goes => Job::Running {
                since: rfc3339(build.left_queue.unwrap_or_else(|| (self.now)())),
            },
            Signature::Signed(_) => Job::Ended {
                recorded: true,
                why: None,
            },
            Signature::Failed(log) => lost(format!(
                "{claim} was not signed after {} tries{}",
                names::SIGNS,
                log_at("the last log", log.as_deref())
            )),
        })
    }

    /// Nothing is started: no build leads a branch, so a wake that is lost
    /// only delays, as on GitHub.
    fn wake(&self, _: &(String, Setting), _: &str, _: Option<&str>) -> Result<()> {
        Ok(())
    }

    /// Start the sign machine for a run whose build succeeded, by names
    /// alone (`a-confined-executor-is-started-with-names-alone@64f5ab7b5ac8`):
    /// the claim and the run's SHA-256 are those that the run's own start was
    /// given.
    fn sign(&self, asked: &Asked<'_>) -> Result<()> {
        let claim = asked.of.claim;
        let (names, start) = self.named(asked.kind, claim, asked.remote)?;
        let aws = self.session(&names)?;
        let ran = self.ran(&*aws, (&names, &start), asked.runners.values(), claim)?;
        let Ran::Succeeded(build, given) = ran else {
            return Ok(());
        };
        let Signature::Owed(name) = self.signature(&*aws, &names, &start)? else {
            return Ok(());
        };
        let sha256 = given.get(start::RUN_SHA256);
        let sha256 = sha256.context("the run was started with no SHA-256")?;
        let input = names::Input::from([
            (
                start::REPOSITORY,
                self.address(asked.remote)?.as_str().to_string(),
            ),
            (start::CLAIM, claim.to_string()),
            (start::RUN, start.run_file()),
            (start::RUN_SHA256, sha256.clone()),
            (start::RUN_BUILD, build.arn),
        ]);
        let door = names.door(&names.sign_machine());
        // Another host may have started it since: the name is taken once.
        aws.start_execution(&door, &name, &serde_json::to_string(&input)?)?;
        Ok(())
    }

    /// What the sign build that a start of this run names left in its own
    /// folder, where the pool's key signed it of this very run in this
    /// repository.
    fn handed(&self, asked: &Asked<'_>) -> Result<Option<Handed>> {
        let claim = asked.of.claim;
        let (names, start) = self.named(asked.kind, claim, asked.remote)?;
        let aws = self.session(&names)?;
        let ran = self.ran(&*aws, (&names, &start), asked.runners.values(), claim)?;
        if !matches!(ran, Ran::Succeeded(..)) {
            return Ok(None);
        }
        let Signature::Signed(build) = self.signature(&*aws, &names, &start)? else {
            return Ok(None);
        };
        let dir = tempfile::tempdir().context("making a folder for a signed result")?;
        let into = dir.path().join(names::SIGNED_RESULT);
        let key = names::result(&build.arn, names::SIGNED_RESULT);
        let read = aws.get_object(&names.bucket(), &key, &into, RESULT_MOST)?;
        let Some(metadata) = read else {
            return Err(Gone(format!("the build {} keeps no signed result", build.arn)).into());
        };
        let bundle = std::fs::read(&into)?;
        let own = self.address(asked.remote)?;
        let signed = verified_by_key(&bundle, asked.signer, &own, &asked.of)
            .map(|run| Box::new(Signed { run, bundle }))
            .map_err(|e| format!("its signed result counts for nothing: {e:#}"));
        Ok(Some(Handed {
            signed,
            at: build.log,
            commit: metadata.get(POLICY).map(Rev::new),
        }))
    }
}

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
