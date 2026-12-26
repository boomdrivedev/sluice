//! The signed result of a pool's run in the drive's OCI registry, left there
//! by the sign job and pulled by the host that leads the branch
//! (`a-pools-run-hands-over-through-the-drives-registry@002bfd75f72e`).
//!
//! It is one OCI artifact, whose one layer is the bundle, in the repository
//! `<registry>/<owner>/<name>/runs`, under the tag
//! `<run id>-<attempt>-<system>`. A name is written once: a push reads what
//! the name holds before each try, so a try after one whose answer was lost
//! makes nothing twice, and no push replaces another's result.
//!
//! Every read has a bound, every byte pulled is held to its digest, each try
//! of a push or a pull ends within [`crate::retry::TRY_FOR`], and the tries
//! run under the one retry policy
//! (`every-call-to-a-remote-runs-under-one-retry-policy`). A credential goes
//! to the registry and to the token service that it names, over HTTPS alone,
//! and is in no word that this module says.

use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::retry::{Failed, Judged, Kind, Policy};
use crate::signing::sha256_hex;

/// What a signed result's manifest says it is.
pub const ARTIFACT_TYPE: &str = "application/vnd.sluice.run.v1";

/// The media type of its one layer: the Sigstore bundle `actions/attest`
/// made.
pub const BUNDLE_TYPE: &str = "application/vnd.dev.sigstore.bundle.v0.3+json";

const MANIFEST_TYPE: &str = "application/vnd.oci.image.manifest.v1+json";
const EMPTY_TYPE: &str = "application/vnd.oci.empty.v1+json";

/// The config of an artifact that has none.
const EMPTY: &[u8] = b"{}";

/// The host of GitHub's own registry.
const GITHUB: &str = "ghcr.io";

/// The most bytes a bundle holds, a manifest, and any other answer.
const BUNDLE_MOST: usize = 1024 * 1024;
const MANIFEST_MOST: usize = 64 * 1024;
const ANSWER_MOST: usize = 64 * 1024;

/// The most characters a tag holds.
const TAG_MOST: usize = 128;

/// A repository's signed results in a registry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repository {
    /// The registry's host, with its port where it names one.
    host: String,
    /// `<owner>/<name>/runs`.
    path: String,
}

impl Repository {
    /// The signed results of the repository `owner/name` in `registry`, a
    /// host such as `ghcr.io`, as the pool's policy or the drive's account
    /// names it. A registry's names are in lower case.
    pub fn runs(registry: &str, owner: &str, name: &str) -> Result<Repository> {
        let (host, port) = match registry.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (registry, None),
        };
        let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-');
        let numbered =
            port.is_none_or(|p| p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u16>().is_ok());
        if host.is_empty() || !host.bytes().all(plain) || !numbered {
            bail!("{registry:?} is no registry: name its host alone, such as ghcr.io");
        }
        let part = |text: &str| -> Result<String> {
            let text = text.to_ascii_lowercase();
            let bytes = text.as_bytes();
            let ends = |b: Option<&u8>| b.is_some_and(u8::is_ascii_alphanumeric);
            let within = |b: &u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-');
            if !ends(bytes.first()) || !ends(bytes.last()) || !bytes.iter().all(within) {
                bail!("{text:?} is no name that a registry's repository can have");
            }
            Ok(text)
        };
        Ok(Repository {
            host: registry.to_ascii_lowercase(),
            path: format!("{}/{}/runs", part(owner)?, part(name)?),
        })
    }

    fn url(&self, rest: &str) -> String {
        format!("https://{}/v2/{}/{rest}", self.host, self.path)
    }

    /// Where the registry says that an upload goes on: an address of its
    /// own, whole or as a path.
    fn upload(&self, location: &str, digest: &str) -> Result<String> {
        let origin = format!("https://{}/", self.host);
        let whole = match location.strip_prefix('/') {
            Some(path) if !path.starts_with('/') => format!("{origin}{path}"),
            _ if location.starts_with(&origin) => location.to_string(),
            _ => bail!("{self} names another host for its upload"),
        };
        let and = if whole.contains('?') { '&' } else { '?' };
        Ok(format!("{whole}{and}digest={}", escaped(digest)))
    }
}

impl fmt::Display for Repository {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.host, self.path)
    }
}

/// The name of one run's signed result: the id of the workflow run, its
/// attempt and the run's system. A run started again leaves a result of its
/// own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultName(String);

