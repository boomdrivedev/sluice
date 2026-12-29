//! AWS for the tests: the doors of a pool, its builds and projects, a bucket
//! that takes each file once, addresses that end, and P-256 keys. It passes
//! the suite of its folder, and a test's program can hold it too, so it names
//! nothing of sluice but the trait.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use anyhow::{anyhow, bail, Context as _, Result};
use chrono::{DateTime, TimeZone as _, Utc};
use p256::ecdsa::signature::hazmat::PrehashSigner as _;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::EncodePublicKey as _;

use super::aws::{
    Addresses, Aws, Build, Content, Execution, Made, Project, Reach, Session, Variable,
};

pub const ACCOUNT: &str = "111122223333";
pub const REGION: &str = "us-west-2";

/// The host that the fake's addresses are at.
const ADDRESS: &str = "https://aws.fake/";

/// What the fake holds, and what was asked of it.
#[derive(Default)]
pub struct State {
    pub projects: BTreeMap<String, Project>,
    pub builds: Vec<Build>,
    /// Each start by its ARN.
    pub executions: BTreeMap<String, Execution>,
    /// Each file by `<bucket>/<key>`, with its metadata.
    pub files: BTreeMap<String, (Vec<u8>, BTreeMap<String, String>)>,
    pub keys: BTreeMap<String, SigningKey>,
    /// Each key that is not `Enabled`, with its state.
    pub key_states: BTreeMap<String, String>,
    pub secrets: BTreeMap<String, String>,
    /// Each call by its operation and what it named.
    pub calls: Vec<String>,
    /// The roles of which a session was taken.
    pub sessions: Vec<String>,
    /// Where set, a door ends with no build, with these words.
    pub no_build: Option<String>,
    /// Where set, no session is given, with these words.
    pub no_session: Option<String>,
    /// How far the clock moved on.
    passed: Duration,
}

/// One AWS, which every clone of it is.
#[derive(Clone, Default)]
pub struct Fake(Arc<Mutex<State>>);

impl Fake {
    pub fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn now(&self) -> DateTime<Utc> {
        Utc.timestamp_opt(1_798_000_000, 0).unwrap() + self.state().passed
    }

    pub fn pass(&self, by: Duration) {
        self.state().passed += by;
    }

    /// A project of `name`, with its door, whose build gets `variables`.
    pub fn with_project(self, name: &str, variables: &[(&str, &str)]) -> Fake {
        let mut project = Project {
            name: name.into(),
            arn: format!("arn:aws:codebuild:{REGION}:{ACCOUNT}:project/{name}"),
            ..Project::default()
        };
        for (setting, value) in [
            ("commands", "sluice job"),
            ("image", "example/image:1"),
            ("role", "arn:aws:iam::111122223333:role/of-the-build"),
        ] {
            project.settings.each.insert(setting.into(), value.into());
        }
        for (variable, value) in variables {
            project
                .settings
                .variables
                .insert((*variable).into(), plain(value));
        }
        self.state().projects.insert(name.into(), project);
        self
    }

    pub fn with_key(self, arn: &str, key: SigningKey) -> Fake {
        self.state().keys.insert(arn.into(), key);
        self
    }

    pub fn with_secret(self, name: &str, text: &str) -> Fake {
        self.state().secrets.insert(name.into(), text.into());
        self
    }

    /// The build `arn`, changed by `change`.
    pub fn change(&self, arn: &str, change: impl FnOnce(&mut Build)) {
        let mut state = self.state();
        let build = state.builds.iter_mut().find(|b| b.arn == arn);
        change(build.unwrap_or_else(|| panic!("no build {arn}")));
    }

    /// The build `arn` left its queue.
    pub fn leaves_queue(&self, arn: &str) {
        let now = self.now();
        self.change(arn, |b| b.left_queue = Some(now));
    }

