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
use aws_sdk_codebuild::types::{EnvironmentVariable, LogsConfigStatusType, ProjectSource};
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
    let arn = b.arn().unwrap_or_default();
    let mut settings = b.environment().map(machine).unwrap_or_default();
    sources(&mut settings, b.source(), b.secondary_sources());
    let retries = b.auto_retry_config().and_then(|r| r.auto_retry_limit());
    Shared {
        role: b.service_role(),
        version: b.source_version(),
        versions: b.secondary_source_versions(),
        cache: b.cache(),
        limit: b.timeout_in_minutes(),
        queue_limit: b.queued_timeout_in_minutes(),
        retries,
        key: b.encryption_key(),
        network: b.vpc_config(),
        files: b.file_system_locations(),
    }
    .into_settings(&mut settings);
    let artifacts = b.artifacts().and_then(|a| a.location());
    let more = b.secondary_artifacts().iter().map(|a| {
        let name = a.artifact_identifier().unwrap_or_default();
        format!("{name} at {}", a.location().unwrap_or_default())
    });
    settings.each.extend([
        ("artifacts".into(), artifacts.unwrap_or_default().into()),
        ("other artifacts".into(), joined(more)),
    ]);
    let id = arn.rsplit(':').next().unwrap_or_default();
    logs_of_a_build(&mut settings, b.logs(), id);
    Build {
        arn: arn.into(),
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
    let name = p.name().unwrap_or_default();
    let mut settings = p.environment().map(machine).unwrap_or_default();
    sources(&mut settings, p.source(), p.secondary_sources());
    Shared {
        role: p.service_role(),
        version: p.source_version(),
        versions: p.secondary_source_versions(),
        cache: p.cache(),
        limit: p.timeout_in_minutes(),
        queue_limit: p.queued_timeout_in_minutes(),
        retries: p.auto_retry_limit(),
        key: p.encryption_key(),
        network: p.vpc_config(),
        files: p.file_system_locations(),
    }
    .into_settings(&mut settings);
    let artifacts = p.artifacts().map(artifacts_of_a_project);
    let more = p.secondary_artifacts().iter().map(artifacts_of_a_project);
    settings.each.extend([
        ("artifacts".into(), artifacts.unwrap_or_default()),
        ("other artifacts".into(), joined(more)),
    ]);
    logs_of_a_project(&mut settings, p.logs_config(), name);
    Project {
        name: name.into(),
        arn: p.arn().unwrap_or_default().into(),
        settings,
    }
}

/// The artifacts of a project, as text; none for one that has none. A build
/// answers where its artifacts went and not how they were asked for, so this
/// text is never that of a build with artifacts: whether they are its
/// project's cannot be told, and the two then differ.
fn artifacts_of_a_project(a: &codebuild::types::ProjectArtifacts) -> String {
    if *a.r#type() == codebuild::types::ArtifactsType::NoArtifacts {
        return String::new();
    }
    let texts = [a.artifact_identifier(), a.location(), a.path(), a.name()];
    let texts = texts.into_iter().flatten();
    joined(
        std::iter::once(a.r#type().as_str())
            .chain(texts)
            .map(String::from),
    )
}

/// Where the log of the build `id` went. CodeBuild ends the name of the log's
/// stream with the build's id, after the prefix that was asked for.
fn logs_of_a_build(
    settings: &mut Settings,
    logs: Option<&codebuild::types::LogsLocation>,
    id: &str,
) {
    let group = logs.and_then(|l| l.group_name()).unwrap_or_default();
    let stream = logs.and_then(|l| l.stream_name()).unwrap_or_default();
    let prefix = stream.strip_suffix(id).unwrap_or(stream);
    let watch = logs.and_then(|l| l.cloud_watch_logs());
    let bucket = logs.and_then(|l| l.s3_logs());
    let at = logs.and_then(|l| l.s3_logs_arn()).unwrap_or_default();
    let status = watch.map(|w| w.status());
    settings.each.extend([
        ("log's stream".into(), stream_text(status, group, prefix)),
        ("log's file".into(), log_file(bucket, at)),
    ]);
}

/// Where the logs of the project `name` go: to CloudWatch Logs, in a group
/// that has its name, where it does not say.
fn logs_of_a_project(
    settings: &mut Settings,
    logs: Option<&codebuild::types::LogsConfig>,
    name: &str,
) {
    let watch = logs.and_then(|l| l.cloud_watch_logs());
    let own = format!("/aws/codebuild/{name}");
    let group = watch.and_then(|w| w.group_name());
    let group = group.filter(|g| !g.is_empty()).unwrap_or(&own);
    let prefix = watch.and_then(|w| w.stream_name()).unwrap_or_default();
    let status = watch.map(|w| w.status());
    let bucket = logs.and_then(|l| l.s3_logs());
    settings.each.extend([
        ("log's stream".into(), stream_text(status, group, prefix)),
        ("log's file".into(), log_file(bucket, "")),
    ]);
}