impl ResultName {
    /// The name for `system`, `any` where the run has none.
    pub fn new(run: u64, attempt: u32, system: Option<&str>) -> Result<ResultName> {
        let system = system.unwrap_or("any");
        let tag = format!("{run}-{attempt}-{system}");
        let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-');
        if system.is_empty() || !system.bytes().all(plain) || tag.len() > TAG_MOST {
            bail!(
                "the system {system:?} cannot name a result in a registry: use letters, digits, \
                 \".\", \"_\" and \"-\", and a tag of {TAG_MOST} characters at most"
            );
        }
        Ok(ResultName(tag))
    }
}

impl fmt::Display for ResultName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A signed result's manifest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub schema_version: u32,
    pub media_type: String,
    pub artifact_type: String,
    pub config: Descriptor,
    pub layers: Vec<Descriptor>,
}

/// What a manifest says of a blob.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Descriptor {
    pub media_type: String,
    pub digest: String,
    pub size: u64,
}

impl Descriptor {
    fn of(media_type: &str, bytes: &[u8]) -> Descriptor {
        Descriptor {
            media_type: media_type.into(),
            digest: digest(bytes),
            size: bytes.len() as u64,
        }
    }
}

impl Manifest {
    fn of(bundle: &[u8]) -> Manifest {
        Manifest {
            schema_version: 2,
            media_type: MANIFEST_TYPE.into(),
            artifact_type: ARTIFACT_TYPE.into(),
            config: Descriptor::of(EMPTY_TYPE, EMPTY),
            layers: vec![Descriptor::of(BUNDLE_TYPE, bundle)],
        }
    }

    /// Its one layer, refused where it is no signed result's.
    pub fn layer(&self) -> Result<&Descriptor> {
        let [layer] = &self.layers[..] else {
            bail!("it holds {} layers, not one", self.layers.len());
        };
        if self.artifact_type != ARTIFACT_TYPE || layer.media_type != BUNDLE_TYPE {
            bail!("it is no signed result");
        }
        sha256_of(&layer.digest).context("its layer")?;
        if layer.size > BUNDLE_MOST as u64 {
            bail!("it is more than {BUNDLE_MOST} bytes");
        }
        Ok(layer)
    }
}

/// The SHA-256 that `digest` names, refused where it is in another form: a
/// digest goes into an address.
fn sha256_of(digest: &str) -> Result<&str> {
    let hex = digest.strip_prefix("sha256:").unwrap_or_default();
    if hex.len() != 64 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        bail!("it is no SHA-256");
    }
    Ok(hex)
}

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{}", sha256_hex(bytes))
}

/// `text` as one value of a URL's query.
fn escaped(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// What the registry's token service takes: a job's own token with its
/// user, or the leading host's. It has no `Debug`, so no word holds it.
#[derive(Clone)]
pub struct Login {
    pub username: String,
    pub password: String,
}

impl Login {
    /// GitHub's own login, `token` with its `username`, for the registry
    /// `host`: a job's token, or the installation's of the leading host. It
    /// goes to GitHub's registry alone. Another host that a policy names
    /// gets none, so no policy sends GitHub's token elsewhere.
    pub fn of_github(
        host: &str,
        username: &str,
        token: impl FnOnce() -> Result<String>,
    ) -> Result<Option<Login>> {
        if !host.eq_ignore_ascii_case(GITHUB) {
            return Ok(None);
        }
        Ok(Some(Login {
            username: username.into(),
            password: token()?,
        }))
    }
}

/// What one call asks. It has no `Debug`, since it holds a credential.
pub struct Ask<'a> {
    pub method: Method,
    pub url: String,
    pub accept: Option<&'static str>,
    pub content_type: Option<&'static str>,
    pub authorization: Option<String>,
    pub body: &'a [u8],
    /// The most bytes its answer may hold.
    pub most: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Head,
    Post,
    Put,
}

/// What a call was answered.
#[derive(Clone, Debug, Default)]
pub struct Answer {
    pub status: u16,
    pub location: Option<String>,
    pub authenticate: Option<String>,
    pub body: Vec<u8>,
}