    /// The build `arn` ended as `status`.
    pub fn ends(&self, arn: &str, status: &str) {
        self.leaves_queue(arn);
        self.change(arn, |b| b.status = status.into());
    }

    /// The builds of `project`, in the order started.
    pub fn builds_of(&self, project: &str) -> Vec<Build> {
        let builds = &self.state().builds;
        let of = builds.iter().filter(|b| b.project == project);
        of.cloned().collect()
    }

    fn called(&self, call: String) -> MutexGuard<'_, State> {
        let mut state = self.state();
        state.calls.push(call);
        state
    }
}

fn plain(value: &str) -> Variable {
    Variable {
        value: value.into(),
        kind: "PLAINTEXT".into(),
    }
}

/// `bytes` in the new file `into`, where they are `most` at most.
fn write(bytes: &[u8], into: &Path, most: u64) -> Result<()> {
    if bytes.len() as u64 > most {
        bail!("the file is more than {most} bytes");
    }
    std::fs::write(into, bytes).with_context(|| format!("writing {}", into.display()))
}

impl Aws for Fake {
    fn start_execution(&self, door: &str, name: &str, input: &str) -> Result<Made> {
        let mut state = self.called(format!("StartExecution {door} {name}"));
        let project = door.rsplit(':').next().unwrap_or_default().to_string();
        let Some(of) = state.projects.get(&project).cloned() else {
            bail!("StateMachineDoesNotExist: {door}");
        };
        let arn = format!("{}:{name}", door.replace(":stateMachine:", ":execution:"));
        if state.executions.contains_key(&arn) {
            return Ok(Made::There);
        }
        let given: BTreeMap<String, String> = serde_json::from_str(input)?;
        let build = match state.no_build.clone() {
            Some(_) => None,
            None => {
                let mut settings = of.settings.clone();
                settings
                    .variables
                    .extend(given.into_iter().map(|(name, value)| (name, plain(&value))));
                let id = format!("{project}:{:08}-build", state.builds.len() + 1);
                let arn = format!("arn:aws:codebuild:{REGION}:{ACCOUNT}:build/{id}");
                state.builds.push(Build {
                    arn: arn.clone(),
                    project,
                    status: "IN_PROGRESS".into(),
                    left_queue: None,
                    log: Some(format!("https://logs.aws.fake/{id}")),
                    session: false,
                    settings,
                });
                Some(arn)
            }
        };
        let why = state.no_build.clone();
        let execution = Execution {
            going: false,
            input: input.into(),
            build,
            why,
        };
        state.executions.insert(arn, execution);
        Ok(Made::New)
    }

    fn describe_execution(&self, execution: &str) -> Result<Option<Execution>> {
        let state = self.called(format!("DescribeExecution {execution}"));
        Ok(state.executions.get(execution).cloned())
    }

    fn batch_get_builds(&self, arns: &[String]) -> Result<Vec<Build>> {
        let state = self.called(format!("BatchGetBuilds {}", arns.join(" ")));
        let builds = state.builds.iter().filter(|b| arns.contains(&b.arn));
        Ok(builds.cloned().collect())
    }

    fn batch_get_projects(&self, names: &[String]) -> Result<Vec<Project>> {
        let state = self.called(format!("BatchGetProjects {}", names.join(" ")));
        let projects = names.iter().filter_map(|n| state.projects.get(n));
        Ok(projects.cloned().collect())
    }

    fn put_new(
        &self,
        bucket: &str,
        key: &str,
        content: Content<'_>,
        metadata: &BTreeMap<String, String>,
    ) -> Result<Made> {
        let mut state = self.called(format!("PutObject {bucket}/{key}"));
        let at = format!("{bucket}/{key}");
        if state.files.contains_key(&at) {
            return Ok(Made::There);
        }
        let bytes = match content {
            Content::Bytes(bytes) => bytes.to_vec(),
            Content::File(path) => std::fs::read(path)?,
        };
        state.files.insert(at, (bytes, metadata.clone()));
        Ok(Made::New)
    }

