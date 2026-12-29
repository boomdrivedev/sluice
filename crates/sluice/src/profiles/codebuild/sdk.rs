//! The calls of [`Aws`] through Amazon's clients, over rustls on ring. Each
//! runs on a runtime made for it alone, so its caller stays blocking, and
//! under sluice's one retry policy, with the clients' own retries off
//! (`every-call-to-a-remote-runs-under-one-retry-policy`).
//!
//! No setting of a call is taken from a variable of the process. A host's
//! session comes from the profile that its settings name, or from the machine
//! itself, and takes one role ([`Host`]). A build's comes from CodeBuild
//! ([`of_the_build`]).

use std::collections::BTreeMap;
use std::future::Future;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, bail, Context as _, Result};
use aws_config::provider_config::ProviderConfig;
use aws_config::retry::RetryConfig;
use aws_config::timeout::TimeoutConfig;
use aws_config::{BehaviorVersion, Region, SdkConfig};
use aws_runtime::env_config::file::{EnvConfigFileKind, EnvConfigFiles};
use aws_sdk_codebuild as codebuild;
use aws_sdk_codebuild::config::http::HttpResponse;
use aws_sdk_codebuild::error::{ProvideErrorMetadata, SdkError};
use aws_sdk_codebuild::types::{EnvironmentVariable, ProjectSource};
use aws_sdk_s3::presigning::PresigningConfig;
use aws_sdk_s3::primitives::ByteStream;
use aws_sdk_sts::config::{
    Credentials, ProvideCredentials, SharedCredentialsProvider, SharedHttpClient,
};
use aws_smithy_async::rt::sleep::TokioSleep;
use aws_smithy_async::time::SystemTimeSource;
use aws_smithy_http_client::tls::{self, rustls_provider::CryptoMode};
use chrono::{DateTime, Utc};
use sluice_seams::Unanswered;

use super::aws::{
    Addresses, Aws, Build, Content, Execution, Made, Project, Reach, Session, Settings, Variable,
};
use crate::instance;
use crate::retry::{Failed, Judged, Kind, Policy};

/// How long one try of a call may take that carries a run's files.
const TRANSFER: Duration = Duration::from_secs(30 * 60);

/// How long a session of the pool's role lasts: the most that AWS gives a
/// session that another one took.
const SESSION: Duration = Duration::from_secs(60 * 60);

/// The client that every call is made through.
fn https() -> SharedHttpClient {
    aws_smithy_http_client::Builder::new()
        .tls_provider(tls::Provider::Rustls(CryptoMode::Ring))
        .build_https()
}

fn timeouts(whole: Duration) -> TimeoutConfig {
    TimeoutConfig::builder()
        .connect_timeout(weir_bounded::TRY_FOR)
        .operation_attempt_timeout(whole)
        .operation_timeout(whole)
        .build()
}

/// A failed try.
type Try<T> = std::result::Result<T, Failed<anyhow::Error>>;

/// `op` under `policy` as a call of `kind`, each try on the call's own
/// runtime. A write whose answer never came fails [`Unanswered`], for its
/// caller to look up before it is made again.
fn call<T, F>(policy: &Policy, what: &str, kind: Kind, op: impl Fn() -> F) -> Result<T>
where
    F: Future<Output = Try<T>>,
{
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("making a runtime for a call to AWS")?;
    policy
        .run(kind, |_| runtime.block_on(op()))
        .map_err(|stopped| match stopped.judged {
            Judged::Unknown if kind == Kind::Write => Unanswered(format!(
                "{what}: {:#}; whether AWS did it is read before it is asked again",
                stopped.error
            ))
            .into(),
            _ => stopped.into_error().context(what.to_string()),
        })
}

/// The codes AWS answers a call whose session it refused.
const REFUSED: [&str; 6] = [
    "ExpiredToken",
    "ExpiredTokenException",
    "InvalidClientTokenId",
    "UnrecognizedClientException",
    "InvalidSignatureException",
    "RequestExpired",
];

/// The codes AWS answers a call that it would not judge just then.
const THROTTLED: [&str; 7] = [
    "Throttling",
    "ThrottlingException",
    "ThrottledException",
    "TooManyRequestsException",
    "RequestLimitExceeded",
    "SlowDown",
    "ConditionalRequestConflict",
];