/// One HTTP call, which the tests answer in their own process.
pub trait Wire: Send + Sync {
    /// Make it, and wait no longer than `limit` for its whole answer. Any
    /// status is an answer.
    fn call(&self, ask: &Ask<'_>, limit: Duration) -> Result<Answer, Failed<anyhow::Error>>;
}

impl<W: Wire + ?Sized> Wire for Arc<W> {
    fn call(&self, ask: &Ask<'_>, limit: Duration) -> Result<Answer, Failed<anyhow::Error>> {
        (**self).call(ask, limit)
    }
}

/// The calls over HTTPS. A redirect is followed over HTTPS alone, without
/// the credential, as a registry sends a blob's reader to its storage.
#[derive(Debug, Default)]
pub struct Https;

impl Wire for Https {
    fn call(&self, ask: &Ask<'_>, limit: Duration) -> Result<Answer, Failed<anyhow::Error>> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .https_only(true)
            .max_redirects(3)
            .redirect_auth_headers(ureq::config::RedirectAuthHeaders::Never)
            .timeout_global(Some(limit))
            .user_agent("sluice")
            .build()
            .into();
        let mut request = ureq::http::Request::builder()
            .method(match ask.method {
                Method::Get => "GET",
                Method::Head => "HEAD",
                Method::Post => "POST",
                Method::Put => "PUT",
            })
            .uri(&ask.url);
        for (name, value) in [
            ("accept", ask.accept),
            ("content-type", ask.content_type),
            ("authorization", ask.authorization.as_deref()),
        ] {
            if let Some(value) = value {
                request = request.header(name, value);
            }
        }
        let unmade = |_| Failed::new(Judged::Answered, anyhow!("the call could not be made"));
        let answered = match ask.method {
            Method::Get | Method::Head => agent.run(request.body(()).map_err(unmade)?),
            Method::Post | Method::Put => agent.run(request.body(ask.body).map_err(unmade)?),
        };
        let mut response = answered.map_err(|e| failed(&e))?;
        let header = |name: &str| {
            let value = response.headers().get(name)?;
            value.to_str().ok().map(String::from)
        };
        let (location, authenticate) = (header("location"), header("www-authenticate"));
        let body = response
            .body_mut()
            .with_config()
            .limit(ask.most as u64 + 1)
            .read_to_vec()
            .map_err(|e| failed(&e))?;
        Ok(Answer {
            status: response.status().as_u16(),
            location,
            authenticate,
            body,
        })
    }
}

/// How a call that got no whole answer stands, in words of sluice's own: an
/// error of the client's may name an address that carries a signature.
fn failed(e: &ureq::Error) -> Failed<anyhow::Error> {
    use ureq::{Error, Timeout};
    let (judged, words) = match e {
        Error::HostNotFound => (Judged::Never, "its host was not found"),
        Error::ConnectionFailed | Error::Timeout(Timeout::Resolve | Timeout::Connect) => {
            (Judged::Never, "no connection was made")
        }
        Error::Io(io) if io.kind() == std::io::ErrorKind::ConnectionRefused => {
            (Judged::Never, "it refused the connection")
        }
        Error::Timeout(_) => (Judged::Unknown, "it gave no answer in time"),
        Error::Io(_) => (Judged::Unknown, "the connection was cut"),
        Error::BodyExceedsLimit(_) => (Judged::Answered, "its answer was over its bound"),
        Error::RequireHttpsOnly(_) => (Judged::Answered, "it led to an address without HTTPS"),
        _ => (Judged::Answered, "the call failed"),
    };
    Failed::new(judged, anyhow!(words))
}

/// A signed result as the registry held it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pulled {
    /// The bundle, whose signature nobody has checked yet.
    pub bundle: Vec<u8>,
    /// The digest of the bundle, by which the record of the result names it
    /// and [`Registry::bundle`] gives it again.
    pub digest: String,
}

/// A repository's signed results, reached as one login.
pub struct Registry {
    repository: Repository,
    login: Option<Login>,
    wire: Box<dyn Wire>,
    policy: Arc<Policy>,
}

impl Registry {
    /// `repository`, reached over `wire` as `login`, or as nobody where the
    /// registry asks none, each call under `policy`.
    pub fn new(
        repository: Repository,
        login: Option<Login>,
        wire: Box<dyn Wire>,
        policy: Arc<Policy>,
    ) -> Registry {
        Registry {
            repository,
            login,
            wire,
            policy,
        }
    }

    /// Leave `bundle` under `name`, and answer the bundle's digest. Where
    /// the name holds this bundle already, that is all there is to do; where
    /// it holds another, the push is refused.
    pub fn push(&self, name: &ResultName, bundle: &[u8]) -> Result<String> {
        if bundle.is_empty() || bundle.len() > BUNDLE_MOST {
            bail!(
                "the signed result is {} bytes, not 1 to {BUNDLE_MOST}",
                bundle.len()
            );
        }
        let manifest = serde_json::to_vec(&Manifest::of(bundle))?;
        // Tried again as a read is, since each try reads first what the last
        // one left
        // (`a-forge-write-that-makes-something-is-read-back-before-it-is-made-again`).
        self.policy
            .run(Kind::Read, |_| {
                self.session("pull,push").push(name, bundle, &manifest)
            })
            .map_err(|s| s.into_error())
            .with_context(|| format!("leaving {}:{name}", self.repository))
    }