    fn signed_address(&self, bucket: &str, key: &str, lasts: Duration) -> Result<String> {
        let until = (self.now() + lasts).timestamp();
        let state = self.called(format!("sign {bucket}/{key} {}", lasts.as_secs()));
        drop(state);
        Ok(format!(
            "{ADDRESS}{bucket}/{key}?until={until}&signature={}",
            signature(&format!("{bucket}/{key}"), until)
        ))
    }

    fn get_object(
        &self,
        bucket: &str,
        key: &str,
        into: &Path,
        most: u64,
    ) -> Result<Option<BTreeMap<String, String>>> {
        let state = self.called(format!("GetObject {bucket}/{key}"));
        let Some((bytes, metadata)) = state.files.get(&format!("{bucket}/{key}")) else {
            return Ok(None);
        };
        write(bytes, into, most)?;
        Ok(Some(metadata.clone()))
    }

    fn sign(&self, key: &str, digest: &[u8; 32]) -> Result<Vec<u8>> {
        let state = self.called(format!("Sign {key}"));
        let key = state.keys.get(key);
        let key = key.ok_or_else(|| anyhow!("NotFoundException: no such key"))?;
        let signature: Signature = key.sign_prehash(digest)?;
        Ok(signature.to_der().as_bytes().to_vec())
    }

    fn key_state(&self, key: &str) -> Result<String> {
        let state = self.called(format!("DescribeKey {key}"));
        if !state.keys.contains_key(key) {
            bail!("NotFoundException: no such key");
        }
        let kept = state.key_states.get(key).cloned();
        Ok(kept.unwrap_or_else(|| "Enabled".into()))
    }

    fn public_half(&self, key: &str) -> Result<Vec<u8>> {
        let state = self.called(format!("GetPublicKey {key}"));
        let key = state.keys.get(key);
        let key = key.ok_or_else(|| anyhow!("NotFoundException: no such key"))?;
        let half = p256::PublicKey::from(key.verifying_key());
        Ok(half.to_public_key_der()?.as_bytes().to_vec())
    }

    fn secret(&self, name: &str) -> Result<String> {
        let state = self.called(format!("GetSecretValue {name}"));
        let text = state.secrets.get(name).cloned();
        text.ok_or_else(|| anyhow!("ResourceNotFoundException: no secret {name}"))
    }
}

/// What the fake's addresses are signed with: of the file and the end.
fn signature(at: &str, until: i64) -> String {
    let sum = at.bytes().fold(until as u64, |sum, b| {
        sum.wrapping_mul(1_099_511_628_211) ^ u64::from(b)
    });
    format!("{sum:016x}")
}

impl Addresses for Fake {
    fn read(&self, address: &str, into: &Path, most: u64) -> Result<()> {
        let read = || {
            let (at, query) = address.strip_prefix(ADDRESS)?.split_once("?until=")?;
            let (until, signed) = query.split_once("&signature=")?;
            Some((at, until.parse::<i64>().ok()?, signed))
        };
        let (at, until, signed) = read().ok_or_else(|| anyhow!("no address of S3's"))?;
        if signed != signature(at, until) || self.now().timestamp() > until {
            bail!("S3 answered 403");
        }
        let state = self.called(format!("read {at}"));
        let (bytes, _) = state
            .files
            .get(at)
            .ok_or_else(|| anyhow!("S3 answered 404"))?;
        write(bytes, into, most)
    }
}

impl Reach for Fake {
    fn session(&self, _region: &str, role: &str) -> Result<Session> {
        let until = self.now() + Duration::from_secs(3600);
        let mut state = self.state();
        if let Some(words) = &state.no_session {
            bail!("{words}");
        }
        state.sessions.push(role.into());
        drop(state);
        Ok(Session {
            aws: Arc::new(self.clone()),
            until,
        })
    }
}