/// How a failed call stands, in AWS's words where it answered.
fn failed<E>(error: SdkError<E, HttpResponse>) -> Failed<anyhow::Error>
where
    E: ProvideErrorMetadata + std::error::Error + Send + Sync + 'static,
{
    let judged = match &error {
        SdkError::ConstructionFailure(_) => Judged::Answered,
        SdkError::DispatchFailure(d) if !d.is_io() && !d.is_timeout() => Judged::Never,
        SdkError::ServiceError(s) => {
            let status = s.raw().status().as_u16();
            match error.code() {
                // The session is the caller's, and a new one is the caller's
                // to take.
                Some(code) if REFUSED.contains(&code) => Judged::Answered,
                Some(code) if THROTTLED.contains(&code) => Judged::Never,
                _ if status == 429 => Judged::Never,
                _ if status >= 500 => Judged::Unknown,
                _ => Judged::Answered,
            }
        }
        _ => Judged::Unknown,
    };
    let said = match (error.code(), error.message()) {
        (Some(code), Some(message)) => format!("{code}: {message}"),
        (Some(code), None) => code.to_string(),
        _ => words(&error),
    };
    Failed::new(judged, anyhow!(said))
}

/// The words of `error` and of each error under it, each once.
fn words(error: &(dyn std::error::Error + 'static)) -> String {
    let mut said: Vec<String> = Vec::new();
    let mut at = Some(error);
    while let Some(e) = at {
        let of_it = e.to_string();
        if said.last() != Some(&of_it) {
            said.push(of_it);
        }
        at = e.source();
    }
    said.join(": ")
}

/// An answer of AWS's that lacks what it always has.
fn lacks(what: &str) -> Failed<anyhow::Error> {
    Failed::new(Judged::Answered, anyhow!("AWS answered no {what}"))
}

/// A failure of this computer, which no later try mends.
fn here(e: anyhow::Error) -> Failed<anyhow::Error> {
    Failed::new(Judged::Answered, e)
}

fn time(t: Option<&aws_smithy_types::DateTime>) -> Option<DateTime<Utc>> {
    t.and_then(|t| DateTime::from_timestamp(t.secs(), t.subsec_nanos()))
}

/// The calls of one session, in one region.
pub struct Sdk {
    config: SdkConfig,
    policy: Arc<Policy>,
}

impl Sdk {
    fn new(
        region: &str,
        credentials: impl ProvideCredentials + 'static,
        client: SharedHttpClient,
        policy: Arc<Policy>,
    ) -> Sdk {
        let config = SdkConfig::builder()
            .behavior_version(BehaviorVersion::latest())
            .region(Region::new(region.to_string()))
            .credentials_provider(SharedCredentialsProvider::new(credentials))
            .http_client(client)
            .retry_config(RetryConfig::disabled())
            .timeout_config(timeouts(weir_bounded::TRY_FOR))
            .sleep_impl(TokioSleep::new())
            .time_source(SystemTimeSource::new())
            .build();
        Sdk { config, policy }
    }

    fn call<T, F>(&self, what: &str, kind: Kind, op: impl Fn() -> F) -> Result<T>
    where
        F: Future<Output = Try<T>>,
    {
        call(&self.policy, what, kind, op)
    }

    /// The bucket's client, whose calls carry a run's files.
    fn files(&self) -> aws_sdk_s3::Client {
        let config = self.config.to_builder().timeout_config(timeouts(TRANSFER));
        aws_sdk_s3::Client::new(&config.build())
    }
}

impl Aws for Sdk {
    fn start_execution(&self, door: &str, name: &str, input: &str) -> Result<Made> {
        let client = aws_sdk_sfn::Client::new(&self.config);
        self.call(&format!("StartExecution {name}"), Kind::Write, || {
            let start = client.start_execution();
            let start = start.state_machine_arn(door).name(name).input(input);
            async move {
                match start.send().await {
                    Ok(_) => Ok(Made::New),
                    Err(e) if e.code() == Some("ExecutionAlreadyExists") => Ok(Made::There),
                    Err(e) => Err(failed(e)),
                }
            }
        })
    }

    fn describe_execution(&self, execution: &str) -> Result<Option<Execution>> {
        use aws_sdk_sfn::types::ExecutionStatus::{PendingRedrive, Running, Succeeded};
        let client = aws_sdk_sfn::Client::new(&self.config);
        self.call(
            &format!("DescribeExecution {execution}"),
            Kind::Read,
            || {
                let ask = client.describe_execution().execution_arn(execution);
                async move {
                    let of = match ask.send().await {
                        Ok(of) => of,
                        Err(e) if e.code() == Some("ExecutionDoesNotExist") => return Ok(None),
                        Err(e) => return Err(failed(e)),
                    };
                    let build = of
                        .output()
                        .and_then(|o| serde_json::from_str::<serde_json::Value>(o).ok())
                        .and_then(|o| o["Build"]["Arn"].as_str().map(String::from));
                    let why = match of.status() {
                        Running | PendingRedrive | Succeeded => None,
                        status => {
                            let said = [of.error(), of.cause()];
                            let said: Vec<&str> = said.into_iter().flatten().collect();
                            Some(match said.is_empty() {
                                true => status.as_str().to_string(),
                                false => said.join(": "),
                            })
                        }
                    };
                    Ok(Some(Execution {
                        going: matches!(of.status(), Running | PendingRedrive),
                        input: of.input().unwrap_or_default().into(),
                        build,
                        why,
                    }))
                }
            },
        )
    }

    fn batch_get_builds(&self, arns: &[String]) -> Result<Vec<Build>> {
        if arns.is_empty() {
            return Ok(Vec::new());
        }
        let client = codebuild::Client::new(&self.config);
        self.call("BatchGetBuilds", Kind::Read, || {
            let ask = client.batch_get_builds().set_ids(Some(arns.to_vec()));
            async move {
                let got = ask.send().await.map_err(failed)?;
                Ok(got.builds().iter().map(build_of).collect())
            }
        })
    }

    fn batch_get_projects(&self, names: &[String]) -> Result<Vec<Project>> {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let client = codebuild::Client::new(&self.config);
        self.call("BatchGetProjects", Kind::Read, || {
            let ask = client.batch_get_projects().set_names(Some(names.to_vec()));
            async move {
                let got = ask.send().await.map_err(failed)?;
                Ok(got.projects().iter().map(project_of).collect())
            }
        })
    }

    fn put_new(
        &self,
        bucket: &str,
        key: &str,
        content: Content<'_>,
        metadata: &BTreeMap<String, String>,
    ) -> Result<Made> {
        let client = self.files();
        self.call(&format!("PutObject {key}"), Kind::Write, || {
            let put = client.put_object().bucket(bucket).key(key);
            let put = put
                .if_none_match("*")
                .set_metadata(Some(metadata.clone().into_iter().collect()));
            async move {
                let body = match content {
                    Content::Bytes(bytes) => ByteStream::from(bytes.to_vec()),
                    Content::File(path) => ByteStream::from_path(path)
                        .await
                        .with_context(|| format!("reading {}", path.display()))
                        .map_err(here)?,
                };
                match put.body(body).send().await {
                    Ok(_) => Ok(Made::New),
                    Err(e) if e.code() == Some("PreconditionFailed") => Ok(Made::There),
                    Err(e) => Err(failed(e)),
                }
            }
        })
    }

    fn signed_address(&self, bucket: &str, key: &str, lasts: Duration) -> Result<String> {
        let client = aws_sdk_s3::Client::new(&self.config);
        let until = PresigningConfig::expires_in(lasts).context("an address's time")?;
        self.call(&format!("signing the address of {key}"), Kind::Read, || {
            let get = client.get_object().bucket(bucket).key(key);
            let until = until.clone();
            async move {
                let signed = get.presigned(until).await.map_err(failed)?;
                Ok(signed.uri().to_string())
            }
        })
    }

    fn get_object(
        &self,
        bucket: &str,
        key: &str,
        into: &Path,
        most: u64,
    ) -> Result<Option<BTreeMap<String, String>>> {
        let client = self.files();
        self.call(&format!("GetObject {key}"), Kind::Read, || {
            let get = client.get_object().bucket(bucket).key(key);
            async move {
                let got = match get.send().await {
                    Ok(got) => got,
                    Err(e) if e.code() == Some("NoSuchKey") => return Ok(None),
                    Err(e) => return Err(failed(e)),
                };
                let metadata = got.metadata().cloned().unwrap_or_default();
                let mut body = got.body;
                let mut file = Bounded::new(into, most).map_err(here)?;
                while let Some(part) = body
                    .try_next()
                    .await
                    .map_err(|e| Failed::new(Judged::Unknown, anyhow!(words(&e))))?
                {
                    file.take(&part).map_err(here)?;
                }
                Ok(Some(metadata.into_iter().collect()))
            }
        })
    }

    fn sign(&self, key: &str, digest: &[u8; 32]) -> Result<Vec<u8>> {
        use aws_sdk_kms::types::{MessageType, SigningAlgorithmSpec};
        let client = aws_sdk_kms::Client::new(&self.config);
        self.call(&format!("Sign {key}"), Kind::Read, || {
            let sign = client
                .sign()
                .key_id(key)
                .message(aws_sdk_kms::primitives::Blob::new(digest.to_vec()))
                .message_type(MessageType::Digest)
                .signing_algorithm(SigningAlgorithmSpec::EcdsaSha256);
            async move {
                let signed = sign.send().await.map_err(failed)?;
                let signature = signed.signature().ok_or_else(|| lacks("signature"))?;
                Ok(signature.as_ref().to_vec())
            }
        })
    }

    fn key_state(&self, key: &str) -> Result<String> {
        let client = aws_sdk_kms::Client::new(&self.config);
        self.call(&format!("DescribeKey {key}"), Kind::Read, || {
            let describe = client.describe_key().key_id(key);
            async move {
                let got = describe.send().await.map_err(failed)?;
                let state = got.key_metadata().and_then(|k| k.key_state());
                Ok(state.ok_or_else(|| lacks("key's state"))?.as_str().into())
            }
        })
    }

    fn public_half(&self, key: &str) -> Result<Vec<u8>> {
        let client = aws_sdk_kms::Client::new(&self.config);
        self.call(&format!("GetPublicKey {key}"), Kind::Read, || {
            let get = client.get_public_key().key_id(key);
            async move {
                let got = get.send().await.map_err(failed)?;
                let half = got.public_key().ok_or_else(|| lacks("public key"))?;
                Ok(half.as_ref().to_vec())
            }
        })
    }

    fn secret(&self, name: &str) -> Result<String> {
        let client = aws_sdk_secretsmanager::Client::new(&self.config);
        self.call(&format!("GetSecretValue {name}"), Kind::Read, || {
            let get = client.get_secret_value().secret_id(name);
            async move {
                let got = get.send().await.map_err(failed)?;
                let text = got.secret_string().ok_or_else(|| lacks("text in it"))?;
                Ok(text.to_string())
            }
        })
    }
}

/// A new file that takes `most` bytes at most.
struct Bounded {
    file: std::fs::File,
    left: u64,
    most: u64,
}

impl Bounded {
    fn new(into: &Path, most: u64) -> Result<Bounded> {
        let file = std::fs::File::create(into);
        Ok(Bounded {
            file: file.with_context(|| format!("writing {}", into.display()))?,
            left: most,
            most,
        })
    }

    fn take(&mut self, part: &[u8]) -> Result<()> {
        let Some(left) = self.left.checked_sub(part.len() as u64) else {
            bail!("the file is more than {} bytes", self.most);
        };
        self.left = left;
        self.file.write_all(part).context("writing the file")
    }
}

fn build_of(b: &codebuild::types::Build) -> Build {
    use codebuild::types::BuildPhaseType::Queued;
    let queued = b.phases().iter().find(|p| p.phase_type() == Some(&Queued));
    let mut settings = b.environment().map(machine).unwrap_or_default();
    sources(&mut settings, b.source(), b.secondary_sources());
    let texts = [
        ("role", b.service_role()),
        ("version of the source", b.source_version()),
    ];
    rest(&mut settings, texts, b.cache());
    Build {
        arn: b.arn().unwrap_or_default().into(),
        project: b.project_name().unwrap_or_default().into(),
        status: b.build_status().map_or("", |s| s.as_str()).into(),
        left_queue: queued.and_then(|p| time(p.end_time())),
        log: b.logs().and_then(|l| l.deep_link()).map(String::from),
        session: b
            .debug_session()
            .is_some_and(|s| s.session_enabled() == Some(true)),
        settings,
    }
}

fn project_of(p: &codebuild::types::Project) -> Project {
    let mut settings = p.environment().map(machine).unwrap_or_default();
    sources(&mut settings, p.source(), p.secondary_sources());
    let texts = [
        ("role", p.service_role()),
        ("version of the source", p.source_version()),
    ];
    rest(&mut settings, texts, p.cache());
    Project {
        name: p.name().unwrap_or_default().into(),
        arn: p.arn().unwrap_or_default().into(),
        settings,
    }
}

/// What a start could change of the machine itself.
fn machine(e: &codebuild::types::ProjectEnvironment) -> Settings {
    let fleet = e.fleet().and_then(|f| f.fleet_arn());
    let pulls = e.image_pull_credentials_type().map(|t| t.as_str());
    let registry = e.registry_credential().map(|r| r.credential());
    let kernel = e.host_kernel().map(|k| k.as_str());
    let size = match e.compute_configuration() {
        Some(of) => format!("{} {of:?}", e.compute_type().as_str()),
        None => e.compute_type().as_str().into(),
    };
    let each = [
        ("type of machine", e.r#type().as_str().to_string()),
        ("size of machine", size),
        ("image", e.image().into()),
        (
            "role that pulls the image",
            pulls.unwrap_or_default().into(),
        ),
        ("registry's credential", registry.unwrap_or_default().into()),
        ("certificate", e.certificate().unwrap_or_default().into()),
        ("kernel", kernel.unwrap_or_default().into()),
        ("fleet", fleet.unwrap_or_default().into()),
        (
            "privileged mode",
            e.privileged_mode().unwrap_or(false).to_string(),
        ),
    ];
    Settings {
        each: each.map(|(name, value)| (name.into(), value)).into(),
        variables: e.environment_variables().iter().map(variable).collect(),
    }
}

fn variable(v: &EnvironmentVariable) -> (String, Variable) {
    let kind = v.r#type().map_or("PLAINTEXT", |t| t.as_str());
    let of = Variable {
        value: v.value().into(),
        kind: kind.into(),
    };
    (v.name().into(), of)
}

/// The source and the commands, which are in the source.
fn sources(settings: &mut Settings, one: Option<&ProjectSource>, more: &[ProjectSource]) {
    let text = |s: &ProjectSource| {
        let at = s.location().unwrap_or_default();
        format!("{} {at}", s.r#type().as_str()).trim().to_string()
    };
    let commands = one.and_then(|s| s.buildspec()).unwrap_or_default();
    let more: Vec<String> = more.iter().map(text).collect();
    settings.each.extend([
        ("source".to_string(), one.map(text).unwrap_or_default()),
        ("commands".to_string(), commands.to_string()),
        ("other sources".to_string(), more.join(", ")),
    ]);
}

fn rest(
    settings: &mut Settings,
    texts: [(&str, Option<&str>); 2],
    cache: Option<&codebuild::types::ProjectCache>,
) {
    for (name, text) in texts {
        settings
            .each
            .insert(name.into(), text.unwrap_or_default().into());
    }
    let cache = cache.map(|c| {
        let modes: Vec<&str> = c.modes().iter().map(|m| m.as_str()).collect();
        let at = c.location().unwrap_or_default();
        format!("{} {at} {}", c.r#type().as_str(), modes.join(" "))
    });
    // A project with no cache and one of the type NO_CACHE are one.
    let cache = cache.map(|c| c.trim().to_string());
    let cache = cache.filter(|c| c != "NO_CACHE").unwrap_or_default();
    settings.each.insert("cache".into(), cache);
}

/// How a host reaches AWS: as the profile that its settings name, read from
/// `~/.aws` alone, or as the machine itself.
pub struct Host {
    profile: Option<String>,
    files: EnvConfigFiles,
    client: SharedHttpClient,
    policy: Arc<Policy>,
}

impl Host {
    /// As `aws`, the host's `[aws]`, says, with the AWS files of `home`.
    pub fn new(aws: &instance::Aws, home: &Path, policy: Arc<Policy>) -> Host {
        let folder: PathBuf = home.join(".aws");
        let files = EnvConfigFiles::builder()
            .with_file(EnvConfigFileKind::Config, folder.join("config"))
            .with_file(EnvConfigFileKind::Credentials, folder.join("credentials"))
            .build();
        Host {
            profile: aws.profile.clone(),
            files,
            client: https(),
            policy,
        }
    }

    /// Whom AWS refused, as a person knows it.
    fn who(&self) -> String {
        match &self.profile {
            Some(profile) => format!("the profile {profile}"),
            None => "this machine's own identity".into(),
        }
    }

    async fn credentials(&self, region: &str) -> Try<Credentials> {
        let reach = ProviderConfig::without_region()
            .with_region(Some(Region::new(region.to_string())))
            .with_behavior_version(Some(BehaviorVersion::latest()))
            .with_http_client(self.client.clone())
            .with_retry_config(RetryConfig::disabled())
            .with_timeout_config(timeouts(weir_bounded::TRY_FOR));
        let given = match &self.profile {
            Some(profile) => {
                aws_config::profile::ProfileFileCredentialsProvider::builder()
                    .configure(&reach)
                    .profile_name(profile)
                    .profile_files(self.files.clone())
                    .build()
                    .provide_credentials()
                    .await
            }
            None => {
                aws_config::imds::credentials::ImdsCredentialsProvider::builder()
                    .configure(&reach)
                    .build()
                    .provide_credentials()
                    .await
            }
        };
        given.map_err(|e| here(anyhow!(words(&e))))
    }

    async fn takes(&self, region: &str, role: &str) -> Try<Credentials> {
        let own = self.credentials(region).await?;
        let policy = self.policy.clone();
        let config = Sdk::new(region, own, self.client.clone(), policy).config;
        let taken = aws_sdk_sts::Client::new(&config)
            .assume_role()
            .role_arn(role)
            .role_session_name("sluice")
            .duration_seconds(SESSION.as_secs() as i32)
            .send()
            .await
            .map_err(failed)?;
        let of = taken.credentials().ok_or_else(|| lacks("session"))?;
        let until = std::time::SystemTime::try_from(*of.expiration())
            .map_err(|e| here(anyhow!("the end of the session: {e}")))?;
        Ok(Credentials::new(
            of.access_key_id(),
            of.secret_access_key(),
            Some(of.session_token().into()),
            Some(until),
            "sluice",
        ))
    }
}

impl Reach for Host {
    fn session(&self, region: &str, role: &str) -> Result<Session> {
        let what = format!("AWS refused {}", self.who());
        let taken = call(&self.policy, &what, Kind::Read, || self.takes(region, role))?;
        let until = taken.expiry().context("a session with no end")?;
        let sdk = Sdk::new(region, taken, self.client.clone(), self.policy.clone());
        Ok(Session {
            aws: Arc::new(sdk),
            until: until.into(),
        })
    }
}

/// The calls of the build that this process runs in, as the build's own role,
/// whose session is read once and kept in memory alone.
pub fn of_the_build(region: &str, policy: Arc<Policy>) -> Result<Sdk> {
    let client = https();
    let reach = ProviderConfig::without_region()
        .with_behavior_version(Some(BehaviorVersion::latest()))
        .with_http_client(client.clone());
    let role = Arc::new(
        aws_config::ecs::EcsCredentialsProvider::builder()
            .configure(&reach)
            .build(),
    );
    // The provider reads where its credentials are with its first answer, and
    // keeps that in memory, so it goes on with the variables gone. Each call
    // asks it anew, so a build outlives one session.
    call(&policy, "reading the build's own role", Kind::Read, || {
        let role = role.clone();
        async move {
            let given = role.provide_credentials().await;
            given.map_err(|e| here(anyhow!(words(&e))))
        }
    })?;
    Ok(Sdk::new(
        region,
        SharedCredentialsProvider::from(role as Arc<dyn ProvideCredentials>),
        client,
        policy,
    ))
}

/// Signed addresses, read over HTTPS.
pub struct Web(pub Arc<Policy>);

impl Addresses for Web {
    fn read(&self, address: &str, into: &Path, most: u64) -> Result<()> {
        if !address.starts_with("https://") {
            bail!("a file's address is not over https");
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_connect(Some(weir_bounded::TRY_FOR))
            .timeout_global(Some(TRANSFER))
            .user_agent("sluice")
            .build()
            .into();
        let read = self.0.run(Kind::Read, |_| {
            // Its words can hold the address.
            let unknown =
                |_: ureq::Error| Failed::new(Judged::Unknown, anyhow!("S3 did not answer"));
            let mut answer = agent.get(address).call().map_err(unknown)?;
            match answer.status().as_u16() {
                200 => {}
                status => {
                    let judged = match status {
                        429 => Judged::Never,
                        500.. => Judged::Unknown,
                        _ => Judged::Answered,
                    };
                    return Err(Failed::new(judged, anyhow!("S3 answered {status}")));
                }
            }
            let mut file = Bounded::new(into, most).map_err(here)?;
            let mut from = answer.body_mut().as_reader();
            let mut part = vec![0; 64 * 1024];
            loop {
                let n = std::io::Read::read(&mut from, &mut part)
                    .map_err(|e| Failed::new(Judged::Unknown, anyhow!("S3's answer: {e}")))?;
                if n == 0 {
                    return Ok(());
                }
                file.take(&part[..n]).map_err(here)?;
            }
        });
        read.map_err(|stopped| stopped.into_error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aws_smithy_http_client::test_util::{ReplayEvent, StaticReplayClient};
    use aws_smithy_types::body::SdkBody;
    use serde_json::json;

    /// An answer of AWS's, to any request.
    fn answer(status: u16, body: &str) -> ReplayEvent {
        let asked = http::Request::builder().uri("https://aws.example/");
        let answer = http::Response::builder().status(status);
        ReplayEvent::new(
            asked.body(SdkBody::empty()).unwrap(),
            answer.body(SdkBody::from(body)).unwrap(),
        )
    }

    fn error(status: u16, code: &str) -> ReplayEvent {
        let body = json!({ "__type": code, "message": format!("{code} said") });
        answer(status, &body.to_string())
    }

    fn policy() -> Arc<Policy> {
        Arc::new(Policy::command().recording())
    }

    fn sdk(replay: &StaticReplayClient) -> Sdk {
        let keys = Credentials::new("AKIDEXAMPLE", "none", None, None, "test");
        let client = SharedHttpClient::new(replay.clone());
        Sdk::new("us-west-2", keys, client, policy())
    }

    fn over(answers: Vec<ReplayEvent>) -> (StaticReplayClient, Sdk) {
        let replay = StaticReplayClient::new(answers);
        let sdk = sdk(&replay);
        (replay, sdk)
    }

    const DOOR: &str = "arn:aws:states:us-west-2:111122223333:stateMachine:acme-pool-sign";
    const EXECUTION: &str = "arn:aws:states:us-west-2:111122223333:execution:acme-pool-sign:one";

    fn described(status: &str, more: serde_json::Value) -> ReplayEvent {
        let mut body = json!({
            "executionArn": EXECUTION,
            "stateMachineArn": DOOR,
            "status": status,
            "startDate": 1_798_000_000,
            "input": "{}",
        });
        let more = more.as_object().unwrap().clone();
        body.as_object_mut().unwrap().extend(more);
        answer(200, &body.to_string())
    }

    #[test]
    fn a_read_that_aws_did_not_judge_is_tried_again() {
        let (replay, sdk) = over(vec![
            error(400, "ThrottlingException"),
            error(500, "InternalFailure"),
            described(
                "SUCCEEDED",
                json!({ "output": "{\"Build\":{\"Arn\":\"arn:b\"}}" }),
            ),
        ]);
        let got = sdk.describe_execution(EXECUTION).unwrap().unwrap();
        assert_eq!((got.going, got.build.as_deref()), (false, Some("arn:b")));
        assert_eq!(replay.actual_requests().count(), 3);

        let (_, sdk) = over(vec![
            described("RUNNING", json!({})),
            described(
                "FAILED",
                json!({ "error": "CodeBuild.Limit", "cause": "too many" }),
            ),
            error(400, "ExecutionDoesNotExist"),
        ]);
        assert!(sdk.describe_execution(EXECUTION).unwrap().unwrap().going);
        let failed = sdk.describe_execution(EXECUTION).unwrap().unwrap();
        assert_eq!(failed.why.as_deref(), Some("CodeBuild.Limit: too many"));
        assert_eq!(sdk.describe_execution(EXECUTION).unwrap(), None);
    }

    #[test]
    fn a_refusal_comes_back_in_awss_words() {
        let (replay, sdk) = over(vec![error(400, "AccessDeniedException")]);
        let said = format!("{:#}", sdk.secret("the-app").unwrap_err());
        assert!(
            said.contains("GetSecretValue the-app")
                && said.contains("AccessDeniedException: AccessDeniedException said"),
            "{said}"
        );
        assert_eq!(replay.actual_requests().count(), 1);
    }

    #[test]
    fn a_keys_public_half_and_its_state_are_read() {
        let (_, sdk) = over(vec![
            answer(
                200,
                &json!({ "KeyMetadata": { "KeyId": "k", "KeyState": "Disabled" } }).to_string(),
            ),
            answer(
                200,
                &json!({ "KeyId": "k", "PublicKey": "AQID" }).to_string(),
            ),
            answer(200, "{}"),
        ]);
        assert_eq!(sdk.key_state("k").unwrap(), "Disabled");
        assert_eq!(sdk.public_half("k").unwrap(), [1, 2, 3]);
        assert!(sdk.public_half("k").is_err());
    }

    #[test]
    fn what_is_there_already_reads_as_such() {
        let there = answer(
            412,
            "<Error><Code>PreconditionFailed</Code><Message>held</Message></Error>",
        );
        let none = answer(404, "<Error><Code>NoSuchKey</Code></Error>");
        let (replay, sdk) = over(vec![
            error(400, "ExecutionAlreadyExists"),
            there,
            answer(200, ""),
            none,
        ]);
        assert_eq!(sdk.start_execution(DOOR, "one", "{}").unwrap(), Made::There);
        let put = || sdk.put_new("b", "k", Content::Bytes(b"x"), &BTreeMap::new());
        assert_eq!(put().unwrap(), Made::There);
        assert_eq!(put().unwrap(), Made::New);
        let once = replay.actual_requests().nth(1).unwrap();
        assert_eq!(once.headers().get("if-none-match"), Some("*"));
        let dir = tempfile::tempdir().unwrap();
        let got = sdk.get_object("b", "k", &dir.path().join("f"), 9);
        assert_eq!(got.unwrap(), None);
    }

    /// A start is not sent again on its own where its answer never came, since
    /// its caller looks it up first; one that AWS did not judge is.
    #[test]
    fn a_start_whose_answer_never_came_is_unanswered() {
        let (replay, sdk) = over(vec![error(500, "InternalFailure")]);
        let e = sdk.start_execution(DOOR, "one", "{}").unwrap_err();
        assert!(sluice_seams::unanswered(&e), "{e:#}");
        assert_eq!(replay.actual_requests().count(), 1);

        let started = json!({ "executionArn": EXECUTION, "startDate": 1 }).to_string();
        let (replay, sdk) = over(vec![
            error(400, "ThrottlingException"),
            answer(200, &started),
        ]);
        assert_eq!(sdk.start_execution(DOOR, "one", "{}").unwrap(), Made::New);
        assert_eq!(replay.actual_requests().count(), 2);
    }

    /// A build and its project are read by one code, so a build that a start
    /// changed in nothing has each setting of its project.
    #[test]
    fn a_build_and_its_project_read_alike() {
        let environment = json!({
            "type": "LINUX_CONTAINER", "image": "example/image:1",
            "computeType": "BUILD_GENERAL1_SMALL", "privilegedMode": false,
            "environmentVariables": [{ "name": "POOL_NAME", "value": "acme-pool" }],
        });
        let source = json!({ "type": "NO_SOURCE", "buildspec": "version: 0.2" });
        let role = "arn:aws:iam::111122223333:role/run";
        let build = json!({ "builds": [{
            "arn": "arn:b", "projectName": "acme-pool-run-linux-x64",
            "buildStatus": "SUCCEEDED", "serviceRole": role,
            "environment": environment, "source": source,
            "cache": { "type": "NO_CACHE" },
            "logs": { "deepLink": "https://log" },
            "phases": [{ "phaseType": "QUEUED", "endTime": 1_798_000_000 }],
        }]});
        let project = json!({ "projects": [{
            "name": "acme-pool-run-linux-x64", "arn": "arn:p", "serviceRole": role,
            "environment": environment, "source": source,
        }]});
        let (_, sdk) = over(vec![
            answer(200, &build.to_string()),
            answer(200, &project.to_string()),
        ]);
        let build = sdk.batch_get_builds(&["arn:b".into()]).unwrap().remove(0);
        let project = sdk.batch_get_projects(&["p".into()]).unwrap().remove(0);
        assert_eq!(build.settings, project.settings);
        assert_eq!(build.settings.each["commands"], "version: 0.2");
        assert_eq!(build.log.as_deref(), Some("https://log"));
        assert!(build.left_queue.is_some() && !build.session);
    }

    /// The session is of the profile that the settings name, and takes the one
    /// role that it is given; no variable of the process is read. A profile
    /// that gives nothing is named, with AWS's words.
    #[test]
    fn a_host_reaches_aws_as_its_settings_say() {
        let taken = answer(
            200,
            "<AssumeRoleResponse><AssumeRoleResult><Credentials>\
             <AccessKeyId>ASIAEXAMPLE</AccessKeyId><SecretAccessKey>s</SecretAccessKey>\
             <SessionToken>t</SessionToken><Expiration>2026-12-29T13:00:00Z</Expiration>\
             </Credentials></AssumeRoleResult></AssumeRoleResponse>",
        );
        let refused = answer(
            403,
            "<ErrorResponse><Error><Code>ExpiredToken</Code>\
             <Message>the sign-in ended</Message></Error></ErrorResponse>",
        );
        let replay = StaticReplayClient::new(vec![taken, refused]);
        let files = EnvConfigFiles::builder()
            .with_contents(EnvConfigFileKind::Config, "[profile acme-builds]\n")
            .with_contents(
                EnvConfigFileKind::Credentials,
                "[acme-builds]\naws_access_key_id = AKIDEXAMPLE\naws_secret_access_key = none\n",
            )
            .build();
        let host = |profile: &str| Host {
            profile: Some(profile.into()),
            files: files.clone(),
            client: SharedHttpClient::new(replay.clone()),
            policy: policy(),
        };
        let role = "arn:aws:iam::111122223333:role/acme-pool-starter";
        let session = host("acme-builds").session("us-west-2", role).unwrap();
        assert_eq!(session.until.to_rfc3339(), "2026-12-29T13:00:00+00:00");
        let asked = replay.actual_requests().next().unwrap();
        let body = String::from_utf8_lossy(asked.body().bytes().unwrap()).into_owned();
        assert!(body.contains("role%2Facme-pool-starter"), "{body}");
        let by = asked.headers().get("authorization").unwrap();
        assert!(by.contains("AKIDEXAMPLE"), "{by}");

        let said = |profile: &str| {
            let refused = host(profile).session("us-west-2", role);
            format!("{:#}", refused.err().expect("no session"))
        };
        let ended = said("acme-builds");
        assert!(
            ended.contains("AWS refused the profile acme-builds")
                && ended.contains("the sign-in ended"),
            "{ended}"
        );
        let none = said("another");
        assert!(none.contains("AWS refused the profile another"), "{none}");
        assert_eq!(replay.actual_requests().count(), 2);
    }
}