    /// The signed result under `name`, or `None` where the registry holds
    /// none: its sign job signed nothing, or did not end with success.
    pub fn pull(&self, name: &ResultName) -> Result<Option<Pulled>> {
        self.policy
            .run(Kind::Read, |_| self.session("pull").pull(name))
            .map_err(|s| s.into_error())
            .with_context(|| format!("reading {}:{name}", self.repository))
    }

    /// The bundle whose digest is `digest`, as a landing reads the bundle of
    /// a result again by what its record names; `None` where the registry
    /// holds it no more.
    pub fn bundle(&self, digest: &str) -> Result<Option<Vec<u8>>> {
        sha256_of(digest).with_context(|| format!("{digest:?}"))?;
        self.policy
            .run(Kind::Read, |_| self.session("pull").bundle(digest))
            .map_err(|s| s.into_error())
            .with_context(|| format!("reading {digest} of {}", self.repository))
    }

    /// One try, for `actions` on the repository.
    fn session(&self, actions: &'static str) -> Session<'_> {
        Session {
            registry: self,
            actions,
            authorization: None,
            began: Instant::now(),
        }
    }
}

type Tried<T> = Result<T, Failed<anyhow::Error>>;

/// A failure that another try would meet again.
fn stands(error: anyhow::Error) -> Failed<anyhow::Error> {
    Failed::new(Judged::Answered, error)
}

/// One try of a push or a pull: its calls share one limit and one token.
struct Session<'r> {
    registry: &'r Registry,
    actions: &'static str,
    authorization: Option<String>,
    began: Instant,
}

