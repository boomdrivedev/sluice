//! What sluice asks of AWS for a CodeBuild pool, and nothing of the rest of
//! AWS: a door started and looked up, builds and projects read, a file
//! written once and read, a digest signed, a
//! key's public half and state read, and a secret read. `sdk.rs` makes
//! the calls, and `fake.rs` stands for AWS in a test. `suite.rs` says what
//! each of them promises.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use chrono::{DateTime, Utc};

/// What a call that makes something once found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    /// This call made it.
    New,
    /// It stood already, and this call changed nothing of it.
    There,
}

/// One start of a door, as Step Functions keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Execution {
    /// Whether it still goes.
    pub going: bool,
    /// The input that it was started with.
    pub input: String,
    /// The ARN of the build that it started, once it ended with one.
    pub build: Option<String>,
    /// AWS's words where it failed.
    pub why: Option<String>,
}

/// One variable of a project or of a build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variable {
    pub value: String,
    /// `PLAINTEXT`, or the store that CodeBuild takes the value from.
    pub kind: String,
}

/// What a start could change of a machine: each setting by its name, as text,
/// and the variables. A project and a build are read into it by one code, so
/// the two compare.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub each: BTreeMap<String, String>,
    pub variables: BTreeMap<String, Variable>,
}

/// A build, as CodeBuild answers it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Build {
    pub arn: String,
    /// The name of its project.
    pub project: String,
    /// `IN_PROGRESS`, `SUCCEEDED`, or how else it ended.
    pub status: String,
    /// When it left its queue for a machine.
    pub left_queue: Option<DateTime<Utc>>,
    /// The address of its log.
    pub log: Option<String>,
    /// Whether a person may open a session on its machine.
    pub session: bool,
    pub settings: Settings,
}

/// A project, as CodeBuild answers it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Project {
    pub name: String,
    pub arn: String,
    pub settings: Settings,
}

/// The bytes of a file that is written.
#[derive(Clone, Copy, Debug)]
pub enum Content<'a> {
    Bytes(&'a [u8]),
    File(&'a Path),
}

/// What sluice asks of AWS under one session, in one region.
pub trait Aws: Send + Sync {
    /// Start the door `door`, a state machine by its ARN, under `name`. A
    /// name is taken once: a second start under it starts nothing.
    fn start_execution(&self, door: &str, name: &str, input: &str) -> Result<Made>;

    /// The start `execution`, by its ARN; none where no start has the name.
    fn describe_execution(&self, execution: &str) -> Result<Option<Execution>>;

    /// Each build of `arns` that CodeBuild knows.
    fn batch_get_builds(&self, arns: &[String]) -> Result<Vec<Build>>;

    /// Each project of `names` that CodeBuild knows.
    fn batch_get_projects(&self, names: &[String]) -> Result<Vec<Project>>;

    /// Write the file `key`, with `metadata` beside it, where none has that
    /// name.
    fn put_new(
        &self,
        bucket: &str,
        key: &str,
        content: Content<'_>,
        metadata: &BTreeMap<String, String>,
    ) -> Result<Made>;

    /// An address that reads the file `key`, and nothing else, for `lasts`.
    fn signed_address(&self, bucket: &str, key: &str, lasts: Duration) -> Result<String>;

    /// Read the file `key` into the new file `into`, and answer its metadata;
    /// none where there is no such file. One of more than `most` bytes is
    /// refused.
    fn get_object(
        &self,
        bucket: &str,
        key: &str,
        into: &Path,
        most: u64,
    ) -> Result<Option<BTreeMap<String, String>>>;

    /// The DER signature of the SHA-256 `digest` by the key `key`, an ARN.
    fn sign(&self, key: &str, digest: &[u8; 32]) -> Result<Vec<u8>>;

    /// The state of the key `key`, an ARN, as AWS names it: `Enabled` for one
    /// that signs.
    fn key_state(&self, key: &str) -> Result<String>;

    /// The public half of the key `key`, an ARN, as its DER
    /// SubjectPublicKeyInfo.
    fn public_half(&self, key: &str) -> Result<Vec<u8>>;

    /// The text of the secret `name`.
    fn secret(&self, name: &str) -> Result<String>;
}

/// A session: the calls that it allows, and when it ends.
#[derive(Clone)]
pub struct Session {
    pub aws: Arc<dyn Aws>,
    pub until: DateTime<Utc>,
}

/// How a host reaches AWS.
pub trait Reach: Send + Sync {
    /// A new session of the role `role`, by its ARN, in `region`.
    fn session(&self, region: &str, role: &str) -> Result<Session>;
}

/// Reads a signed address, which takes no session.
pub trait Addresses: Send + Sync {
    /// Read the file at `address` into the new file `into`. One of more than
    /// `most` bytes is refused. The address is never in an error's words,
    /// since whoever has it can read the file.
    fn read(&self, address: &str, into: &Path, most: u64) -> Result<()>;
}
