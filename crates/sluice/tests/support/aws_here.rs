//! The fake of AWS as the CLI's tests reach it: a client on the test's
//! thread that answers each call in the test's own process, with no
//! connection, what the fake saw, and the builds and artifacts it holds.

use aws_smithy_http_client::test_util::infallible_client_fn;
use aws_smithy_types::body::SdkBody;
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use p256::ecdsa::SigningKey;
use serde_json::json;
use sluice::profiles::codebuild::sdk::Chain;

use super::aws::{as_no_one, operation, FakeAws, ACCOUNT, REGION};
use super::http::{self, Answer, Request};

impl FakeAws {
    /// The fake holding a P-256 key aliased `alias`; the key.
    pub fn with_key(&self, alias: &str) -> SigningKey {
        let key = SigningKey::random(&mut rand_core::OsRng);
        self.held.lock().unwrap().key = Some((alias.into(), key.clone()));
        key
    }

    /// Every request it saw.
    pub fn requests(&self) -> Vec<Request> {
        self.seen.lock().unwrap().clone()
    }

    /// The operations asked of it, by CodeBuild's, KMS's and STS's target
    /// or S3's method and path.
    pub fn operations(&self) -> Vec<String> {
        self.requests().iter().map(operation).collect()
    }

    /// The tests' host on this thread pointed at the fake: every call a
    /// command makes to AWS is answered here, in this process with no
    /// connection, with credentials of no one and no AWS file read.
    pub fn point_here(&self) {
        let aws = self.clone();
        let client = infallible_client_fn(move |req| response(aws.take(&request(&req))));
        let chain = Chain {
            client,
            ..as_no_one(None)
        };
        super::fake_host::AWS_AT.with(|a| *a.borrow_mut() = Some(chain));
    }

    /// A build of `project` the fake holds, ended `status`, its variables
    /// `variables` and its artifact `object` with the SHA-256 `sha256`.
    pub fn put_build(
        &self,
        project: &str,
        status: &str,
        variables: &[(&str, &str)],
        artifact: Option<(&str, &str)>,
    ) -> String {
        let mut held = self.held.lock().unwrap();
        let id = format!("{project}:{:08}", held.builds.len() + 1);
        let arn = format!("arn:aws:codebuild:{REGION}:{ACCOUNT}:build/{id}");
        let mut build = json!({
            "id": id,
            "arn": arn,
            "projectName": project,
            "buildStatus": status,
            "currentPhase": if status == "IN_PROGRESS" { "BUILD" } else { "COMPLETED" },
            "buildComplete": status != "IN_PROGRESS",
            "startTime": 1_794_000_000.0,
            "endTime": 1_794_000_600.0,
            "environment": {
                "type": "LINUX_EC2",
                "image": "aws/codebuild/amazonlinux-x86_64-standard:5.0",
                "computeType": "BUILD_GENERAL1_SMALL",
                "environmentVariables": variables
                    .iter()
                    .map(|(n, v)| json!({ "name": n, "value": v, "type": "PLAINTEXT" }))
                    .collect::<Vec<_>>(),
            },
        });
        if let Some((location, sha256)) = artifact {
            build["artifacts"] = json!({ "location": location, "sha256sum": sha256 });
        }
        held.builds.push(build);
        arn
    }
}

/// A call the SDK made through the fake's client, as the fake takes it:
/// its method, its path with its query, its headers, with the `Host` its
/// address names as one sent over HTTP bears, and its body.
fn request(req: &::http::Request<SdkBody>) -> Request {
    let mut headers: Vec<(String, String)> = req
        .headers()
        .iter()
        .map(|(k, v)| {
            (
                k.as_str().to_string(),
                String::from_utf8_lossy(v.as_bytes()).into(),
            )
        })
        .collect();
    if let Some(host) = req.uri().authority() {
        if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("host")) {
            headers.push(("host".into(), host.to_string()));
        }
    }
    Request {
        method: req.method().to_string(),
        path: req
            .uri()
            .path_and_query()
            .map_or_else(|| "/".into(), |p| p.to_string()),
        headers,
        body: String::from_utf8_lossy(req.body().bytes().unwrap_or_default()).into(),
    }
}

/// The fake's answer as its client gives it to the SDK, a body
/// [`http::BYTES`] marks as the bytes its base64 says.
fn response((status, headers, body): Answer) -> ::http::Response<SdkBody> {
    let binary = headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case(http::BYTES));
    let body = match binary {
        true => STANDARD.decode(body.trim()).expect("a body of base64"),
        false => body.into_bytes(),
    };
    use ::http::header::{HeaderName, HeaderValue, CONTENT_LENGTH};
    let mut fields = ::http::HeaderMap::new();
    for (k, v) in headers
        .iter()
        .filter(|(k, _)| !k.eq_ignore_ascii_case(http::BYTES))
    {
        fields.append(
            HeaderName::try_from(k.as_str()).expect("a header's name"),
            HeaderValue::try_from(v.as_str()).expect("a header's value"),
        );
    }
    fields.insert(CONTENT_LENGTH, HeaderValue::from(body.len()));
    let mut answer = ::http::Response::new(SdkBody::from(body));
    *answer.status_mut() = status.try_into().expect("a status");
    *answer.headers_mut() = fields;
    answer
}

/// The files under `dir`, zipped as CodeBuild zips an artifact.
pub fn zip_of(dir: &std::path::Path) -> Vec<u8> {
    use std::io::Write as _;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let mut entries: Vec<_> = std::fs::read_dir(&d)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .collect();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let name = p.strip_prefix(dir).unwrap().to_str().unwrap().to_string();
            zip.start_file(name, options).unwrap();
            zip.write_all(&std::fs::read(&p).unwrap()).unwrap();
        }
    }
    zip.finish().unwrap().into_inner()
}

/// The hex SHA-256 of `bytes`.
pub fn sha256(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