impl Session<'_> {
    fn repository(&self) -> &Repository {
        &self.registry.repository
    }

    fn pull(mut self, name: &ResultName) -> Tried<Option<Pulled>> {
        let Some(bytes) = self.manifest(name)? else {
            return Ok(None);
        };
        let manifest: Manifest = serde_json::from_slice(&bytes)
            .context("its manifest is no signed result's")
            .map_err(stands)?;
        let layer = manifest.layer().map_err(stands)?;
        let Some(bundle) = self.bundle(&layer.digest)? else {
            return Err(stands(anyhow!(
                "it lacks the bundle that its manifest names"
            )));
        };
        if bundle.len() as u64 != layer.size {
            return Err(stands(anyhow!(
                "its size is not the one its manifest names"
            )));
        }
        Ok(Some(Pulled {
            bundle,
            digest: layer.digest.clone(),
        }))
    }

    /// The bundle of `named`, a digest in its form, held to it.
    fn bundle(&mut self, named: &str) -> Tried<Option<Vec<u8>>> {
        let answer = self.call(Ask {
            most: BUNDLE_MOST,
            ..get(self.repository().url(&format!("blobs/{named}")))
        })?;
        match answer.status {
            200 if digest(&answer.body) == named => Ok(Some(answer.body)),
            200 => Err(stands(anyhow!("its bytes are not those of {named}"))),
            404 => Ok(None),
            _ => Err(refused("give the bundle", &answer)),
        }
    }

    fn push(mut self, name: &ResultName, bundle: &[u8], manifest: &[u8]) -> Tried<String> {
        let made = digest(bundle);
        if let Some(held) = self.manifest(name)? {
            return match held == manifest {
                true => Ok(made),
                false => Err(stands(anyhow!(
                    "the name holds another result, and none is replaced"
                ))),
            };
        }
        for blob in [EMPTY, bundle] {
            self.blob(blob)?;
        }
        let url = self.repository().url(&format!("manifests/{name}"));
        let answer = self.call(Ask {
            method: Method::Put,
            content_type: Some(MANIFEST_TYPE),
            body: manifest,
            ..get(url)
        })?;
        match answer.status {
            201 => Ok(made),
            _ => Err(refused("take the manifest", &answer)),
        }
    }

    /// The manifest `name` holds, or `None` where it holds none.
    fn manifest(&mut self, name: &ResultName) -> Tried<Option<Vec<u8>>> {
        let url = self.repository().url(&format!("manifests/{name}"));
        let answer = self.call(Ask {
            accept: Some(MANIFEST_TYPE),
            most: MANIFEST_MOST,
            ..get(url)
        })?;
        match answer.status {
            200 => Ok(Some(answer.body)),
            404 => Ok(None),
            _ => Err(refused("give the manifest", &answer)),
        }
    }

    /// Leave `bytes` as a blob, where the repository lacks it.
    fn blob(&mut self, bytes: &[u8]) -> Tried<()> {
        let digest = digest(bytes);
        let url = self.repository().url(&format!("blobs/{digest}"));
        let held = self.call(Ask {
            method: Method::Head,
            ..get(url)
        })?;
        match held.status {
            200 => return Ok(()),
            404 => {}
            _ => return Err(refused("say whether it holds a blob", &held)),
        }
        let begun = self.call(Ask {
            method: Method::Post,
            ..get(self.repository().url("blobs/uploads/"))
        })?;
        let Some(location) = begun.location.as_deref().filter(|_| begun.status == 202) else {
            return Err(refused("begin an upload", &begun));
        };
        let url = self
            .repository()
            .upload(location, &digest)
            .map_err(stands)?;
        let answer = self.call(Ask {
            method: Method::Put,
            content_type: Some("application/octet-stream"),
            body: bytes,
            ..get(url)
        })?;
        match answer.status {
            201 => Ok(()),
            _ => Err(refused("take a blob", &answer)),
        }
    }

    /// `ask` answered, signed in first where the registry asks for it.
    fn call(&mut self, mut ask: Ask<'_>) -> Tried<Answer> {
        ask.authorization = self.authorization.clone();
        let answer = self.wire(&ask)?;
        if answer.status != 401 || self.authorization.is_some() {
            return Ok(answer);
        }
        let asked = answer.authenticate.as_deref().unwrap_or_default();
        self.authorization = Some(self.sign_in(asked)?);
        ask.authorization = self.authorization.clone();
        self.wire(&ask)
    }

    fn wire(&self, ask: &Ask<'_>) -> Tried<Answer> {
        let left = self
            .registry
            .policy
            .try_for()
            .saturating_sub(self.began.elapsed());
        if left.is_zero() {
            return Err(Failed::new(
                Judged::Unknown,
                anyhow!("it gave no answer in time"),
            ));
        }
        self.registry.wire.call(ask, left)
    }

    /// The `Authorization` that the registry's challenge asks for: a token
    /// of the service it names, for this repository and these actions
    /// alone, whatever scope the challenge names; or the login itself where
    /// it asks for that.
    fn sign_in(&self, challenge: &str) -> Tried<String> {
        let login = self.registry.login.as_ref();
        let basic = login.map(|l| {
            let pair = format!("{}:{}", l.username, l.password);
            format!("Basic {}", STANDARD.encode(pair))
        });
        let (scheme, rest) = challenge.split_once(' ').unwrap_or((challenge, ""));
        if scheme.eq_ignore_ascii_case("basic") {
            return basic.ok_or_else(|| {
                stands(anyhow!("it asks for a sign-in, and sluice has none for it"))
            });
        }
        let realm = parameter(rest, "realm").filter(|_| scheme.eq_ignore_ascii_case("bearer"));
        let Some(realm) = realm.filter(|r| r.starts_with("https://")) else {
            return Err(stands(anyhow!("it names no way to sign in over HTTPS")));
        };
        let scope = format!("repository:{}:{}", self.repository().path, self.actions);
        let and = if realm.contains('?') { '&' } else { '?' };
        let mut url = format!("{realm}{and}scope={}", escaped(&scope));
        if let Some(service) = parameter(rest, "service") {
            url.push_str(&format!("&service={}", escaped(&service)));
        }
        let answer = self.wire(&Ask {
            authorization: basic,
            ..get(url)
        })?;
        if answer.status != 200 {
            return Err(refused("sign sluice in", &answer));
        }
        let given: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
        given["token"]
            .as_str()
            .or_else(|| given["access_token"].as_str())
            .filter(|t| !t.is_empty())
            .map(|t| format!("Bearer {t}"))
            .ok_or_else(|| stands(anyhow!("its token service gave no token")))
    }
}

/// A plain `GET` of `url`.
fn get(url: String) -> Ask<'static> {
    Ask {
        method: Method::Get,
        url,
        accept: None,
        content_type: None,
        authorization: None,
        body: &[],
        most: ANSWER_MOST,
    }
}

/// The parameter `name` of a challenge's `parameters`, `a="b",c="d,e"`.
fn parameter(parameters: &str, name: &str) -> Option<String> {
    let mut rest = parameters.trim_start();
    while let Some((key, after)) = rest.split_once('=') {
        let (value, next) = match after.strip_prefix('"') {
            Some(quoted) => quoted.split_once('"')?,
            None => after.split_at(after.find(',').unwrap_or(after.len())),
        };
        if key.trim().eq_ignore_ascii_case(name) {
            return Some(value.to_string());
        }
        rest = next.trim_start().trim_start_matches(',').trim_start();
    }
    None
}