fn stream_text(status: Option<&LogsConfigStatusType>, group: &str, prefix: &str) -> String {
    if status == Some(&LogsConfigStatusType::Disabled) {
        return "none".into();
    }
    format!("{group} {}", prefix.trim_end_matches('/'))
        .trim()
        .into()
}

/// The place in S3 that a log goes to, by its bucket or its ARN alike. Where
/// AWS says none for a log that is on, it is `at`, where the log is.
fn log_file(of: Option<&codebuild::types::S3LogsConfig>, at: &str) -> String {
    let Some(of) = of.filter(|l| *l.status() != LogsConfigStatusType::Disabled) else {
        return String::new();
    };
    let place = of.location().unwrap_or(at);
    let place = place.split_once(":::").map_or(place, |(_, place)| place);
    let open = flag("not encrypted", of.encryption_disabled());
    let owner = of.bucket_owner_access().map_or("NONE", |a| a.as_str());
    format!("{place} {owner} {open}").trim().into()
}

/// `name` where `on` is true. AWS answers a setting that is off as false or
/// not at all.
fn flag(name: &str, on: Option<bool>) -> String {
    on.filter(|on| *on).map_or("", |_| name).into()
}

/// `n`, and nothing for 0, which AWS answers for a number that is not set.
fn number(n: Option<i32>) -> String {
    n.filter(|n| *n != 0)
        .map(|n| n.to_string())
        .unwrap_or_default()
}

fn joined(texts: impl Iterator<Item = String>) -> String {
    texts.collect::<Vec<_>>().join(", ")
}

/// `texts` in the order of their letters, for a list whose order says nothing.
fn sorted(texts: impl Iterator<Item = String>) -> String {
    let mut texts: Vec<String> = texts.collect();
    texts.sort();
    joined(texts.into_iter())
}

/// What a start could change of the machine itself.
fn machine(e: &codebuild::types::ProjectEnvironment) -> Settings {
    let fleet = e.fleet().and_then(|f| f.fleet_arn());
    let pulls = e.image_pull_credentials_type().map(|t| t.as_str());
    let registry = e.registry_credential().map(|r| r.credential());
    let kernel = e.host_kernel().map(|k| k.as_str());
    let docker = e.docker_server().map(|d| {
        let groups = sorted(d.security_group_ids().iter().cloned());
        format!("{} {groups}", d.compute_type().as_str())
    });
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
        ("docker server", docker.unwrap_or_default()),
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
    for (name, value) in source(one) {
        settings.each.insert(name.into(), value);
    }
    let more = more.iter().map(|s| {
        let parts = source(Some(s)).map(|(_, value)| value);
        let parts = parts.into_iter().filter(|value| !value.is_empty());
        let name = s.source_identifier().unwrap_or_default().to_string();
        std::iter::once(name)
            .chain(parts)
            .collect::<Vec<_>>()
            .join(" ")
    });
    settings.each.insert("other sources".into(), sorted(more));
}