/// The registry's refusal to do `what`, by its status and the codes of its
/// errors: a word of its own could repeat what it was sent. A registry that
/// was too busy, or failed, is asked again.
fn refused(what: &str, answer: &Answer) -> Failed<anyhow::Error> {
    let body: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
    let coded = |c: &&str| c.len() <= 64 && c.bytes().all(|b| b.is_ascii_uppercase() || b == b'_');
    let codes: Vec<&str> = body["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .take(5)
        .filter_map(|e| e["code"].as_str().filter(coded))
        .collect();
    let said = match codes.is_empty() {
        true => String::new(),
        false => format!(" ({})", codes.join(", ")),
    };
    let judged = match answer.status {
        429 | 503 => Judged::Never,
        500..=599 => Judged::Unknown,
        _ => Judged::Answered,
    };
    Failed::new(
        judged,
        anyhow!("it did not {what}: {}{said}", answer.status),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use crate::Locked as _;

    const PASSWORD: &str = "job-secret";
    const TOKEN: &str = "registry-token";

    /// A registry in the test's own process.
    #[derive(Default)]
    struct Held {
        blobs: BTreeMap<String, Vec<u8>>,
        manifests: BTreeMap<String, Vec<u8>>,
        /// Each call it got, as `<method> <url>`.
        calls: Vec<String>,
        /// The scopes its token service was asked for.
        scopes: Vec<String>,
        /// Whether it asks for a sign-in.
        open: bool,
        /// Statuses it answers next, in place of its own.
        next: Vec<u16>,
        /// The answer to the next manifest it takes is lost.
        loses: bool,
        /// Where it sends an upload, in place of its own path.
        uploads: Option<String>,
        /// The limit each call was given.
        limits: Vec<Duration>,
    }

    #[derive(Clone, Default)]
    struct Fake(Arc<Mutex<Held>>);

    impl Fake {
        fn registry(&self) -> Registry {
            Registry::new(
                Repository::runs("registry.example", "Owner", "repo").unwrap(),
                Some(Login {
                    username: "job".into(),
                    password: PASSWORD.into(),
                }),
                Box::new(self.clone()),
                Arc::new(Policy::command().recording()),
            )
        }

        fn calls(&self, method: &str) -> usize {
            let held = self.0.locked();
            held.calls.iter().filter(|c| c.starts_with(method)).count()
        }
    }

    fn status(status: u16) -> Answer {
        Answer {
            status,
            ..Answer::default()
        }
    }

    fn found(bytes: Option<&Vec<u8>>) -> Answer {
        match bytes {
            Some(bytes) => Answer {
                body: bytes.clone(),
                ..status(200)
            },
            None => status(404),
        }
    }

    impl Wire for Fake {
        fn call(&self, ask: &Ask<'_>, limit: Duration) -> Tried<Answer> {
            let mut held = self.0.locked();
            held.calls.push(format!("{:?} {}", ask.method, ask.url));
            held.limits.push(limit);
            if let Some(query) = ask.url.strip_prefix("https://auth.example/token?") {
                let basic = format!("Basic {}", STANDARD.encode(format!("job:{PASSWORD}")));
                if ask.authorization.as_deref() != Some(basic.as_str()) {
                    return Ok(status(401));
                }
                held.scopes.push(query.to_string());
                return Ok(Answer {
                    body: format!("{{\"token\":\"{TOKEN}\"}}").into_bytes(),
                    ..status(200)
                });
            }
            let bearer = format!("Bearer {TOKEN}");
            if !held.open && ask.authorization.as_deref() != Some(bearer.as_str()) {
                return Ok(Answer {
                    authenticate: Some(
                        "Bearer realm=\"https://auth.example/token\",service=\"registry.example\",\
                         scope=\"repository:all:pull,push\""
                            .into(),
                    ),
                    ..status(401)
                });
            }
            if let Some(next) = held.next.pop() {
                return Ok(Answer {
                    body: format!(
                        "{{\"errors\":[{{\"code\":\"DENIED\",\"message\":\"{TOKEN}\"}}]}}"
                    )
                    .into_bytes(),
                    ..status(next)
                });
            }
            let path = ask
                .url
                .strip_prefix("https://registry.example/v2/owner/repo/runs/")
                .expect("a path of the repository")
                .to_string();
            let answer =
                match (ask.method, path.split_once('/')) {
                    (Method::Get, Some(("manifests", tag))) => found(held.manifests.get(tag)),
                    (Method::Get | Method::Head, Some(("blobs", d))) => found(held.blobs.get(d)),
                    (Method::Post, Some(("blobs", "uploads/"))) => Answer {
                        location: Some(held.uploads.clone().unwrap_or_else(|| {
                            "/v2/owner/repo/runs/blobs/uploads/7?state=x".into()
                        })),
                        ..status(202)
                    },
                    (Method::Put, Some(("blobs", _))) => {
                        let (_, named) = path.rsplit_once("digest=").expect("a digest");
                        assert_eq!(named, escaped(&digest(ask.body)));
                        held.blobs.insert(digest(ask.body), ask.body.to_vec());
                        status(201)
                    }
                    (Method::Put, Some(("manifests", tag))) => {
                        held.manifests.insert(tag.into(), ask.body.to_vec());
                        if std::mem::take(&mut held.loses) {
                            return Err(Failed::new(Judged::Unknown, anyhow!("cut")));
                        }
                        status(201)
                    }
                    other => panic!("no such call: {other:?}"),
                };
            Ok(answer)
        }
    }

    fn name(attempt: u32) -> ResultName {
        ResultName::new(17, attempt, Some("linux-x64")).unwrap()
    }

    /// The leading host pulls by the run's id, attempt and system what the
    /// sign job left there, each signed in for this repository alone and for
    /// what it does alone.
    #[test]
    fn the_lead_takes_a_signed_result_from_the_registry() {
        let fake = Fake::default();
        let digest = fake.registry().push(&name(1), b"bundle").unwrap();
        let pulled = fake.registry().pull(&name(1)).unwrap().unwrap();
        assert_eq!(pulled.bundle, b"bundle");
        assert_eq!(pulled.digest, digest);
        assert_eq!(digest, super::digest(b"bundle"));
        let held = fake.0.locked();
        assert_eq!(
            held.manifests.keys().collect::<Vec<_>>(),
            ["17-1-linux-x64"]
        );
        assert_eq!(
            held.scopes,
            [
                "scope=repository%3Aowner%2Frepo%2Fruns%3Apull%2Cpush&service=registry.example",
                "scope=repository%3Aowner%2Frepo%2Fruns%3Apull&service=registry.example",
            ]
        );
        assert!(held.limits.iter().all(|l| *l <= crate::retry::TRY_FOR));
    }

    /// A landing reads a bundle again by its digest, held to it: one that
    /// the registry holds no more is none, and one whose bytes are others is
    /// refused.
    #[test]
    fn a_bundle_is_read_again_by_its_digest() {
        let fake = Fake::default();
        let registry = fake.registry();
        let named = registry.push(&name(1), b"bundle").unwrap();
        let read = registry.bundle(&named).unwrap();
        assert_eq!(read.as_deref(), Some(&b"bundle"[..]));
        assert_eq!(registry.bundle(&super::digest(b"other")).unwrap(), None);
        assert!(registry.bundle("sha256:../../manifests/x").is_err());
        let held = b"bumble".to_vec();
        fake.0.locked().blobs.insert(named.clone(), held);
        assert!(registry.bundle(&named).is_err());
    }

    /// GitHub's token goes to GitHub's registry alone.
    #[test]
    fn githubs_token_goes_to_no_other_registry() {
        let token = || Ok(PASSWORD.to_string());
        let login = Login::of_github("ghcr.io", "job", token).unwrap().unwrap();
        assert_eq!(
            (login.username, login.password.as_str()),
            ("job".into(), PASSWORD)
        );
        let none = Login::of_github("oci.example", "job", || panic!("no token is asked for"));
        assert!(none.unwrap().is_none());
    }

    /// Each attempt of a workflow run leaves a result of its own, and one
    /// that left none reads as none.
    #[test]
    fn each_attempt_leaves_a_result_of_its_own() {
        let fake = Fake::default();
        let registry = fake.registry();
        registry.push(&name(1), b"first").unwrap();
        registry.push(&name(2), b"second").unwrap();
        assert_eq!(registry.pull(&name(1)).unwrap().unwrap().bundle, b"first");
        assert_eq!(registry.pull(&name(2)).unwrap().unwrap().bundle, b"second");
        assert_eq!(registry.pull(&name(3)).unwrap(), None);
    }

    /// A push whose answer was lost reads the name back, and makes nothing
    /// twice; a name that holds another result is not replaced.
    #[test]
    fn a_push_replaces_no_result() {
        let fake = Fake::default();
        fake.0.locked().loses = true;
        let registry = fake.registry();
        registry.push(&name(1), b"bundle").unwrap();
        let puts = fake.calls("Put");
        assert_eq!(puts, 3, "two blobs and one manifest");
        registry.push(&name(1), b"bundle").unwrap();
        assert_eq!(fake.calls("Put"), puts);
        let e = registry.push(&name(1), b"other").unwrap_err();
        assert!(format!("{e:#}").contains("none is replaced"), "{e:#}");
        assert_eq!(registry.pull(&name(1)).unwrap().unwrap().bundle, b"bundle");
    }

    /// Bytes that are not those the manifest names, and a manifest that is
    /// no signed result's, are refused, and never read as no result.
    #[test]
    fn a_result_that_is_not_what_its_manifest_names_is_refused() {
        let fake = Fake::default();
        let registry = fake.registry();
        registry.push(&name(1), b"bundle").unwrap();
        fake.0
            .locked()
            .blobs
            .insert(digest(b"bundle"), b"bumble".to_vec());
        assert!(registry.pull(&name(1)).is_err());

        let change = |change: fn(&mut Manifest)| {
            let mut manifest = Manifest::of(b"bundle");
            change(&mut manifest);
            let bytes = serde_json::to_vec(&manifest).unwrap();
            fake.0.locked().manifests.insert(name(2).to_string(), bytes);
            assert!(registry.pull(&name(2)).is_err(), "{manifest:?}");
        };
        change(|m| m.artifact_type = "application/x".into());
        change(|m| m.layers.clear());
        change(|m| m.layers[0].size = BUNDLE_MOST as u64 + 1);
        change(|m| m.layers[0].digest = "sha256:../../manifests/x".into());
        assert!(registry.push(&name(3), &vec![0; BUNDLE_MOST + 1]).is_err());
    }

    /// A registry that was busy is asked again, and one that refuses is not.
    /// No word of a refusal holds a credential.
    #[test]
    fn a_refusal_holds_no_credential() {
        let fake = Fake::default();
        fake.registry().push(&name(1), b"bundle").unwrap();
        fake.0.locked().next = vec![503];
        assert!(fake.registry().pull(&name(1)).unwrap().is_some());

        fake.0.locked().next = vec![403];
        let calls = fake.calls("");
        let e = format!("{:#}", fake.registry().pull(&name(1)).unwrap_err());
        assert!(e.contains("403 (DENIED)"), "{e}");
        assert!(!e.contains(TOKEN) && !e.contains(PASSWORD), "{e}");
        assert_eq!(fake.calls("") - calls, 3, "the call, the token, the call");
    }

    /// An upload goes to the registry's own host alone.
    #[test]
    fn an_upload_leaves_the_registrys_host_for_no_other() {
        for elsewhere in [
            "https://other.example/x",
            "//other.example/x",
            "http://registry.example/x",
        ] {
            let fake = Fake::default();
            fake.0.locked().uploads = Some(elsewhere.into());
            let e = fake.registry().push(&name(1), b"bundle").unwrap_err();
            assert!(format!("{e:#}").contains("another host"), "{e:#}");
            assert_eq!(fake.calls("Put"), 0);
        }
    }

    /// A registry that asks for no sign-in is given none, and a token
    /// service that is not on HTTPS gets no credential.
    #[test]
    fn a_credential_goes_over_https_where_it_is_asked_for() {
        let fake = Fake::default();
        fake.0.locked().open = true;
        fake.registry().push(&name(1), b"bundle").unwrap();
        assert!(fake.0.locked().scopes.is_empty());

        let registry = fake.registry();
        let session = registry.session("pull");
        let calls = fake.calls("");
        for challenge in ["Bearer realm=\"http://auth.example/token\"", "Bearer", ""] {
            assert!(session.sign_in(challenge).is_err(), "{challenge}");
        }
        assert_eq!(fake.calls(""), calls);
        assert!(session.sign_in("Basic realm=\"x\"").is_ok());
    }

    /// A registry is a host alone, and a system names a tag.
    #[test]
    fn a_name_that_no_registry_takes_is_refused() {
        let runs = |r: &str, o: &str, n: &str| Repository::runs(r, o, n).map(|r| r.to_string());
        assert_eq!(
            runs("ghcr.io", "Owner", "Repo").unwrap(),
            "ghcr.io/owner/repo/runs"
        );
        assert!(runs("localhost:5000", "o", "r").is_ok());
        for registry in ["", "https://ghcr.io", "ghcr.io/x", "a@b", "ghcr.io:x"] {
            assert!(runs(registry, "o", "r").is_err(), "{registry}");
        }
        assert!(runs("ghcr.io", "..", "r").is_err());
        assert_eq!(ResultName::new(3, 1, None).unwrap().to_string(), "3-1-any");
        assert!(ResultName::new(3, 1, Some("a/b")).is_err());
        assert!(ResultName::new(3, 1, Some(&"x".repeat(TAG_MOST))).is_err());
    }
}