/// Each setting of one source.
fn source(s: Option<&ProjectSource>) -> [(&'static str, String); 8] {
    let at = s.map(|s| {
        let at = s.location().unwrap_or_default();
        format!("{} {at}", s.r#type().as_str()).trim().to_string()
    });
    let commands = s.and_then(|s| s.buildspec()).unwrap_or_default();
    let credential = s.and_then(|s| s.auth()).map(|a| {
        let of = a.resource().unwrap_or_default();
        format!("{} {of}", a.r#type().as_str()).trim().to_string()
    });
    let modules = s.and_then(|s| s.git_submodules_config());
    let report = s.and_then(|s| s.build_status_config()).map(|r| {
        let texts = [r.context(), r.target_url()];
        joined(texts.into_iter().flatten().map(String::from))
    });
    let insecure = s.and_then(|s| s.insecure_ssl());
    [
        ("source", at.unwrap_or_default()),
        ("commands", commands.into()),
        ("source's TLS", flag("not checked", insecure)),
        (
            "source's depth",
            number(s.and_then(|s| s.git_clone_depth())),
        ),
        ("source's credential", credential.unwrap_or_default()),
        (
            "source's submodules",
            flag("fetched", modules.map(|m| m.fetch_submodules())),
        ),
        (
            "report to the source",
            flag("sent", s.and_then(|s| s.report_build_status())),
        ),
        ("words of the report", report.unwrap_or_default()),
    ]
}

/// The settings that a build and a project answer in one form.
struct Shared<'a> {
    role: Option<&'a str>,
    version: Option<&'a str>,
    versions: &'a [codebuild::types::ProjectSourceVersion],
    cache: Option<&'a codebuild::types::ProjectCache>,
    limit: Option<i32>,
    queue_limit: Option<i32>,
    retries: Option<i32>,
    key: Option<&'a str>,
    network: Option<&'a codebuild::types::VpcConfig>,
    files: &'a [codebuild::types::ProjectFileSystemLocation],
}

impl Shared<'_> {
    fn into_settings(self, settings: &mut Settings) {
        let cache = self.cache.map(|c| {
            let modes: Vec<&str> = c.modes().iter().map(|m| m.as_str()).collect();
            let at = c.location().unwrap_or_default();
            let space = c.cache_namespace().unwrap_or_default();
            let text = format!("{} {at} {} {space}", c.r#type().as_str(), modes.join(" "));
            text.trim().to_string()
        });
        // A project with no cache and one of the type NO_CACHE are one.
        let cache = cache.filter(|c| c != "NO_CACHE").unwrap_or_default();
        let versions = self
            .versions
            .iter()
            .map(|v| format!("{} at {}", v.source_identifier(), v.source_version()));
        let network = self.network.map(|n| {
            let subnets = sorted(n.subnets().iter().cloned());
            let groups = sorted(n.security_group_ids().iter().cloned());
            let text = format!("{} {subnets} {groups}", n.vpc_id().unwrap_or_default());
            text.trim().to_string()
        });
        let files = self.files.iter().map(|f| {
            let texts = [
                f.r#type().map(|t| t.as_str()),
                f.identifier(),
                f.location(),
                f.mount_point(),
                f.mount_options(),
            ];
            let texts: Vec<&str> = texts.into_iter().flatten().collect();
            texts.join(" ")
        });
        let each = [
            ("role", self.role.unwrap_or_default().into()),
            (
                "version of the source",
                self.version.unwrap_or_default().into(),
            ),
            ("versions of the other sources", sorted(versions)),
            ("cache", cache),
            ("time limit", number(self.limit)),
            ("time limit in the queue", number(self.queue_limit)),
            ("limit of retries", number(self.retries)),
            ("encryption key", self.key.unwrap_or_default().into()),
            ("network", network.unwrap_or_default()),
            ("file systems", sorted(files)),
        ];
        let each = each.map(|(name, value): (&str, String)| (name.to_string(), value));
        settings.each.extend(each);
    }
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
            "cache": { "type": "NO_CACHE" }, "artifacts": { "location": "" },
            "secondarySources": [], "secondarySourceVersions": [],
            "logs": {
                "deepLink": "https://log",
                "groupName": "/aws/codebuild/acme-pool-run-linux-x64", "streamName": "b",
                "cloudWatchLogs": { "status": "ENABLED" }, "s3Logs": { "status": "DISABLED" },
            },
            "phases": [{ "phaseType": "QUEUED", "endTime": 1_798_000_000 }],
        }]});
        let project = json!({ "projects": [{
            "name": "acme-pool-run-linux-x64", "arn": "arn:p", "serviceRole": role,
            "environment": environment, "source": source,
            "artifacts": { "type": "NO_ARTIFACTS" },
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

    /// The sign build refuses a run build that ran with another of any setting
    /// that AWS answers, by the setting's name: each is changed alone in the
    /// build's recorded answer, and none that is read is left out.
    #[test]
    fn a_build_with_another_setting_than_its_projects_is_refused() {
        use super::super::proof::{judged, Of};
        use super::super::start::{CLAIM, RUN_SHA256};

        let name = "acme-pool-run-linux-x64";
        let builds = "arn:aws:codebuild:us-west-2:111122223333:build/";
        let id = "7d1f4b52-0c8e-4a3b-9f6d-2e5a8c1b3d70";
        // What both answer alike.
        let shared = json!({
            "serviceRole": "arn:aws:iam::111122223333:role/run",
            "environment": {
                "type": "LINUX_CONTAINER", "image": "example/image:1",
                "computeType": "BUILD_GENERAL1_SMALL", "privilegedMode": false,
                "certificate": "certificates/one.pem",
                "imagePullCredentialsType": "SERVICE_ROLE",
                "registryCredential": {
                    "credential": "registry", "credentialProvider": "SECRETS_MANAGER",
                },
                "hostKernel": "one", "fleet": { "fleetArn": "arn:fleet" },
                "dockerServer": {
                    "computeType": "BUILD_GENERAL1_SMALL", "securityGroupIds": ["sg-1"],
                },
                "environmentVariables": [],
            },
            "source": {
                "type": "GITHUB", "location": "https://github.com/acme/shop",
                "buildspec": "version: 0.2", "gitCloneDepth": 1, "insecureSsl": false,
                "auth": { "type": "SECRETS_MANAGER", "resource": "arn:one" },
                "gitSubmodulesConfig": { "fetchSubmodules": false },
                "reportBuildStatus": false,
                "buildStatusConfig": { "context": "one" },
            },
            "sourceVersion": "main",
            "secondarySources": [{
                "type": "GITHUB", "location": "https://github.com/acme/tools",
                "sourceIdentifier": "tools", "insecureSsl": false,
            }],
            "secondarySourceVersions": [{
                "sourceIdentifier": "tools", "sourceVersion": "main",
            }],
            "cache": { "type": "S3", "location": "acme-cache", "cacheNamespace": "one" },
            "timeoutInMinutes": 60, "queuedTimeoutInMinutes": 480,
            "encryptionKey": "arn:aws:kms:us-west-2:111122223333:alias/aws/s3",
            "vpcConfig": {
                "vpcId": "vpc-1", "subnets": ["subnet-1"], "securityGroupIds": ["sg-1"],
            },
            "fileSystemLocations": [{
                "type": "EFS", "location": "fs-1:/", "mountPoint": "/mnt", "identifier": "one",
            }],
        });
        let with = |more: serde_json::Value| {
            let mut all = shared.clone();
            let more = more.as_object().unwrap().clone();
            all.as_object_mut().unwrap().extend(more);
            all
        };
        let mut build = with(json!({
            "arn": format!("{builds}{name}:{id}"), "projectName": name,
            "buildStatus": "SUCCEEDED",
            "artifacts": { "location": "" }, "secondaryArtifacts": [],
            "autoRetryConfig": { "autoRetryLimit": 1, "autoRetryNumber": 0 },
            "logs": {
                "groupName": "acme-builds", "streamName": format!("run/{id}"),
                "cloudWatchLogs": { "status": "ENABLED" },
                "s3Logs": { "status": "ENABLED", "location": "acme-logs/run" },
            },
        }));
        build["environment"]["environmentVariables"] = json!([
            { "name": CLAIM, "value": "pool/aws/1-a" },
            { "name": RUN_SHA256, "value": "0" },
        ]);
        let project = with(json!({
            "name": name, "arn": "arn:p", "artifacts": { "type": "NO_ARTIFACTS" },
            "autoRetryLimit": 1,
            "logsConfig": {
                "cloudWatchLogs": {
                    "status": "ENABLED", "groupName": "acme-builds", "streamName": "run",
                },
                "s3Logs": { "status": "ENABLED", "location": "arn:aws:s3:::acme-logs/run" },
            },
        }));

        let read = |build: &serde_json::Value, project: &serde_json::Value| {
            let (_, sdk) = over(vec![
                answer(200, &json!({ "builds": [build] }).to_string()),
                answer(200, &json!({ "projects": [project] }).to_string()),
            ]);
            let build = sdk.batch_get_builds(&["b".into()]).unwrap().remove(0);
            (
                build,
                sdk.batch_get_projects(&["p".into()]).unwrap().remove(0),
            )
        };
        let of = Of {
            pool: "acme-pool",
            builds,
            claim: "pool/aws/1-a",
            sha256: "0",
        };
        let (same, own) = read(&build, &project);
        assert_eq!(judged(&same, &own, &of).unwrap(), "linux-x64");

        let mut left = own.settings.each.clone();
        for (setting, at, value) in [
            (
                "type of machine",
                "/environment/type",
                json!("ARM_CONTAINER"),
            ),
            (
                "size of machine",
                "/environment/computeType",
                json!("BUILD_GENERAL1_LARGE"),
            ),
            ("image", "/environment/image", json!("example/image:2")),
            (
                "role that pulls the image",
                "/environment/imagePullCredentialsType",
                json!("CODEBUILD"),
            ),
            (
                "registry's credential",
                "/environment/registryCredential/credential",
                json!("another"),
            ),
            ("certificate", "/environment/certificate", json!("another")),
            ("kernel", "/environment/hostKernel", json!("another")),
            ("fleet", "/environment/fleet/fleetArn", json!("another")),
            (
                "docker server",
                "/environment/dockerServer/securityGroupIds",
                json!(["sg-2"]),
            ),
            (
                "privileged mode",
                "/environment/privilegedMode",
                json!(true),
            ),
            ("role", "/serviceRole", json!("another")),
            ("source", "/source/location", json!("another")),
            ("commands", "/source/buildspec", json!("another")),
            ("source's TLS", "/source/insecureSsl", json!(true)),
            ("source's depth", "/source/gitCloneDepth", json!(0)),
            (
                "source's credential",
                "/source/auth/resource",
                json!("another"),
            ),
            (
                "source's submodules",
                "/source/gitSubmodulesConfig/fetchSubmodules",
                json!(true),
            ),
            (
                "report to the source",
                "/source/reportBuildStatus",
                json!(true),
            ),
            (
                "words of the report",
                "/source/buildStatusConfig/context",
                json!("another"),
            ),
            ("version of the source", "/sourceVersion", json!("another")),
            (
                "other sources",
                "/secondarySources/0/insecureSsl",
                json!(true),
            ),
            (
                "versions of the other sources",
                "/secondarySourceVersions/0/sourceVersion",
                json!("another"),
            ),
            ("cache", "/cache/cacheNamespace", json!("another")),
            ("time limit", "/timeoutInMinutes", json!(61)),
            (
                "time limit in the queue",
                "/queuedTimeoutInMinutes",
                json!(479),
            ),
            (
                "limit of retries",
                "/autoRetryConfig/autoRetryLimit",
                json!(2),
            ),
            ("encryption key", "/encryptionKey", json!("another")),
            (
                "artifacts",
                "/artifacts/location",
                json!("arn:aws:s3:::other/run"),
            ),
            (
                "other artifacts",
                "/secondaryArtifacts",
                json!([{ "artifactIdentifier": "more", "location": "arn:aws:s3:::other/more" }]),
            ),
            ("log's stream", "/logs/groupName", json!("another")),
            (
                "log's stream",
                "/logs/streamName",
                json!(format!("another/{id}")),
            ),
            (
                "log's stream",
                "/logs/cloudWatchLogs/status",
                json!("DISABLED"),
            ),
            ("log's file", "/logs/s3Logs/location", json!("another")),
            ("log's file", "/logs/s3Logs/status", json!("DISABLED")),
            ("network", "/vpcConfig/subnets", json!(["subnet-2"])),
            (
                "file systems",
                "/fileSystemLocations/0/location",
                json!("fs-2:/"),
            ),
        ] {
            let mut other = build.clone();
            *other.pointer_mut(at).expect(at) = value;
            let (other, own) = read(&other, &project);
            let said = judged(&other, &own, &of).expect_err(at).to_string();
            let says = format!("another {setting} than");
            assert!(said.contains(&says), "{at}: {said}");
            left.remove(setting);
        }
        assert!(left.is_empty(), "no change tried for {left:?}");

        // A project that names a group and no stream: AWS names the stream of
        // its build with the id alone.
        let (mut plain, mut named) = (build.clone(), project.clone());
        let stream =
            format!("arn:aws:logs:us-west-2:111122223333:log-group:acme-builds:log-stream:{id}");
        plain["logs"]["streamName"] = json!(id);
        plain["logs"]["cloudWatchLogsArn"] = json!(stream);
        let watch = named["logsConfig"]["cloudWatchLogs"].as_object_mut();
        watch.unwrap().remove("streamName").unwrap();
        let (same, own) = read(&plain, &named);
        assert_eq!(judged(&same, &own, &of).unwrap(), "linux-x64");
        plain["logs"]["groupName"] = json!("another");
        plain["logs"]["cloudWatchLogsArn"] = json!(stream.replace("acme-builds", "another"));
        let (other, own) = read(&plain, &named);
        let said = judged(&other, &own, &of).unwrap_err().to_string();
        assert!(said.contains("another log's stream than"), "{said}");

        // How a build's artifacts were asked for cannot be read from it, so a
        // project with artifacts is refused also where the build has them.
        let mut leaves = project.clone();
        leaves["artifacts"] = json!({ "type": "S3", "location": "other", "name": "run" });
        let mut left = build.clone();
        left["artifacts"]["location"] = json!("arn:aws:s3:::other/run");
        let (left, own) = read(&left, &leaves);
        let said = judged(&left, &own, &of).unwrap_err().to_string();
        assert!(said.contains("another artifacts than"), "{said}");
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
