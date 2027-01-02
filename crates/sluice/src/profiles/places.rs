//! The place seam: a checkout of exactly the candidate, and its removal with
//! everything started in it ended (`a-place-holds-exactly-its-revision`,
//! `a-release-ends-everything-started-in-its-place`).
//!
//! The one method, a git worktree
//! (`a-place-is-a-detached-git-worktree-with-no-hook-run`): `git worktree
//! add --detach` under `<common>/sluice/.places/`, with no hook run, since
//! nothing of the candidate's may run outside the executor. `[checkout]`
//! names no method, and a policy that names one is refused.
//!
//! A place holds its candidate and nothing restored from another place: the
//! caches its runs share are the host's, which the check seam gives them
//! (`shared-caches-are-the-hosts-and-change-no-outcome`). A policy that
//! still declares `[[checkout.cache]]` is refused when it is read, so none
//! reaches a place, and the caches an earlier sluice saved under
//! `<common>/sluice/.caches/` are removed when a place is made.
//!
//! A place holds its ports themselves when `[checkout] ports` names any
//! (`each-place-holds-its-own-ports-for-its-whole-life`): the host
//! holds each port a live place holds, by the port and across every
//! repository, under `$XDG_STATE_HOME/sluice/ports/held/<port>` (else
//! `~/.local/state`), each naming the record of the place that holds it,
//! under `ports/.lock`; a port whose record is gone is free again. A new
//! place takes, from `ports_from`, 20000 by default, above worktrunk's
//! `hash_port` range, the lowest run of as many ports as its policy names
//! in which no port is held by a live place and each port is free, one
//! port per name in the order written. Its record is written first, so a
//! hold names a record that exists, then each port is held, then the
//! record is written with `ports`, each name and its port, which every
//! later reading takes and none reckons again from a policy; a release
//! frees each port its record names. An older sluice's blocks,
//! `ports/<n>`, are read by nothing. The place gives its checks
//! `SLUICE_PLACE`, a short name unique to it, and `SLUICE_PORT_<NAME>`
//! for each name.
//!
//! A session's own worktree is adopted, never made: its record, `kind:
//! "session"`, names the worktree and its branch and holds its ports from
//! its first run until `sluice release`, which ends its runs, runs the
//! release command once, removes its scratch directory and lets its ports
//! go, and never removes the worktree. Its record keeps when its last run
//! started, and `session_places` lists every such record with whether its
//! worktree still exists, so the core can release one whose worktree is
//! gone: its stored release run once from its scratch directory, then freed
//! (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`).
//!
//! A release of a session's place or of a preview that fails keeps the
//! place's record, with what failed, how many times it was tried and whether
//! it is held (`a-failed-release-holds-its-place-and-never-its-branch`): a
//! session's place at once, since no round releases it, and a preview once
//! it has been tried more than its branch's `release_retries`.
//! [`Checkout::free`] lets go of a place with nothing run in its name. A
//! place whose working copy is gone has the release its last run stored run
//! once, in its scratch directory, with the ports and environment stored
//! with it, and is then freed whatever it did ([`Checkout::release_gone`]);
//! its record notes the release started first, so a free that fails part way
//! and is tried again runs nothing.
//!
//! A candidate's or a preview's place is gone too where git no longer lists
//! its folder as a worktree of the repository, as git leaves a folder whose
//! removal it stopped part way; git's list is read from the repository's
//! files, the folder matched by what it is on disk and not by how its path
//! is spelled, with no process started. sluice removes what is left of such
//! a folder itself, since git refuses to; a folder git lists goes by `git
//! worktree remove`. A session's place is gone only once its worktree is no
//! directory
//! (`a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never`).
//!
//! A preview is a place made as a candidate's is, at a revision its branch
//! has landed
//! (`a-preview-is-made-only-at-a-landed-revision-and-decides-nothing`), and
//! released only when asked, or by the core when its command failed; one
//! whose checkout is gone is freed. Its record, `kind: "preview"`, is kept
//! apart from the others, at `<common>/sluice/.previews/<name>.json` beside
//! its checkout, so a sluice that predates previews never reads one. Each
//! port it holds is given a name too, `SLUICE_NAME_<NAME>`: one DNS label
//! made of the port's name, the revision, the branch and the repository,
//! unique among the repository's previews. A preview released because its
//! command failed keeps its record, holding nothing, with what the command
//! printed, until it is released again.
//!
//! However a preview is let go, released or freed, what its command left
//! running ends first, by the mark that the preview's id gives each process
//! of it and by the groups written down in its run ([`crate::runs::left`]);
//! one that cannot be ended keeps a preview that is released, and is named
//! where one is freed. Then the containers the host's engine holds for it
//! end between its release command, where one runs, and its checkout's
//! removal, while it still holds its ports and names
//! (`a-release-ends-everything-started-in-its-place`): those that mount
//! its checkout or scratch, publish one of its ports, or carry its
//! `SLUICE_PLACE` as their `sluice.place` label. The end is the check
//! seam's, a [`ContainerEnd`] the binding hands this profile. A container
//! it cannot remove keeps the preview whole: a release keeps the failure
//! as a failing release command's, and a free fails before it lets
//! anything go, so a gone preview is freed only once its containers end,
//! its stored release never run again.
//!
//! What made each place is recorded before the place is made, at
//! `<common>/sluice/.places/<name>.json`, so `release` needs no policy and
//! touches only what that record names: every path and branch it touches
//! is derived from the place's name or read from its record, never
//! searched for.
//!
//! A place's scratch directory, its checks' `SLUICE_TMP`, is under the host
//! user's own directory, `/tmp` resolved and `sluice-<uid>`, apart from
//! every repository: 10 hex digits of the SHA-1 of the repository's common
//! directory, then 10 of the place's name, the same length for every place
//! of every repository on the host whatever its name, its worktree's
//! location or the repository's. The user's directory and the repository's
//! under it are made readable, writable and searchable by the user alone,
//! and one that is a link, another user's or open to others is refused and
//! left as it is. A place's record names its scratch before it is made, and
//! every run, release and gone release reads it from there, making it again
//! where the system emptied it
//! (`a-places-scratch-has-a-short-path-that-its-record-names`). A record
//! that names no scratch does not read.
//!
//! Every tree sluice removes of a place, what is left of its folder and
//! its scratch, goes by [`remove_tree`]: each folder in it its owner
//! cannot write is made so first, since a check can leave folders
//! read-only (a copy out of the Nix store, bun's install cache), and a
//! removal that still fails names the path that refused it.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::File;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context as _, Result};
use serde::{Deserialize, Serialize};
use sluice_seams::{
    Adopted, Asked, BaseCheck, CheckedOut, Checkout, GoneRelease, LastResult, Limits, Place,
    PreviewEnd, PreviewPlace, ReleaseFailure, ReleasePolicy, ReleaseUnderWay, Released, Rev,
    RunHandle, SessionPlace, Setting, Settings,
};

use crate::runs::{dir_name, flat_name, ReleaseWith, Request, Runs, SESSION};

#[cfg(test)]
mod checkout_tests;
mod worktrees;
pub use worktrees::{GitWorktrees, Worktrees};

/// Builds a session's place's release command from the policy's `[tests]`
/// and limits, under the executor its runs had, writing what the toolchain
/// and the executor need in the directory given: the check seam's, handed to
/// this profile by the binding (`each-seam-is-bound-by-naming-one-profile`).
pub type ReleaseBuilder =
    Box<dyn Fn(&Place, &Settings, &Limits, &Path) -> Result<Option<Request>> + Send + Sync>;

/// Whether the policy's `[tests]` name a release command, read from them
/// alone, with nothing made: the check seam's, handed to this profile by
/// the binding beside its [`ReleaseBuilder`].
pub type ReleaseNamed = Box<dyn Fn(&Settings) -> Result<bool> + Send + Sync>;

/// Ends what the engine holds for a place: the check seam's, handed to
/// this profile by the binding.
pub type ContainerEnd = Box<dyn Fn(&Place) -> Result<()> + Send + Sync>;

/// The runs of a repository's places as this profile ends and releases
/// them: [`Runs`], whose supervisors and release commands are processes
/// of their own.
pub trait PlaceRuns: Send + Sync {
    /// [`Runs::discard`].
    fn discard(&self, name: &str) -> Result<()>;
    /// [`Runs::discard_all`].
    fn discard_all(&self, place: &str) -> Result<()>;
    /// [`Runs::end_keeping`].
    fn end_keeping(&self, name: &str) -> Result<()>;
    /// [`Runs::release_dir`].
    fn release_dir(&self, place: &str) -> PathBuf;
    /// [`Runs::release_gone`].
    fn release_gone(&self, name: &str, cwd: &Path) -> Result<bool>;
    /// [`Runs::remove`].
    fn remove(&self, name: &str) -> Result<()>;
    /// [`Runs::remove_ran`].
    fn remove_ran(&self, name: &str) -> Result<bool> {
        self.remove(name).map(|()| true)
    }
    /// [`Runs::ended_within`].
    fn ended_within(&self, _name: &str, _within: Duration) -> Result<bool> {
        Ok(true)
    }
    /// [`Runs::ending`].
    fn ending(&self) -> Vec<String> {
        Vec::new()
    }
    /// [`Runs::release_keeping`].
    fn release_keeping(&self, name: &str) -> Result<()>;
    /// [`Runs::remove_all_with`].
    fn remove_all_with(&self, place: &str, with: ReleaseWith) -> Result<()>;
    /// [`Runs::accept_release`].
    fn accept_release(&self, _place: &str) -> bool {
        false
    }
}

impl PlaceRuns for Runs {
    fn discard(&self, name: &str) -> Result<()> {
        Runs::discard(self, name)
    }
    fn discard_all(&self, place: &str) -> Result<()> {
        Runs::discard_all(self, place)
    }
    fn end_keeping(&self, name: &str) -> Result<()> {
        Runs::end_keeping(self, name)
    }
    fn release_dir(&self, place: &str) -> PathBuf {
        Runs::release_dir(self, place)
    }
    fn release_gone(&self, name: &str, cwd: &Path) -> Result<bool> {
        Runs::release_gone(self, name, cwd)
    }
    fn remove(&self, name: &str) -> Result<()> {
        Runs::remove(self, name)
    }
    fn remove_ran(&self, name: &str) -> Result<bool> {
        Runs::remove_ran(self, name)
    }
    fn ended_within(&self, name: &str, within: Duration) -> Result<bool> {
        Runs::ended_within(self, name, within)
    }
    fn ending(&self) -> Vec<String> {
        Runs::ending(self)
    }
    fn release_keeping(&self, name: &str) -> Result<()> {
        Runs::release_keeping(self, name)
    }
    fn remove_all_with(&self, place: &str, with: ReleaseWith) -> Result<()> {
        Runs::remove_all_with(self, place, with)
    }
    fn accept_release(&self, place: &str) -> bool {
        Runs::accept_release(self, place)
    }
}

/// Whose a place is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    /// A candidate's, made by sluice and removed on release.
    #[default]
    Made,
    /// A session's own worktree, adopted for its runs and never removed.
    Session,
    /// A preview, made at a landed revision and released when asked.
    Preview,
}

/// What made a place: `<common>/sluice/.places/<name>.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Made {
    #[serde(default)]
    kind: Kind,
    method: String,
    /// A session's place: the branch whose policy its runs are held to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    branch: Option<String>,
    /// The ports it holds, `SLUICE_PORT_<NAME>` and its port, given when it
    /// was made, or a session's at its first run, and held until its release.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    ports: BTreeMap<String, String>,
    /// The checkout, once it exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path: Option<PathBuf>,
    /// The checkout cache an older sluice kept on the record: read, and
    /// ignored; a policy that still declares one is refused before any
    /// place is made.
    #[serde(rename = "caches", default, skip_serializing)]
    _caches: serde::de::IgnoredAny,
    /// A session's place: when its last run started; a preview: when it
    /// was made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_run: Option<String>,
    /// A preview's revision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    revision: Option<Rev>,
    /// A preview's `SLUICE_NAME_<NAME>` for each port.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    names: BTreeMap<String, String>,
    /// A preview's addresses, filled in.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    addresses: BTreeMap<String, String>,
    /// A preview's command's run, once started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    run: Option<String>,
    /// A preview released because its command failed: what it printed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    failed: Option<String>,
    /// A session's place: how its last run ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_result: Option<LastResult>,
    /// A session's place: the early check's last finding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    base_check: Option<BaseCheck>,
    /// A session's place or a preview: its release failed, and how.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    release_failed: Option<ReleaseFailure>,
    /// Its working copy was gone, and the release its runs stored was
    /// started then: never started again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gone_release: Option<String>,
    /// A preview's drive, as its caller named it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drive: Option<String>,
    /// A preview's id, a UUID of version 4 made with its record; none on a
    /// record an earlier sluice wrote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    /// When a preview was first read up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    up: Option<String>,
    /// The end of the lease of a preview made for the cloud's ask; none
    /// for a caller's, and on a record an earlier sluice wrote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lease: Option<String>,
    /// Why a preview ends, once its release began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end: Option<PreviewEnd>,
    /// Its scratch directory, named before it is made, under the user's own
    /// directory at a path that grows with neither the place's name nor
    /// where its checkout or the repository is.
    scratch: PathBuf,
}

impl Made {
    fn new(kind: Kind, method: &str, scratch: PathBuf) -> Made {
        Made {
            kind,
            method: method.into(),
            branch: None,
            ports: BTreeMap::new(),
            path: None,
            _caches: serde::de::IgnoredAny,
            last_run: None,
            revision: None,
            names: BTreeMap::new(),
            addresses: BTreeMap::new(),
            run: None,
            failed: None,
            last_result: None,
            base_check: None,
            release_failed: None,
            gone_release: None,
            drive: None,
            id: None,
            up: None,
            lease: None,
            end: None,
            scratch,
        }
    }
}

/// A UUID of version 4 from the system's random source, hyphenated and in
/// lower case: a preview's id.
fn new_id() -> String {
    use rand_core::RngCore as _;
    let mut bytes = [0u8; 16];
    rand_core::OsRng.fill_bytes(&mut bytes);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// The name of the scratch directory of the place `name`, the first 10 hex
/// digits of the SHA-1 of its name, so its path is the same length for every
/// place of the repository.
pub fn scratch_name(name: &str) -> String {
    let mut hasher = gix::hash::hasher(gix::hash::Kind::Sha1);
    hasher.update(name.as_bytes());
    hasher
        .try_finalize()
        .expect("a place's name is no SHA-1 collision")
        .to_hex_with_len(10)
        .to_string()
}

/// The host user's own directory, which holds the scratch of every
/// repository's checkouts: `/tmp` resolved, then `sluice-` and the effective
/// user's id, `/private/tmp/sluice-501` on macOS. Resolved, since the
/// sandbox matches resolved paths; made from nothing a process's environment
/// says, so every process of the user on the host finds the same directory.
pub fn user_scratch() -> Result<PathBuf> {
    let tmp = std::fs::canonicalize("/tmp").context("resolving /tmp")?;
    Ok(tmp.join(format!("sluice-{}", nix::unistd::geteuid())))
}

/// The tests' way to name the directory standing for the user's own,
/// [`user_scratch`]: where set, the binding hands it to
/// [`Places::with_scratch_root`], since sluice's gate runs the tests under
/// the sandbox, where a binary a test starts may write the tests' own
/// directories and not `/tmp/sluice-<uid>`. A host sets none.
pub const USER_SCRATCH_VAR: &str = "SLUICE_USER_SCRATCH";

/// git's hash of `text` as a blob, as `git hash-object --stdin` gives it,
/// computed with no process started, so a place's names stay what
/// they were across sluice's builds.
fn blob_hash(text: &str) -> Result<String> {
    let id = gix::objs::compute_hash(
        gix::hash::Kind::Sha1,
        gix::objs::Kind::Blob,
        text.as_bytes(),
    )
    .map_err(|e| anyhow!("hashing {text}: {e}"))?;
    Ok(id.to_string())
}

/// The repository's key, the first 10 hex digits of the SHA-1 of its common
/// directory's path, so two copies of a repository keep their scratch apart,
/// and no process is started for it.
pub fn repository_key(common: &Path) -> String {
    use std::os::unix::ffi::OsStrExt as _;
    let mut hasher = gix::hash::hasher(gix::hash::Kind::Sha1);
    hasher.update(common.as_os_str().as_bytes());
    hasher
        .try_finalize()
        .expect("a path is no SHA-1 collision")
        .to_hex_with_len(10)
        .to_string()
}

/// Why a directory of `kind`, owned by `owner` with `mode`, is not one the
/// user `uid` may keep a scratch under: a link, not a directory, another
/// user's, or one others may enter. sluice changes nothing it finds, a mode
/// the user widened among it.
fn own_dir(
    kind: std::fs::FileType,
    owner: u32,
    mode: u32,
    uid: u32,
) -> std::result::Result<(), &'static str> {
    if kind.is_symlink() {
        Err("is a link")
    } else if !kind.is_dir() {
        Err("is not a directory")
    } else if owner != uid {
        Err("belongs to another user")
    } else if mode & 0o077 != 0 {
        Err("may be entered by others")
    } else {
        Ok(())
    }
}

/// `dir`, read as `meta`, refused with its path unless it is a directory of
/// the user's own, closed to everyone else, in the words both the making and
/// the sweep say it in.
fn is_own(dir: &Path, meta: &std::fs::Metadata) -> Result<()> {
    use std::os::unix::fs::MetadataExt as _;
    own_dir(
        meta.file_type(),
        meta.uid(),
        meta.mode(),
        nix::unistd::geteuid().as_raw(),
    )
    .map_err(|what| {
        anyhow!(
            "{} is not a directory of this user's own, closed to everyone else: {what}; remove it, and sluice makes it again",
            dir.display()
        )
    })
}

/// `dir` made readable, writable and searchable by the user alone, or, where
/// it is there, refused with its path unless it is so: nothing of one
/// refused is changed or removed. One another process of the user made first
/// is no error.
pub(crate) fn make_own(dir: &Path) -> Result<()> {
    use std::os::unix::fs::DirBuilderExt as _;
    match std::fs::DirBuilder::new().mode(0o700).create(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {
            return Err(e).with_context(|| format!("creating {}", dir.display()));
        }
        _ => {}
    }
    let meta =
        std::fs::symlink_metadata(dir).with_context(|| format!("reading {}", dir.display()))?;
    is_own(dir, &meta)
}

/// Every directory in `dir`, pushed onto `out`; none where `dir` is not
/// there.
fn list_dirs(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("listing {}", dir.display())),
    };
    for e in entries {
        let e = e?;
        if e.file_type()?.is_dir() {
            out.push(e.path());
        }
    }
    Ok(())
}

/// Whether `dir` is named as [`scratch_name`] names a scratch directory.
fn is_scratch_name(dir: &OsString) -> bool {
    dir.to_str()
        .is_some_and(|d| d.len() == 10 && d.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// What the records under `.places/` and `.previews/` name of the
/// repository's directory under the user's, so [`Places::remove_unnamed`]
/// removes nothing a record may name. Names alone are compared: whole paths
/// would need every process to spell a record's path alike.
#[derive(Default)]
struct Named {
    /// The file names of the scratch directories records name.
    dirs: BTreeSet<OsString>,
    /// A record cannot be read and its file name was cut short: it may
    /// name any scratch directory.
    short: bool,
}

impl Named {
    /// Whether a record may name the scratch directory `dir`.
    fn keeps(&self, dir: &OsString) -> bool {
        self.dirs.contains(dir) || (self.short && is_scratch_name(dir))
    }
}

/// The name of a candidate's place, read back from its record's file name
/// `stem`; none for a name cut short, which says nothing of the name it
/// was.
fn read_name(stem: &str) -> Option<String> {
    if stem.contains("%~") {
        return None;
    }
    Some(
        stem.replace("%2F", "/")
            .replace("%2E", ".")
            .replace("%25", "%"),
    )
}

/// The ports `[checkout] ports` names, from `ports_from`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Ports {
    names: Vec<String>,
    from: u32,
}

/// Where a place's ports begin by default: above `hash_port`'s 10000 to
/// 19999, below every system's ephemeral range.
const PORTS_FROM: u32 = 20000;

impl Ports {
    fn read(checkout: &Settings) -> Result<Option<Ports>> {
        let names = match checkout.get("ports") {
            None => return Ok(None),
            Some(Setting::List(xs)) if xs.is_empty() => return Ok(None),
            Some(Setting::List(xs)) => xs.clone(),
            Some(_) => bail!("[checkout] ports must be a list of names"),
        };
        let mut seen = std::collections::BTreeSet::new();
        for n in &names {
            if n.is_empty()
                || !n
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                bail!("[checkout] ports: {n:?} must be letters, digits, '-' and '_'");
            }
            if !seen.insert(env_name(n)) {
                bail!("[checkout] ports names {} twice", env_name(n));
            }
        }
        let from = match checkout.get("ports_from") {
            None => PORTS_FROM,
            Some(Setting::Text(t)) => match t.parse::<u32>() {
                Ok(n) if (1024..65536).contains(&n) => n,
                _ => bail!("[checkout] ports_from = {t}: a port from 1024 to 65535"),
            },
            Some(_) => bail!("[checkout] ports_from must be a number"),
        };
        Ok(Some(Ports { names, from }))
    }
}

/// `SLUICE_PORT_<NAME>`: the name upper-cased, `-` written `_`.
fn env_name(name: &str) -> String {
    format!("SLUICE_PORT_{}", env_part(name))
}

/// `SLUICE_NAME_<NAME>`: a preview's name for the port `name`.
fn name_env(name: &str) -> String {
    format!("SLUICE_NAME_{}", env_part(name))
}

fn env_part(name: &str) -> String {
    name.to_ascii_uppercase().replace('-', "_")
}

/// The longest a DNS label may be.
const LABEL: usize = 63;

/// `text` as part of a DNS label: lower-case letters, digits and single
/// hyphens, none at either end.
fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// A preview's name for its port `port`, one DNS label:
/// `<port>-<rev>--<branch>--<repository>`, the port and the revision kept
/// whole; past 63 characters the rest is cut, and `hash`, six characters
/// of a hash of the whole, added so two long names that share a beginning
/// stay apart.
fn label(port: &str, rev: &str, branch: &str, repository: &str, hash: &str) -> String {
    let head = format!("{}-{rev}--", slug(port));
    let tail = format!("{}--{}", slug(branch), slug(repository));
    let whole = format!("{head}{tail}");
    if whole.len() <= LABEL {
        return whole.trim_end_matches('-').to_string();
    }
    let room = LABEL.saturating_sub(head.len() + 1 + hash.len());
    let cut = tail[..room.min(tail.len())].trim_end_matches('-');
    format!("{head}{cut}-{hash}")
}

/// The repository's name, from its common directory as `devurl` takes
/// it: `<project>.git` names the project, and a `.git`, `.bare` or `git`
/// directory names the one that holds it.
fn repository(common: &Path) -> String {
    let base = common
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = base.strip_suffix(".git").unwrap_or(&base);
    let name = name.trim_start_matches('.');
    match name {
        "" | "bare" | "git" => common
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "repository".into()),
        n => n.to_string(),
    }
}

/// Each `{name.<port>}` and `{port.<port>}` of `template` filled in; an
/// error naming the address when it names a port that is not listed.
fn fill(
    label: &str,
    template: &str,
    names: &BTreeMap<String, String>,
    ports: &BTreeMap<String, String>,
) -> Result<String> {
    let mut out = String::new();
    let mut rest = template;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let close = rest[i..]
            .find('}')
            .ok_or_else(|| anyhow!("[preview] addresses {label} leaves a {{ open"))?;
        let inner = &rest[i + 1..i + close];
        let value = match inner.split_once('.') {
            Some(("name", p)) => names.get(&name_env(p)),
            Some(("port", p)) => ports.get(&env_name(p)),
            _ => None,
        };
        let Some(value) = value else {
            return Err(sluice_seams::UnlistedPort(format!(
                "[preview] addresses {label} names {{{inner}}}, a port [checkout] ports does not list"
            ))
            .into());
        };
        out.push_str(value);
        rest = &rest[i + close + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Whether nothing listens on `port` and it can be bound.
fn port_free(port: u16) -> bool {
    let local = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).is_ok()
        && TcpStream::connect_timeout(&local, Duration::from_millis(100)).is_err()
}

/// The host's held ports, shared by every repository.
fn ports_dir() -> Result<PathBuf> {
    Ok(crate::instance::state_dir()?.join("ports"))
}

/// The host's ports, locked while held.
fn lock_ports(dir: &Path) -> Result<File> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let lock = File::create(dir.join(".lock"))?;
    lock.lock()?;
    Ok(lock)
}

/// Whether `port`, as `held/<port>` in `held` says, is held by a live
/// place other than the one whose record is `record`: one whose record
/// exists.
fn held_by_another(held: &Path, port: u32, record: &Path) -> Result<bool> {
    match std::fs::read(held.join(port.to_string())) {
        Ok(holder) => {
            let holder = PathBuf::from(String::from_utf8_lossy(&holder).trim());
            Ok(holder != record && holder.exists())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Hold, for the place whose record is `record`, the lowest run of as many
/// ports as `ports` names, from its `ports_from`, in which no port is held
/// by a live place and each port is free; each name's `SLUICE_PORT_<NAME>`
/// and its port.
fn hold_ports(
    dir: &Path,
    ports: &Ports,
    record: &Path,
    free: &dyn Fn(u16) -> bool,
) -> Result<BTreeMap<String, String>> {
    let _lock = lock_ports(dir)?;
    let held = dir.join("held");
    std::fs::create_dir_all(&held).with_context(|| format!("creating {}", held.display()))?;
    let n = ports.names.len() as u32;
    let mut first = ports.from;
    while first + n <= 65536 {
        let mut taken = None;
        for port in first..first + n {
            if held_by_another(&held, port, record)? || !free(port as u16) {
                taken = Some(port);
                break;
            }
        }
        if let Some(port) = taken {
            first = port + 1;
            continue;
        }
        let mut out = BTreeMap::new();
        for (name, port) in ports.names.iter().zip(first..) {
            std::fs::write(
                held.join(port.to_string()),
                record.to_string_lossy().as_bytes(),
            )?;
            out.insert(env_name(name), port.to_string());
        }
        return Ok(out);
    }
    bail!(
        "no run of {n} free ports from {} is left on this host",
        ports.from
    )
}

/// Let go of each port of `ports` the place whose record is `record`
/// holds; a port another place holds now is left to it.
fn free_ports(dir: &Path, ports: &BTreeMap<String, String>, record: &Path) -> Result<()> {
    if ports.is_empty() {
        return Ok(());
    }
    let _lock = lock_ports(dir)?;
    for port in ports.values() {
        let path = dir.join("held").join(port);
        match std::fs::read(&path) {
            Ok(holder) if Path::new(String::from_utf8_lossy(&holder).trim()) == record => {
                std::fs::remove_file(&path)?;
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

pub struct Places {
    common: PathBuf,
    runs: Arc<dyn PlaceRuns>,
    /// Where the host's ports are held; the default when `None`.
    ports: Option<PathBuf>,
    /// The directory standing for the user's, [`user_scratch`] when
    /// `None`.
    scratch_root: Option<PathBuf>,
    /// Whether a policy names a session's place's release command, and
    /// how that command is built from it.
    release: Option<(ReleaseNamed, ReleaseBuilder)>,
    /// How a preview's containers are ended; none ended when `None`.
    containers: Option<ContainerEnd>,
    /// The repository's worktrees, as git keeps them.
    worktrees: Arc<dyn Worktrees>,
    /// Whether a port of the host is free, as [`port_free`] reads the
    /// host's own: the one reading of the host's listeners a place's ports
    /// are held against.
    free: Arc<dyn Fn(u16) -> bool + Send + Sync>,
    /// The repository's key, [`repository_key`], once made.
    key: std::sync::OnceLock<String>,
}

/// How long who accepts a release's failure waits for that release to end:
/// what its release command started has its grace first.
const ACCEPTING_FOR: Duration = Duration::from_secs(30);

/// The one release of a session's place that is under way: the lock on a
/// file beside its record, which goes with the release.
struct OneRelease {
    path: PathBuf,
    _lock: File,
}

impl Drop for OneRelease {
    fn drop(&mut self) {
        // While the lock is held, so nobody holds a file that is gone but
        // sees it below.
        let _ = std::fs::remove_file(&self.path);
    }
}

impl OneRelease {
    /// That of the place whose lock is the file at `path`; a
    /// [`ReleaseUnderWay`] where another holds it. It waits for none: a
    /// release can take as long as its command does.
    fn take(path: PathBuf) -> Result<OneRelease> {
        use std::os::unix::fs::MetadataExt as _;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        loop {
            let lock =
                File::create(&path).with_context(|| format!("creating {}", path.display()))?;
            match lock.try_lock() {
                Ok(()) => {}
                Err(std::fs::TryLockError::WouldBlock) => return Err(ReleaseUnderWay.into()),
                Err(std::fs::TryLockError::Error(e)) => {
                    return Err(e).with_context(|| format!("locking {}", path.display()))
                }
            }
            // One that ended meanwhile took its file with it: this lock
            // would be of a file that nobody else finds.
            let same = std::fs::metadata(&path)
                .is_ok_and(|now| lock.metadata().is_ok_and(|held| held.ino() == now.ino()));
            if same {
                return Ok(OneRelease { path, _lock: lock });
            }
        }
    }
}

impl Places {
    /// The places of the repository whose common directory is `common`,
    /// made and removed as `worktrees` keeps them, their runs `runs`.
    pub fn new(common: &Path, worktrees: Arc<dyn Worktrees>, runs: Arc<dyn PlaceRuns>) -> Self {
        Places {
            common: common.to_path_buf(),
            worktrees,
            runs,
            ports: None,
            scratch_root: None,
            release: None,
            containers: None,
            free: Arc::new(port_free),
            key: std::sync::OnceLock::new(),
        }
    }

    /// Read whether a port of the host is free with `free`, in place of
    /// the host's own listeners: a unit's table of the ports in use.
    #[cfg(test)]
    pub fn probing_ports(mut self, free: impl Fn(u16) -> bool + Send + Sync + 'static) -> Self {
        self.free = Arc::new(free);
        self
    }

    /// Read whether a policy names a session's place's release command
    /// with `named`, and build it with `builder`.
    pub fn with_release(mut self, named: ReleaseNamed, builder: ReleaseBuilder) -> Self {
        self.release = Some((named, builder));
        self
    }

    /// End a preview's containers with `end` whenever it is let go.
    pub fn with_containers(mut self, end: ContainerEnd) -> Self {
        self.containers = Some(end);
        self
    }

    /// End the containers the preview `name`, as its record `made` holds it,
    /// left, by the place its command was given; nothing where no end was
    /// handed this profile.
    fn end_containers(&self, name: &str, made: &Made) -> Result<()> {
        match &self.containers {
            Some(end) => end(&self.preview_run_place(name, made)?),
            None => Ok(()),
        }
    }

    /// The session's place of `worktree`: its canonical path and its name.
    fn session_name(worktree: &str) -> Result<(PathBuf, String)> {
        let path = std::fs::canonicalize(worktree)
            .with_context(|| format!("finding the worktree {worktree}"))?;
        let name = format!(
            "{SESSION}{}",
            path.to_str()
                .ok_or_else(|| anyhow!("{} is not UTF-8", path.display()))?
        );
        Ok((path, name))
    }

    /// The place a session's record names, as its runs were given it.
    fn session_place(&self, name: &str, made: &Made) -> Result<Place> {
        let mut env = made.ports.clone();
        env.insert(
            "SLUICE_PLACE".to_string(),
            format!(
                "sluice-{}",
                &blob_hash(&self.record(name).to_string_lossy())?[..10]
            ),
        );
        Ok(Place {
            name: name.into(),
            path: made
                .path
                .clone()
                .ok_or_else(|| anyhow!("place {name} names no worktree"))?,
            tmp: made.scratch.clone(),
            env,
        })
    }

    /// A preview as its record holds it: gone, while its command has not
    /// failed, as a candidate's place is ([`Places::folder_gone`]).
    fn preview_place(&self, name: &str, made: &Made) -> Result<PreviewPlace> {
        let path = made
            .path
            .clone()
            .unwrap_or_else(|| self.worktree_path(name));
        Ok(PreviewPlace {
            name: name.into(),
            branch: made.branch.clone().unwrap_or_default(),
            revision: made.revision.clone().unwrap_or_else(|| Rev::new("")),
            gone: made.failed.is_none() && self.folder_gone(&path)?,
            path,
            ports: made.ports.clone(),
            names: made.names.clone(),
            addresses: made.addresses.clone(),
            made: made.last_run.clone().unwrap_or_default(),
            run: made.run.clone().map(RunHandle),
            failed: made.failed.clone(),
            release_failed: made.release_failed.clone(),
            drive: made.drive.clone(),
            id: made.id.clone(),
            up: made.up.clone(),
            lease: made.lease.clone(),
            end: made.end.clone(),
            releasing: false,
        })
    }

    /// The place a preview's command runs in, as its record names it.
    fn preview_run_place(&self, name: &str, made: &Made) -> Result<Place> {
        let mut env = made.ports.clone();
        env.extend(made.names.clone());
        env.insert(
            "SLUICE_PLACE".to_string(),
            format!(
                "sluice-{}",
                &blob_hash(&self.record(name).to_string_lossy())?[..10]
            ),
        );
        if let Some(b) = &made.branch {
            env.insert("SLUICE_BRANCH".into(), b.clone());
        }
        if let Some(r) = &made.revision {
            env.insert("SLUICE_REVISION".into(), r.to_string());
        }
        // Inherited by all that its command starts, and by nothing of
        // another preview's, one of the same revision among them.
        if let Some(id) = &made.id {
            env.insert(crate::runs::left::MARK.into(), id.clone());
        }
        Ok(Place {
            name: name.into(),
            path: made
                .path
                .clone()
                .unwrap_or_else(|| self.worktree_path(name)),
            tmp: made.scratch.clone(),
            env,
        })
    }

    /// Every record in `.previews/`, by name.
    fn preview_records(&self) -> Result<Vec<(String, Made)>> {
        previews_under(&self.root())
    }

    /// A name for each of `ports` of a preview of `rev` on `branch`, none
    /// the same as another preview's.
    fn preview_names(
        &self,
        ports: &Ports,
        rev: &Rev,
        branch: &str,
    ) -> Result<BTreeMap<String, String>> {
        let taken: std::collections::BTreeSet<String> = self
            .preview_records()?
            .into_iter()
            .filter(|(_, m)| m.revision.as_ref() != Some(rev))
            .flat_map(|(_, m)| m.names.into_values())
            .collect();
        let repository = repository(&self.common);
        let make = |len: usize| -> Result<BTreeMap<String, String>> {
            let short = &rev.as_str()[..rev.as_str().len().min(len)];
            let mut names = BTreeMap::new();
            for p in &ports.names {
                let whole = format!("{p}\0{}\0{branch}\0{repository}", rev.as_str());
                let hash = &blob_hash(&whole)?[..6];
                names.insert(name_env(p), label(p, short, branch, &repository, hash));
            }
            Ok(names)
        };
        let names = make(7)?;
        if names.values().any(|n| taken.contains(n)) {
            return make(12);
        }
        Ok(names)
    }

    /// The checkout of the place `name`, its run's directory and what
    /// [`Places::let_go`] lets go, removed with nothing run.
    fn freed(&self, name: &str, made: Option<&Made>) -> Result<()> {
        self.runs.discard(name)?;
        if let Some(made) = made.filter(|m| m.kind != Kind::Session) {
            match made.method.as_str() {
                METHOD => self.remove_worktree(&self.worktree_path(name))?,
                other => {
                    bail!("place {name} was made by {other:?}, which this sluice cannot remove")
                }
            }
        }
        // A session's worktree stays
        // (`a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never`).
        self.let_go(name, made)
    }

    /// Let go of what a place held beyond its checkout: the scratch
    /// directory its record `made` names, the ports it names and its
    /// record. With no record, no scratch is removed: one no record names
    /// is [`Checkout::remove_unnamed_scratch`]'s.
    fn let_go(&self, name: &str, made: Option<&Made>) -> Result<()> {
        if let Some(made) = made {
            remove_scratch(name, &made.scratch)?;
        }
        if let Some(made) = made.filter(|m| !m.ports.is_empty()) {
            free_ports(&self.ports()?, &made.ports, &self.record(name))?;
        }
        // A session's record is removed under the lock `ran` writes it
        // under.
        let _lock = match crate::runs::is_session(name) {
            true => Some(self.lock_records()?),
            false => None,
        };
        if let Some(made) = made {
            self.keep_ended(made)?;
        }
        match std::fs::remove_file(self.record(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    /// Keep on the place `name`'s record, while it is there, that its
    /// release failed with `e`: one more try, held once `stop` says so of
    /// its tries, and held still once held.
    fn keep_failure(&self, name: &str, e: &anyhow::Error, stop: impl Fn(u32) -> bool) {
        let kept = (|| -> Result<()> {
            let _lock = self.lock_records()?;
            let Some(mut made) = self.read_record(name)? else {
                return Ok(());
            };
            let before = made.release_failed.take();
            let tries = before.as_ref().map_or(0, |f| f.tries) + 1;
            made.release_failed = Some(ReleaseFailure {
                failed: format!("{e:#}"),
                tries,
                at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                stopped: before.is_some_and(|f| f.stopped) || stop(tries),
            });
            self.write_record(name, &made)
        })();
        if let Err(k) = kept {
            tracing::warn!(
                sluice.place = name,
                "keeping a failed release on its place failed: {k:#}"
            );
        }
    }

    /// Hold the one release of the session's place `name`
    /// ([`OneRelease::take`]).
    fn one_release(&self, name: &str) -> Result<OneRelease> {
        OneRelease::take(self.record(name).with_extension("lock"))
    }

    /// [`Places::one_release`], where `name` is a session's place that has a
    /// record.
    fn one_release_held(&self, name: &str) -> Result<Option<OneRelease>> {
        match crate::runs::is_session(name) && self.read_record(name)?.is_some() {
            true => self.one_release(name).map(Some),
            false => Ok(None),
        }
    }

    /// [`Places::one_release_held`] for who accepts the failure of the release
    /// of `name`: one that is under way in this process has its release command
    /// ended, and its end is waited for [`ACCEPTING_FOR`] at most, so a command
    /// that hangs keeps no worktree. Any other is a [`ReleaseUnderWay`].
    fn one_release_accepting(&self, name: &str) -> Result<Option<OneRelease>> {
        let mut until = None;
        loop {
            let held = self.one_release_held(name);
            if !held.as_ref().is_err_and(sluice_seams::release_under_way) {
                return held;
            }
            if until.is_none() && !self.runs.accept_release(name) {
                return held;
            }
            let now = Instant::now();
            if now >= *until.get_or_insert(now + ACCEPTING_FOR) {
                return held;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Whether a release of the session's place `name`, under `policy` where
    /// it has one, has anything to free or to run: a release that has not
    /// writes nothing, no lock among it
    /// (`a-worktrees-release-that-frees-nothing-writes-nothing-and-starts-no-host-process@654dbdd80fb0`).
    fn releases(&self, name: &str, policy: Option<&ReleasePolicy>) -> Result<bool> {
        let runs = self.runs.release_dir(name);
        if self.read_record(name)?.is_some() || runs.parent().is_some_and(Path::is_dir) {
            return Ok(true);
        }
        Ok(match policy {
            Some(p) => self.unheld(name, p)?.is_some(),
            None => false,
        })
    }

    /// The folder of `name`, a session's place with no record, where `policy`
    /// names a release command and the folder is a worktree of the
    /// repository.
    fn unheld(&self, name: &str, policy: &ReleasePolicy) -> Result<Option<PathBuf>> {
        if !self.names_release(&policy.tests)? {
            return Ok(None);
        }
        let Some(folder) = name.strip_prefix(SESSION) else {
            return Ok(None);
        };
        let Ok((path, _)) = Places::session_name(folder) else {
            return Ok(None);
        };
        Ok(self.worktrees.listed(&path)?.then_some(path))
    }

    /// [`Checkout::free`] of `name`, whose one release this is.
    fn free_whole(&self, name: &str) -> Result<()> {
        let made = self.read_record(name)?;
        // Everything started in it ends, and nothing runs in its name: no
        // release command. A preview's containers end once its run has,
        // while it holds its ports; one left keeps the preview whole, its
        // run's directory with it. A process that sluice cannot end is said,
        // and keeps nothing.
        if let Some(made) = made.as_ref().filter(|m| m.kind == Kind::Preview) {
            if let Err(e) = self
                .runs
                .end_keeping(name)
                .and_then(|()| self.end_containers(name, made))
            {
                self.keep_failure(name, &e, |_| true);
                self.note_end(name, None)?;
                return Err(e);
            }
        }
        let done = self.freed(name, made.as_ref());
        if let (Err(e), true) = (&done, name.starts_with(PREVIEW)) {
            self.keep_failure(name, e, |tries| tries > sluice_core::step::RELEASE_RETRIES);
        }
        done
    }

    /// Release the session's place `name`, held as its record `made` says:
    /// every run in it ended, the release command run once, as `policy`
    /// states it or, given none, as its last run carried it, then its
    /// scratch, ports and record let go. A release that fails keeps the
    /// place, held (`a-failed-release-holds-its-place-and-never-its-branch`).
    fn release_held(
        &self,
        name: &str,
        made: &Made,
        policy: Option<&ReleasePolicy>,
    ) -> Result<Released> {
        if made.kind != Kind::Session {
            bail!("place {name} is a candidate's, not a session's");
        }
        let released = (|| {
            // The policy's release command, built now, under the executor
            // its runs had; the last run's only when no policy is given.
            let (with, released) = match policy {
                None => (ReleaseWith::LastRun, Released::LastRun),
                Some(p) => {
                    let place = self.session_place(name, made)?;
                    let request = self.build_release(&place, p, name)?;
                    (ReleaseWith::Fresh(request), Released::Policy)
                }
            };
            self.runs.remove_all_with(name, with)?;
            self.let_go(name, Some(made))?;
            Ok(released)
        })();
        // Held at once: no round releases a session's place
        // (`a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never`).
        // One whose failure was accepted is freed by who accepted it.
        if let Some(e) = released
            .as_ref()
            .err()
            .filter(|e| !sluice_seams::release_accepted(e))
        {
            self.keep_failure(name, e, |_| true);
        }
        released
    }

    /// Release `name`, a session's place with no record, under `policy`,
    /// where its folder is a worktree of the repository: by the path a held
    /// place's release takes, with a record and a scratch of the release's
    /// own, the policy's branch on it and no ports, so the scratch is named
    /// while it exists and the release is given the `SLUICE_PLACE` a run
    /// there is. Both are let go once the release ends, whether it passed or
    /// failed, so nothing is kept for the worktree and a release asked again
    /// runs again. A policy that names no release command, a folder that has
    /// gone and one that is no worktree of the repository, another
    /// repository's among them, have nothing to release, and the release
    /// reads only: no record, lock, scratch or folder is made for it
    /// (`a-worktrees-release-that-frees-nothing-writes-nothing-and-starts-no-host-process`).
    fn release_unheld(&self, name: &str, policy: &ReleasePolicy) -> Result<Released> {
        let Some(path) = self.unheld(name, policy)? else {
            return Ok(Released::Nothing);
        };
        let made = {
            let lock = self.lock_records()?;
            if let Some(made) = self.read_record(name)? {
                // Adopted meanwhile: held now, and released as held.
                drop(lock);
                return self.release_held(name, &made, Some(policy));
            }
            let made = Made {
                branch: Some(policy.branch.clone()),
                path: Some(path),
                ..Made::new(Kind::Session, "session", self.new_scratch(name)?)
            };
            self.write_record(name, &made)?;
            made
        };
        let released = (|| {
            self.make_scratch(&made.scratch.clone())?;
            let place = self.session_place(name, &made)?;
            let Some(request) = self.build_release(&place, policy, name)? else {
                return Ok(Released::Nothing);
            };
            self.runs
                .remove_all_with(name, ReleaseWith::Fresh(Some(request)))?;
            Ok(Released::Policy)
        })();
        // Nothing kept for it, passed or failed; a failed release's run is
        // no hold either.
        if released.is_err() {
            if let Err(e) = self.runs.discard_all(name) {
                tracing::warn!(
                    sluice.place = name,
                    "removing a failed release's run failed: {e:#}"
                );
            }
        }
        let freed = self.let_go(name, Some(&made));
        match (released, freed) {
            (Err(e), Err(f)) => {
                tracing::warn!(
                    sluice.place = name,
                    "letting go of a failed release's record failed: {f:#}"
                );
                Err(e)
            }
            (released, freed) => freed.and(released),
        }
    }

    /// Whether `tests` name a release command, read by the check seam's
    /// binding with nothing made.
    fn names_release(&self, tests: &Settings) -> Result<bool> {
        let (named, _) = self
            .release
            .as_ref()
            .ok_or_else(|| anyhow!("no release command builder is bound"))?;
        named(tests)
    }

    /// The release of `place`, the session's place `name`, as `policy`
    /// states it, built by the check seam's builder; `None` where the
    /// policy names no release command.
    fn build_release(
        &self,
        place: &Place,
        policy: &ReleasePolicy,
        name: &str,
    ) -> Result<Option<Request>> {
        let (_, build) = self
            .release
            .as_ref()
            .ok_or_else(|| anyhow!("no release command builder is bound"))?;
        build(
            place,
            &policy.tests,
            &policy.limits,
            &self.runs.release_dir(name),
        )
    }

    /// Whether the folder `path` of a place sluice made, a candidate's or a
    /// preview's, is gone: no directory, or one git no longer lists as a
    /// worktree, whatever is left in it.
    fn folder_gone(&self, path: &Path) -> Result<bool> {
        Ok(!path.is_dir() || !self.worktrees.listed(path)?)
    }

    /// Hold ports in `dir` rather than the host's own.
    #[cfg(test)]
    pub fn with_ports(mut self, dir: PathBuf) -> Self {
        self.ports = Some(dir);
        self
    }

    fn ports(&self) -> Result<PathBuf> {
        match &self.ports {
            Some(d) => Ok(d.clone()),
            None => ports_dir(),
        }
    }

    /// Keep the scratch of checkouts under `dir`, standing for the user's
    /// own directory, rather than under [`user_scratch`].
    pub fn with_scratch_root(mut self, dir: PathBuf) -> Self {
        self.scratch_root = Some(dir);
        self
    }

    /// The user's own directory, or the one standing for it.
    fn user_dir(&self) -> Result<PathBuf> {
        match &self.scratch_root {
            Some(d) => Ok(d.clone()),
            None => user_scratch(),
        }
    }

    /// The repository's directory under the user's.
    fn repository_dir(&self) -> Result<PathBuf> {
        let key = self.key.get_or_init(|| repository_key(&self.common));
        Ok(self.user_dir()?.join(key))
    }

    fn root(&self) -> PathBuf {
        self.common.join("sluice")
    }

    /// The repository's lock over its session places' records, beside
    /// them in its git directory, which every check that releases a place
    /// may write: held across keeping a result and across a release's
    /// removal.
    fn lock_records(&self) -> Result<File> {
        let root = self.root();
        std::fs::create_dir_all(&root).with_context(|| format!("creating {}", root.display()))?;
        let lock = File::create(root.join(".places.lock"))?;
        lock.lock()?;
        Ok(lock)
    }

    fn record(&self, name: &str) -> PathBuf {
        self.root()
            .join(places_dir(name))
            .join(format!("{}.json", flat_name(name)))
    }

    /// A `git-worktree` place's checkout.
    fn worktree_path(&self, name: &str) -> PathBuf {
        self.root().join(places_dir(name)).join(dir_name(name))
    }

    /// Where a place made now keeps its scratch, which its record names
    /// before the directory is made: the repository's directory under the
    /// user's, then [`scratch_name`].
    fn new_scratch(&self, name: &str) -> Result<PathBuf> {
        Ok(self.repository_dir()?.join(scratch_name(name)))
    }

    /// Make the scratch `path` its record names. Under the user's directory,
    /// that directory and each under it above the scratch, the repository's,
    /// are made the user's own first, or refused.
    fn make_scratch(&self, path: &Path) -> Result<()> {
        self.make_parents(path)?;
        std::fs::create_dir_all(path).with_context(|| format!("creating {}", path.display()))
    }

    /// The directories above the scratch `path`: under the user's
    /// directory, that directory and each under it, made the user's own,
    /// or refused; none for a scratch elsewhere.
    fn make_parents(&self, path: &Path) -> Result<()> {
        let user = self.user_dir()?;
        if let Some(parent) = path.parent().filter(|p| p.starts_with(&user)) {
            let mut dir = user.clone();
            make_own(&dir)?;
            for part in parent
                .strip_prefix(&user)
                .expect("under the user's directory")
            {
                dir.push(part);
                make_own(&dir)?;
            }
        }
        Ok(())
    }

    /// Every directory in the repository's directory under the user's as it
    /// is now, what [`Places::remove_unnamed`] may remove. The user's
    /// directory is read before anything under it is listed, and where it is
    /// not the user's own, closed to everyone else, it is warned of in the
    /// words its making refuses it in and nothing under it is listed. The
    /// user's directory itself is never listed, so no other repository's
    /// scratch is weighed.
    fn list_scratch(&self) -> Result<Vec<PathBuf>> {
        let mut out = Vec::new();
        let user = self.user_dir()?;
        match std::fs::symlink_metadata(&user) {
            Ok(meta) => match is_own(&user, &meta) {
                Ok(()) => list_dirs(&self.repository_dir()?, &mut out)?,
                Err(e) => tracing::warn!("{e:#}; nothing under it is removed"),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e).with_context(|| format!("reading {}", user.display())),
        }
        Ok(out)
    }

    /// What every record under `.places/` or `.previews/` names of the
    /// repository's directory under the user's: its `scratch`. A record that
    /// exists and cannot be read, one that names no scratch among them,
    /// names its scratch still: it is warned of with the reader's words, and
    /// the place its file name reads back as keeps its scratch, or, for a
    /// file name cut short, every scratch directory is kept.
    fn named_scratch(&self) -> Result<Named> {
        let mut named = Named::default();
        for dir in [".places", ".previews"] {
            let dir = self.root().join(dir);
            let entries = match std::fs::read_dir(&dir) {
                Ok(e) => e,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e).with_context(|| format!("listing {}", dir.display())),
            };
            for e in entries {
                let path = e?.path();
                let Some(stem) = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .and_then(|n| n.strip_suffix(".json"))
                else {
                    continue;
                };
                let read = match std::fs::read(&path) {
                    // Released meanwhile.
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    read => read
                        .map_err(anyhow::Error::from)
                        .and_then(|b| Ok(serde_json::from_slice::<Made>(&b)?)),
                };
                let made = match read {
                    Ok(made) => made,
                    Err(e) => {
                        tracing::warn!(
                            "reading {}, whose checkout's scratch is kept: {e:#}",
                            path.display()
                        );
                        match read_name(stem) {
                            Some(name) => {
                                named.dirs.insert(OsString::from(scratch_name(&name)));
                            }
                            None => named.short = true,
                        }
                        continue;
                    }
                };
                named
                    .dirs
                    .extend(made.scratch.file_name().map(|n| n.to_os_string()));
            }
        }
        Ok(named)
    }

    /// Remove each of `listed`, the directories as [`Places::list_scratch`]
    /// found them, that no record names now, and return those removed.
    /// Records are read after the listing, and a place's record names its
    /// scratch before the directory is made, so a listed directory's record,
    /// if it has one, is read, and a directory made since is in no listing:
    /// no lock is held against a place being made. While a record that
    /// cannot be read cannot be named, no scratch directory is removed. One
    /// that cannot be removed is warned of and the rest go on.
    fn remove_unnamed(&self, listed: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
        let named = self.named_scratch()?;
        let mut removed = Vec::new();
        for dir in listed {
            let Some(own) = dir.file_name().map(|n| n.to_os_string()) else {
                continue;
            };
            if named.keeps(&own) {
                continue;
            }
            // Removed meanwhile, by its place's release.
            if std::fs::symlink_metadata(&dir).is_err() {
                continue;
            }
            match remove_tree(&dir) {
                Ok(()) => removed.push(dir),
                Err(e) => {
                    tracing::warn!("removing {}, which no checkout names: {e:#}", dir.display())
                }
            }
        }
        Ok(removed)
    }

    fn read_record(&self, name: &str) -> Result<Option<Made>> {
        match std::fs::read(self.record(name)) {
            Ok(b) => Ok(Some(serde_json::from_slice(&b)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn write_record(&self, name: &str, made: &Made) -> Result<()> {
        write_made(&self.record(name), made)
    }

    /// Keeps the record `made` of a preview that is let go, where its end is
    /// noted, until the store holds that end.
    fn keep_ended(&self, made: &Made) -> Result<()> {
        match (&made.id, &made.end) {
            (Some(id), Some(_)) => write_made(&self.ended_record(id), made),
            _ => Ok(()),
        }
    }

    /// The record of the ended preview of the id `id`.
    fn ended_record(&self, id: &str) -> PathBuf {
        let folder = ended_dir(&self.root());
        folder.join(format!("{}.json", flat_name(id)))
    }

    /// The place `name`, where its record names a checkout this host made
    /// that git lists, unlocked, holding exactly `rev`: the proof a step
    /// that stopped before its run started made it. Its scratch is made
    /// again where the system emptied it. `None` otherwise.
    fn made_at(&self, name: &str, rev: &Rev) -> Result<Option<Place>> {
        let Some(made) = self.read_record(name)?.filter(|m| m.kind == Kind::Made) else {
            return Ok(None);
        };
        let Some(path) = made.path.clone().filter(|p| p.is_dir()) else {
            return Ok(None);
        };
        let Some(listed) = self.worktrees.entry(&path)? else {
            return Ok(None);
        };
        if listed.locked.is_some() || listed.head.as_ref() != Some(rev) {
            return Ok(None);
        }
        // Holding nothing beyond its revision, as git made it: nothing ran
        // in it.
        if !self.worktrees.clean(&path)? {
            return Ok(None);
        }
        let tmp = made.scratch.clone();
        if !tmp.exists() {
            self.make_scratch(&tmp)?;
        }
        let record = self.record(name);
        let mut env = BTreeMap::from([(
            "SLUICE_PLACE".to_string(),
            format!("sluice-{}", &blob_hash(&record.to_string_lossy())?[..10]),
        )]);
        env.extend(made.ports.clone());
        Ok(Some(Place {
            name: name.into(),
            path,
            tmp,
            env,
        }))
    }

    fn make_worktree(&self, name: &str, rev: &Rev) -> Result<PathBuf> {
        let path = self.worktree_path(name);
        self.worktrees.add(&path, rev)?;
        Ok(path)
    }

    /// The checkout cache is gone, and so are the caches an earlier
    /// sluice saved, under a dotted name no branch's records can take. A
    /// directory another process is removing at once, or one that cannot
    /// be removed, leaves the place to be made all the same.
    fn remove_saved_caches(&self) {
        let saved = self.root().join(".caches");
        if let Err(e) = std::fs::remove_dir_all(&saved) {
            if e.kind() != std::io::ErrorKind::NotFound && saved.exists() {
                tracing::warn!(
                    "removing the caches an earlier sluice saved, {}: {e}",
                    saved.display()
                );
            }
        }
    }

    /// Remove the folder `path` of a place sluice made, a candidate's or a
    /// preview's, which is all it is ever given. A folder git lists goes by
    /// `git worktree remove --force`, whether or not it is still there. One
    /// git no longer lists, as git leaves a folder whose removal it stopped
    /// part way and then refuses, goes by sluice's own removal
    /// ([`remove_tree`]); nothing where it is not there either.
    fn remove_worktree(&self, path: &Path) -> Result<()> {
        if !self.worktrees.listed(path)? {
            return remove_tree(path).with_context(|| {
                format!(
                    "removing what is left of {}, which git no longer lists as a worktree",
                    path.display()
                )
            });
        }
        // `git worktree add` locks the checkout `initializing` until it
        // is done, and an add stopped part way leaves the lock, which
        // every removal refuses. A checkout sluice made, locked so, is
        // unlocked, removed and pruned; one locked for any other reason
        // is a hold sluice keeps, and its release fails naming the lock
        // and git's words.
        let locked = self.worktrees.entry(path)?.and_then(|l| l.locked);
        if locked.as_deref() == Some(INITIALIZING) {
            self.worktrees.unlock(path)?;
        }
        if let Err(said) = self.worktrees.remove(path)? {
            match locked.filter(|l| l != INITIALIZING) {
                Some(why) => bail!(
                    "{} is locked ({}), a hold sluice keeps: git worktree remove: {said}",
                    path.display(),
                    match why.is_empty() {
                        true => "no reason given".to_string(),
                        false => format!("reason: {why}"),
                    }
                ),
                None => bail!("git worktree remove {}: {said}", path.display()),
            }
        }
        if locked.is_some() {
            self.worktrees.prune()?;
        }
        Ok(())
    }
}

/// Remove the scratch directory `tmp` of the place `name` by
/// [`remove_tree`], a failure naming the scratch and, within it, the path
/// that refused it; nothing where it is not there.
fn remove_scratch(name: &str, tmp: &Path) -> Result<()> {
    remove_tree(tmp)
        .with_context(|| format!("removing the scratch directory {} of {name}", tmp.display()))
}

/// Remove `path` and all it holds, what is left of a folder git no longer
/// lists or a place's scratch, walked without following links: each
/// directory its owner cannot write, read or search is made so first, since
/// a check can leave a tree read-only (a copy out of the Nix store, a module
/// cache, bun's install cache) and git's removal and `remove_dir_all` both
/// fail on it; then each entry is removed, and the folder. A failure names
/// the entry and what refused it. Nothing where `path`, or an entry of it,
/// is not there.
fn remove_tree(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    let gone = |e: &std::io::Error| e.kind() == std::io::ErrorKind::NotFound;
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if gone(&e) => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    if !meta.is_dir() {
        return match std::fs::remove_file(path) {
            Err(e) if !gone(&e) => Err(e).with_context(|| format!("removing {}", path.display())),
            _ => Ok(()),
        };
    }
    let mode = meta.permissions().mode();
    if mode & 0o700 != 0o700 {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode | 0o700))
            .with_context(|| format!("making {} its owner's to write", path.display()))?;
    }
    let entries = match std::fs::read_dir(path) {
        Ok(e) => e,
        Err(e) if gone(&e) => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("listing {}", path.display())),
    };
    for entry in entries {
        let entry = entry.with_context(|| format!("listing {}", path.display()))?;
        remove_tree(&entry.path())?;
    }
    match std::fs::remove_dir(path) {
        Err(e) if !gone(&e) => Err(e).with_context(|| format!("removing {}", path.display())),
        _ => Ok(()),
    }
}

/// What `git worktree list --porcelain -z` says of one worktree: the
/// revision it holds, and the reason git keeps it locked, empty for a lock
/// given none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub head: Option<Rev>,
    pub locked: Option<String>,
}

/// The names of a preview begin so.
pub const PREVIEW: &str = "preview/";

/// Where a place's record and checkout are kept: a preview's apart, in
/// `.previews/`, which a sluice that predates previews never reads.
/// What a place's record says made it.
const METHOD: &str = "git-worktree";

/// The reason `git worktree add` locks a checkout with until it is done.
const INITIALIZING: &str = "initializing";

/// `[checkout] method`: a policy names none, and one that names any, the
/// one there is among them, is refused with the reason.
fn one_method(checkout: &Settings) -> Result<()> {
    match checkout.get("method") {
        None => Ok(()),
        Some(Setting::Text(m)) => bail!(
            "[checkout] method = {m:?}: a place is a git worktree, and [checkout] names no method (ADR 0013)"
        ),
        Some(_) => bail!("[checkout] method must be a string"),
    }
}

fn places_dir(name: &str) -> &'static str {
    if name.starts_with(PREVIEW) {
        ".previews"
    } else {
        ".places"
    }
}

/// Writes `made` to `path`, whole or not at all.
fn write_made(path: &Path, made: &Made) -> Result<()> {
    std::fs::create_dir_all(path.parent().expect("a record has a directory"))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(made)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Where the records of the previews that ended wait for the store to hold
/// their ends, under `root`, a repository's `sluice` folder.
fn ended_dir(root: &Path) -> PathBuf {
    root.join(".previews/ended")
}

/// Every record in `.previews/` under `root`, a repository's `sluice`
/// folder, by name.
fn previews_under(root: &Path) -> Result<Vec<(String, Made)>> {
    previews_in(&root.join(".previews"))
}

/// Every preview's record in the folder `dir`, by name.
fn previews_in(dir: &Path) -> Result<Vec<(String, Made)>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e).with_context(|| format!("listing {}", dir.display())),
    };
    let mut out = Vec::new();
    for e in entries {
        let path = e?.path();
        if path.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let made: Made = match std::fs::read(&path) {
            Ok(b) => {
                serde_json::from_slice(&b).with_context(|| format!("reading {}", path.display()))?
            }
            // Released meanwhile.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        if made.kind != Kind::Preview {
            continue;
        }
        let Some(rev) = &made.revision else { continue };
        let name = format!("{PREVIEW}{}", &rev.as_str()[..rev.as_str().len().min(12)]);
        out.push((name, made));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// Whether a preview that this host made for the cloud's ask `asked` stands
/// in the repository whose common directory is `common`, or ended there with
/// its end still to be written: one of its records
/// holds the ask's id and a lease, which a caller's preview has none of and
/// one whose command failed keeps none of. Read from the records alone, with
/// the repository bound to nothing and no process started.
pub(crate) fn stands_for_ask(common: &Path, asked: &str) -> Result<bool> {
    let root = common.join("sluice");
    let made = previews_under(&root)?;
    let ended = previews_in(&ended_dir(&root))?;
    Ok(made
        .iter()
        .chain(&ended)
        .any(|(_, m)| m.id.as_deref() == Some(asked) && m.lease.is_some()))
}

/// The record of a preview made for the cloud's ask `asked` in the
/// repository whose common directory is `common`, as a test of what reads
/// it needs one.
#[cfg(test)]
pub(crate) fn record_for_ask(common: &Path, asked: &str, lease: &str) {
    let dir = common.join("sluice/.previews");
    std::fs::create_dir_all(&dir).unwrap();
    let made = Made {
        revision: Some(Rev::new("9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d")),
        id: Some(asked.into()),
        lease: Some(lease.into()),
        ..Made::new(Kind::Preview, METHOD, PathBuf::from("/nowhere"))
    };
    let bytes = serde_json::to_vec(&made).unwrap();
    std::fs::write(dir.join("preview%2F9e8d7c6b5a4f.json"), bytes).unwrap();
}

impl Checkout for Places {
    fn materialize(&self, name: &str, rev: &Rev, checkout: &Settings) -> Result<Place> {
        one_method(checkout)?;
        let ports = Ports::read(checkout)?;
        self.remove_saved_caches();
        // A checkout this host made at `rev`, by a step that stopped before
        // its run started, is the place.
        if let Some(place) = self.made_at(name, rev)? {
            return Ok(place);
        }
        // A place of this name left by a step that stopped part way.
        if self.read_record(name)?.is_some() {
            self.release(name)?;
        }
        let record = self.record(name);
        let mut made = Made::new(Kind::Made, METHOD, self.new_scratch(name)?);
        self.write_record(name, &made)?;
        let mut env = BTreeMap::from([(
            "SLUICE_PLACE".to_string(),
            format!("sluice-{}", &blob_hash(&record.to_string_lossy())?[..10]),
        )]);
        if let Some(ports) = &ports {
            made.ports = hold_ports(&self.ports()?, ports, &record, &*self.free)?;
            self.write_record(name, &made)?;
            env.extend(made.ports.clone());
        }
        let tmp = made.scratch.clone();
        remove_scratch(name, &tmp)?;
        self.make_scratch(&tmp)?;
        let path = self.make_worktree(name, rev)?;
        made.path = Some(path.clone());
        self.write_record(name, &made)?;
        Ok(Place {
            name: name.into(),
            path,
            tmp,
            env,
        })
    }

    /// Every candidate's place recorded under `.places/`, its name read
    /// back from its record's file name.
    fn made(&self) -> Result<Vec<String>> {
        let dir = self.root().join(".places");
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e).with_context(|| format!("listing {}", dir.display())),
        };
        let mut out = Vec::new();
        for e in entries {
            let path = e?.path();
            let Some(stem) = path
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_suffix(".json"))
            else {
                continue;
            };
            let Some(name) = read_name(stem) else {
                continue;
            };
            let made: Made = match std::fs::read(&path) {
                Ok(b) => serde_json::from_slice(&b)
                    .with_context(|| format!("reading {}", path.display()))?,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            };
            if made.kind != Kind::Made {
                continue;
            }
            out.push(name);
        }
        out.sort();
        Ok(out)
    }

    fn release(&self, name: &str) -> Result<()> {
        self.release_ran(name).map(|_| ())
    }

    /// A session's place and a preview are ended by their own releases, which
    /// no round makes under its branch's lock.
    fn ended_within(&self, name: &str, within: Duration) -> Result<bool> {
        if crate::runs::is_session(name) || name.starts_with(PREVIEW) {
            return Ok(true);
        }
        self.runs.ended_within(name, within)
    }

    fn ending(&self) -> Result<Vec<String>> {
        Ok(self.runs.ending())
    }

    fn release_ran(&self, name: &str) -> Result<bool> {
        if crate::runs::is_session(name) {
            self.release_session(name, None)?;
            return Ok(true);
        }
        if name.starts_with(PREVIEW) {
            self.release_preview(name, PreviewEnd::Released, 0)?;
            return Ok(true);
        }
        // Everything started in it ends first, its release command
        // included (`a-release-ends-everything-started-in-its-place`).
        let ran = self.runs.remove_ran(name)?;
        let made = self.read_record(name)?;
        if let Some(made) = made.as_ref().filter(|m| m.kind == Kind::Made) {
            match made.method.as_str() {
                METHOD => self.remove_worktree(&self.worktree_path(name))?,
                other => {
                    bail!("place {name} was made by {other:?}, which this sluice cannot remove")
                }
            }
        }
        self.let_go(name, made.as_ref())?;
        Ok(ran)
    }

    fn path(&self, name: &str) -> Result<Option<PathBuf>> {
        Ok(self.read_record(name)?.and_then(|made| made.path))
    }

    fn gone(&self, name: &str) -> Result<bool> {
        let Some(made) = self.read_record(name)? else {
            return Ok(false);
        };
        let Some(path) = made.path.as_deref() else {
            return Ok(false);
        };
        match made.kind {
            // A session's worktree is no place sluice made, and
            // is gone only once it is no directory.
            Kind::Session => Ok(!path.is_dir()),
            Kind::Made | Kind::Preview => self.folder_gone(path),
        }
    }

    fn free(&self, name: &str) -> Result<()> {
        let _one = self.one_release_accepting(name)?;
        self.free_whole(name)
    }

    fn release_gone(&self, name: &str) -> Result<GoneRelease> {
        let _one = self.one_release_held(name)?;
        // Noted before it starts, so it never starts twice; it runs in
        // the scratch the record names.
        let start = {
            let _lock = self.lock_records()?;
            match self.read_record(name)? {
                Some(mut made) if made.gone_release.is_none() => {
                    made.gone_release =
                        Some(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
                    self.write_record(name, &made)?;
                    Some(made.scratch.clone())
                }
                _ => None,
            }
        };
        let mut gone = GoneRelease::default();
        if let Some(tmp) = start {
            self.make_scratch(&tmp)?;
            match self.runs.release_gone(name, &tmp) {
                Ok(ran) => gone.ran = ran,
                Err(e) => {
                    gone.ran = true;
                    gone.failed = Some(format!("{e:#}"));
                }
            }
        }
        self.free_whole(name)?;
        Ok(gone)
    }

    fn remove_unnamed_scratch(&self) -> Result<Vec<PathBuf>> {
        let listed = self.list_scratch()?;
        // Nothing in either scratch root to name, and no record read.
        if listed.is_empty() {
            return Ok(Vec::new());
        }
        self.remove_unnamed(listed)
    }

    fn adopted(&self, worktree: &str) -> Result<Option<Adopted>> {
        let Ok((_, name)) = Places::session_name(worktree) else {
            return Ok(None);
        };
        Ok(match self.read_record(&name)? {
            Some(made) if made.kind == Kind::Session => Some(Adopted {
                branch: made.branch.unwrap_or_default(),
                name,
            }),
            _ => None,
        })
    }

    fn release_session(&self, name: &str, policy: Option<&ReleasePolicy>) -> Result<Released> {
        // The release command carries the mark of the runs it follows, so
        // another release would end it part way. What stands is read once
        // the release is this one's.
        let _one = match crate::runs::is_session(name) && self.releases(name, policy)? {
            true => Some(self.one_release(name)?),
            false => None,
        };
        let Some(made) = self.read_record(name)? else {
            // A stop part way may have left its runs: end them all the same.
            if crate::runs::is_session(name) {
                self.runs.remove_all_with(name, ReleaseWith::Fresh(None))?;
            }
            // A worktree sluice holds nothing for is released by the
            // policy's release command all the same.
            return match policy {
                Some(p) => self.release_unheld(name, p),
                None => Ok(Released::Nothing),
            };
        };
        self.release_held(name, &made, policy)
    }

    fn session_places(&self) -> Result<Vec<SessionPlace>> {
        let dir = self.root().join(".places");
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e).with_context(|| format!("listing {}", dir.display())),
        };
        let mut out = Vec::new();
        for e in entries {
            let path = e?.path();
            if path.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            let made: Made = match std::fs::read(&path) {
                Ok(b) => serde_json::from_slice(&b)
                    .with_context(|| format!("reading {}", path.display()))?,
                // Released meanwhile.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            };
            if made.kind != Kind::Session {
                continue;
            }
            let Some(worktree) = made.path.clone() else {
                continue;
            };
            let name = format!(
                "{SESSION}{}",
                worktree
                    .to_str()
                    .ok_or_else(|| anyhow!("{} is not UTF-8", worktree.display()))?
            );
            // A worktree that no longer exists is no session's.
            let gone = !worktree.is_dir();
            out.push(SessionPlace {
                name,
                gone,
                worktree,
                branch: made.branch.unwrap_or_default(),
                ports: made.ports,
                last_run: made.last_run,
                last_result: made.last_result,
                release_failed: made.release_failed,
                base_check: made.base_check,
            });
        }
        out.sort_by(|a, b| a.worktree.cmp(&b.worktree));
        Ok(out)
    }

    fn ran(&self, name: &str, last: &LastResult) -> Result<()> {
        // Under the lock `let_go` removes a session's record under, so a
        // release between the read and the write never writes a released
        // place's record again, freed ports and all.
        let _lock = self.lock_records()?;
        let mut made = match self.read_record(name)? {
            Some(m) if m.kind == Kind::Session => m,
            // Released meanwhile: there is no place to keep it on.
            None => return Ok(()),
            Some(_) => bail!("place {name} is no session's"),
        };
        made.last_result = Some(last.clone());
        self.write_record(name, &made)
    }

    fn checked(&self, name: &str, check: Option<&BaseCheck>) -> Result<()> {
        // Under the lock `let_go` removes a session's record under, as
        // `ran` writes.
        let _lock = self.lock_records()?;
        let mut made = match self.read_record(name)? {
            Some(m) if m.kind == Kind::Session => m,
            None => return Ok(()),
            Some(_) => bail!("place {name} is no session's"),
        };
        if made.base_check.as_ref() == check {
            return Ok(());
        }
        made.base_check = check.cloned();
        self.write_record(name, &made)
    }

    fn checked_out(&self) -> Result<Vec<CheckedOut>> {
        self.worktrees.checked_out()
    }

    fn adopt(&self, worktree: &str, branch: &str, checkout: &Settings, at: &str) -> Result<Place> {
        let (path, name) = Places::session_name(worktree)?;
        let record = self.record(&name);
        let mut made = match self.read_record(&name)? {
            Some(made) if made.kind == Kind::Session => made,
            Some(_) => bail!("place {name} is a candidate's, not a session's"),
            None => {
                let mut made = Made {
                    branch: Some(branch.into()),
                    path: Some(path.clone()),
                    ..Made::new(Kind::Session, "session", self.new_scratch(&name)?)
                };
                // Written before its ports are held, so a hold names a
                // record that exists, and a stop between leaves a record
                // release reads.
                self.write_record(&name, &made)?;
                if let Some(ports) = Ports::read(checkout)? {
                    made.ports = hold_ports(&self.ports()?, &ports, &record, &*self.free)?;
                    self.write_record(&name, &made)?;
                }
                made
            }
        };
        made.last_run = Some(at.into());
        // A run under way, or one whose starter was killed, has no
        // result; the one before is not this run's.
        made.last_result = None;
        self.write_record(&name, &made)?;
        let tmp = made.scratch.clone();
        self.make_scratch(&tmp)?;
        let mut env = made.ports.clone();
        env.insert(
            "SLUICE_PLACE".to_string(),
            format!("sluice-{}", &blob_hash(&record.to_string_lossy())?[..10]),
        );
        Ok(Place {
            name,
            path,
            tmp,
            env,
        })
    }

    fn preview(
        &self,
        name: &str,
        rev: &Rev,
        branch: &str,
        drive: Option<&str>,
        asked: Option<&Asked>,
        checkout: &Settings,
        addresses: &BTreeMap<String, String>,
        at: &str,
    ) -> Result<(Place, PreviewPlace)> {
        assert!(name.starts_with(PREVIEW), "{name} is no preview's name");
        // One preview of a revision, given back as it is.
        if let Some(made) = self.read_record(name)? {
            if made.kind != Kind::Preview {
                bail!("place {name} is not a preview");
            }
            return Ok((
                self.preview_run_place(name, &made)?,
                self.preview_place(name, &made)?,
            ));
        }
        one_method(checkout)?;
        let ports = Ports::read(checkout)?;
        // Each address checked against the ports before anything is
        // made, with stand-in names and ports.
        let (mut names, mut env_ports) = (BTreeMap::new(), BTreeMap::new());
        for p in ports.iter().flat_map(|p| &p.names) {
            names.insert(name_env(p), String::new());
            env_ports.insert(env_name(p), String::new());
        }
        for (label, template) in addresses {
            fill(label, template, &names, &env_ports)?;
        }
        let record = self.record(name);
        let mut made = Made {
            branch: Some(branch.into()),
            last_run: Some(at.into()),
            revision: Some(rev.clone()),
            drive: drive.map(str::to_owned),
            id: Some(asked.map_or_else(new_id, |asked| asked.preview.clone())),
            lease: asked.map(|asked| asked.lease.clone()),
            ..Made::new(Kind::Preview, METHOD, self.new_scratch(name)?)
        };
        // Written before its ports are held, so a hold names a record that
        // exists, and a stop part way leaves a record release reads.
        self.write_record(name, &made)?;
        if let Some(ports) = &ports {
            made.names = self.preview_names(ports, rev, branch)?;
            made.ports = hold_ports(&self.ports()?, ports, &record, &*self.free)?;
            self.write_record(name, &made)?;
        }
        for (label, template) in addresses {
            made.addresses.insert(
                label.clone(),
                fill(label, template, &made.names, &made.ports)?,
            );
        }
        self.write_record(name, &made)?;
        let tmp = made.scratch.clone();
        remove_scratch(name, &tmp)?;
        self.make_scratch(&tmp)?;
        let path = self.make_worktree(name, rev)?;
        made.path = Some(path);
        self.write_record(name, &made)?;
        Ok((
            self.preview_run_place(name, &made)?,
            self.preview_place(name, &made)?,
        ))
    }

    fn preview_run(&self, name: &str, run: &RunHandle) -> Result<()> {
        let mut made = match self.read_record(name)? {
            Some(m) if m.kind == Kind::Preview => m,
            _ => bail!("no preview {name}"),
        };
        made.run = Some(run.0.clone());
        self.write_record(name, &made)
    }

    fn preview_up(&self, name: &str, at: &str) -> Result<bool> {
        let mut made = match self.read_record(name)? {
            Some(m) if m.kind == Kind::Preview => m,
            _ => bail!("no preview {name}"),
        };
        if made.up.is_some() {
            return Ok(false);
        }
        made.up = Some(at.into());
        self.write_record(name, &made)?;
        Ok(true)
    }

    fn previews(&self) -> Result<Vec<PreviewPlace>> {
        self.preview_records()?
            .iter()
            .map(|(name, made)| self.preview_place(name, made))
            .collect()
    }

    fn note_end(&self, name: &str, end: Option<PreviewEnd>) -> Result<()> {
        let _lock = self.lock_records()?;
        match self.read_record(name)? {
            Some(mut made) if made.kind == Kind::Preview => {
                let asked = end.as_ref().is_some_and(|end| !end.found());
                if let Some(failure) = made.release_failed.as_mut().filter(|_| asked) {
                    failure.stopped = false;
                }
                made.end = end;
                self.write_record(name, &made)
            }
            _ => Ok(()),
        }
    }

    fn ended_previews(&self) -> Result<Vec<PreviewPlace>> {
        previews_in(&ended_dir(&self.root()))?
            .iter()
            .map(|(name, made)| self.preview_place(name, made))
            .collect()
    }

    fn forget_ended(&self, id: &str) -> Result<()> {
        match std::fs::remove_file(self.ended_record(id)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    fn release_preview(&self, name: &str, end: PreviewEnd, retries: u32) -> Result<bool> {
        let Some(made) = self.read_record(name)? else {
            // A stop part way may have left its run: end it all the same.
            self.runs.remove(name)?;
            return Ok(false);
        };
        if made.kind != Kind::Preview {
            bail!("place {name} is not a preview");
        }
        // Everything started in it ends, what its command left running
        // before its release command, then the containers it left, before its
        // run's directory, its checkout and its ports go. A process left, a
        // release command that fails, or a container left, keeps the
        // preview, held once its tries are spent, and a later try runs no
        // release command that finished.
        // Such a preview does not end, so its record says no more why it does;
        // once those are done it does end, whatever of it can't go yet.
        if let Err(e) = self
            .runs
            .release_keeping(name)
            .and_then(|()| self.end_containers(name, &made))
        {
            self.keep_failure(name, &e, |tries| tries > retries);
            self.note_end(name, None)?;
            return Err(e);
        }
        if let Err(e) = self
            .runs
            .remove(name)
            .and_then(|()| self.remove_worktree(&self.worktree_path(name)))
            .and_then(|()| remove_scratch(name, &made.scratch))
            .and_then(|()| free_ports(&self.ports()?, &made.ports, &self.record(name)))
        {
            self.keep_failure(name, &e, |tries| tries > retries);
            return Err(e);
        }
        self.keep_ended(&made)?;
        match end.failed() {
            // Kept, holding nothing, with what its command printed.
            Some(output) if made.failed.is_none() => self.write_record(
                name,
                &Made {
                    branch: made.branch.clone(),
                    last_run: made.last_run.clone(),
                    revision: made.revision.clone(),
                    names: made.names.clone(),
                    addresses: made.addresses.clone(),
                    failed: Some(output.into()),
                    drive: made.drive.clone(),
                    id: made.id.clone(),
                    ..Made::new(Kind::Preview, &made.method, made.scratch.clone())
                },
            )?,
            _ => match std::fs::remove_file(self.record(name)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            },
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        fill, free_ports, hold_ports, label, own_dir, repository, repository_key, scratch_name,
        slug, user_scratch, GitWorktrees, Kind, Listed, Made, PlaceRuns, Places, Ports, Worktrees,
    };
    use crate::runs::{ReleaseWith, Runs};
    use crate::Locked as _;
    use sluice_seams::{
        BaseCheck, CheckedOut, Checkout, LastResult, Rev, RunOutcome, SessionRunKind, Settings,
    };
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::sync::Arc;

    fn last() -> LastResult {
        LastResult {
            at: "2026-10-16T09:00:00Z".into(),
            head: Rev("a".into()),
            kind: SessionRunKind::Checks,
            outcome: RunOutcome::Pass,
            recorded: true,
            tasks: Vec::new(),
            reused: None,
        }
    }

    /// A directory of the test's own under the kit's state folder for held
    /// ports and the records that hold them, and the first port of its runs: the host's listeners are
    /// a table of the test's (`in_use`), so no port of the host is bound.
    fn ports_scratch(state: &Path, test: &str, from: u32, _n: u32) -> (std::path::PathBuf, u32) {
        let root = state.join(test);
        std::fs::create_dir_all(&root).unwrap();
        (root, from)
    }

    /// The host's listeners as a test sets them: each port of `in_use` is
    /// listened on, and every other is free.
    fn in_use(ports: &[u32]) -> impl Fn(u16) -> bool {
        let taken: std::collections::BTreeSet<u16> = ports.iter().map(|p| *p as u16).collect();
        move |port| !taken.contains(&port)
    }

    fn ports(n: usize, from: u32) -> Ports {
        Ports {
            names: (0..n).map(|i| format!("p{i}")).collect(),
            from,
        }
    }

    fn record(root: &Path, name: &str) -> std::path::PathBuf {
        let r = root.join(format!("{name}.json"));
        std::fs::write(&r, "{}").unwrap();
        r
    }

    fn held(ports: &BTreeMap<String, String>) -> std::collections::BTreeSet<u32> {
        ports.values().map(|p| p.parse().unwrap()).collect()
    }

    /// A place of a policy that names 19 ports, made beside one of a policy
    /// that names 21, holds no port the first holds.
    #[test]
    fn policies_of_different_lengths_hold_no_port_twice() {
        crate::in_kit(|kit, _| {
            let (root, base) = ports_scratch(kit.state(), "ports-lengths", 30000, 60);
            let dir = root.join("ports");
            let a = hold_ports(&dir, &ports(21, base), &record(&root, "a"), &in_use(&[])).unwrap();
            assert_eq!(held(&a), (base..base + 21).collect());
            let b = hold_ports(&dir, &ports(19, base), &record(&root, "b"), &in_use(&[])).unwrap();
            assert_eq!(b.len(), 19);
            assert!(held(&a).is_disjoint(&held(&b)), "{a:?} {b:?}");
            assert_eq!(held(&b), (base + 21..base + 40).collect());
        })
    }

    /// The ports of a place whose record is gone are free again, and freed
    /// ports too.
    #[test]
    fn a_gone_places_ports_are_free_again() {
        crate::in_kit(|kit, _| {
            let (root, base) = ports_scratch(kit.state(), "ports-gone", 33000, 10);
            let dir = root.join("ports");
            let first = record(&root, "first");
            let a = hold_ports(&dir, &ports(3, base), &first, &in_use(&[])).unwrap();
            assert_eq!(held(&a), (base..base + 3).collect());
            std::fs::remove_file(&first).unwrap();
            let second = record(&root, "second");
            let b = hold_ports(&dir, &ports(3, base), &second, &in_use(&[])).unwrap();
            assert_eq!(held(&b), (base..base + 3).collect());
            // Freed by its release, they go to the next place.
            free_ports(&dir, &b, &second).unwrap();
            let c =
                hold_ports(&dir, &ports(3, base), &record(&root, "third"), &in_use(&[])).unwrap();
            assert_eq!(held(&c), (base..base + 3).collect());
            // A release of a place whose ports went to another frees none of
            // them.
            free_ports(&dir, &a, &first).unwrap();
            let d = hold_ports(
                &dir,
                &ports(3, base),
                &record(&root, "fourth"),
                &in_use(&[]),
            )
            .unwrap();
            assert!(held(&c).is_disjoint(&held(&d)), "{c:?} {d:?}");
        })
    }

    /// A port no place holds that a process listens on is passed by, with
    /// the run it would begin.
    #[test]
    fn a_port_in_use_is_passed_by() {
        crate::in_kit(|kit, _| {
            let (root, base) = ports_scratch(kit.state(), "ports-in-use", 36000, 10);
            let dir = root.join("ports");
            let a = hold_ports(
                &dir,
                &ports(2, base),
                &record(&root, "a"),
                &in_use(&[base + 1]),
            )
            .unwrap();
            assert_eq!(held(&a), [base + 2, base + 3].into());
        })
    }

    /// A place with no ports is released without touching the host's
    /// held ports, which a sandboxed check may not reach: a
    /// candidate's, and a session's.
    #[test]
    fn a_release_without_ports_never_takes_the_hosts_lock() {
        crate::in_kit(|kit, programs| {
            let root = kit.state().join("let-go");
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(root.join("not-a-dir"), "").unwrap();
            let places = Places::new(
                &root,
                Arc::new(GitWorktrees::new(&root, programs.clone())),
                Arc::new(Runs::new(&root, "sluice".into(), programs.clone())),
            )
            .with_ports(root.join("not-a-dir/blocks"));
            let name = "try/main/90";
            let made = Made::new(Kind::Made, "worktree", root.join("tmp/a"));
            places.write_record(name, &made).unwrap();
            places.let_go(name, Some(&made)).unwrap();
            assert!(!places.record(name).exists());
            let session = format!("session/{}", root.join("wt").display());
            let made = Made::new(Kind::Session, "session", root.join("tmp/b"));
            places.write_record(&session, &made).unwrap();
            places.let_go(&session, Some(&made)).unwrap();
            assert!(!places.record(&session).exists());
        })
    }

    /// A result kept as a release removes the place's record waits
    /// for the host's lock, and writes nothing once the record is gone, so a
    /// released place is never written again.
    #[test]
    fn a_result_is_never_kept_on_a_released_place() {
        crate::in_kit(|kit, programs| {
            let root = kit.state().join("ran");
            std::fs::create_dir_all(&root).unwrap();
            let open = || {
                Places::new(
                    &root,
                    Arc::new(GitWorktrees::new(&root, programs.clone())),
                    Arc::new(Runs::new(&root, "sluice".into(), programs.clone())),
                )
                .with_ports(root.join("blocks"))
            };
            let places = open();
            let name = format!("session/{}", root.join("wt").display());
            let record = places.record(&name);

            // No record: nothing to keep it on, and nothing made.
            places.ran(&name, &last()).unwrap();
            assert!(!record.exists());

            let made = Made {
                path: Some(root.join("wt")),
                ..Made::new(Kind::Session, "session", root.join("tmp"))
            };
            places.write_record(&name, &made).unwrap();
            let held = places.lock_records().unwrap();
            std::thread::scope(|s| {
                // While the test holds the lock, the keeper keeps nothing,
                // however far it has gone: it waits for the lock, or has not
                // reached it.
                let keeping = s.spawn(|| open().ran(&name, &last()));
                assert!(
                    places
                        .read_record(&name)
                        .unwrap()
                        .unwrap()
                        .last_result
                        .is_none(),
                    "kept without the lock"
                );
                // A release removes the record under the lock.
                std::fs::remove_file(&record).unwrap();
                drop(held);
                keeping.join().unwrap().unwrap();
            });
            assert!(!record.exists(), "a released place's record written again");
        })
    }

    /// conflict-check's "The worktree released": a session's place keeps
    /// the early check's last finding, each one replacing the last and
    /// `None` keeping none, until its release removes the place and its
    /// finding with it; a finding of a released place writes nothing.
    #[test]
    fn a_places_base_check_is_kept_until_its_release() {
        crate::in_kit(|kit, programs| {
            let root = kit.state().join("checked");
            let worktree = root.join("wt");
            std::fs::create_dir_all(&worktree).unwrap();
            let places = Places::new(
                &root,
                Arc::new(GitWorktrees::new(&root, programs.clone())),
                Arc::new(Runs::new(&root, "sluice".into(), programs.clone())),
            )
            .with_ports(root.join("blocks"));
            let name = format!("session/{}", worktree.display());
            let made = Made {
                path: Some(worktree.clone()),
                branch: Some("main".into()),
                ..Made::new(Kind::Session, "session", root.join("tmp"))
            };
            places.write_record(&name, &made).unwrap();
            let check = |merges: bool| BaseCheck {
                at: "2026-12-12T09:00:00Z".into(),
                branch: "main".into(),
                onto: Rev("abc1234".into()),
                head: Rev("def5678".into()),
                merges,
                paths: match merges {
                    true => Vec::new(),
                    false => vec!["src/lib.rs".into()],
                },
                commits: Vec::new(),
                more_commits: 0,
            };
            let kept = || places.session_places().unwrap()[0].base_check.clone();
            assert_eq!(kept(), None);
            places.checked(&name, Some(&check(false))).unwrap();
            assert_eq!(kept(), Some(check(false)));
            places.checked(&name, Some(&check(true))).unwrap();
            assert_eq!(kept(), Some(check(true)), "the later replaces the last");
            places.checked(&name, None).unwrap();
            assert_eq!(kept(), None);
            places.checked(&name, Some(&check(false))).unwrap();
            places.ran(&name, &last()).unwrap();
            assert_eq!(kept(), Some(check(false)), "a run's end keeps it");
            let held = places.read_record(&name).unwrap().unwrap();
            places.let_go(&name, Some(&held)).unwrap();
            assert!(places.session_places().unwrap().is_empty(), "released");
            places.checked(&name, Some(&check(false))).unwrap();
            assert!(
                !places.record(&name).exists(),
                "a released place written again"
            );
        })
    }

    /// A record an older sluice wrote with the caches it kept reads,
    /// and is written back without them.
    #[test]
    fn an_older_records_caches_are_read_and_dropped() {
        let made: Made = serde_json::from_str(
            r#"{"kind":"made","method":"git-worktree","path":"/p","scratch":"/s",
                "caches":[{"paths":["target"],"bucket":"b","key":"k"}]}"#,
        )
        .unwrap();
        assert_eq!(made.path.as_deref(), Some(Path::new("/p")));
        let text = serde_json::to_string(&made).unwrap();
        assert!(!text.contains("caches"), "{text}");
    }

    /// A place's name is git's hash of its record's path, as `git
    /// hash-object --stdin` gives it, so names stay what they were.
    #[test]
    fn a_blob_hash_is_gits() {
        assert_eq!(
            super::blob_hash("hello").unwrap(),
            "b6fc4c620b67d95f953a5c1c1230aaab5db5a1b0"
        );
        assert_eq!(
            super::blob_hash("").unwrap(),
            "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391"
        );
    }

    /// A scratch's name is 10 lower-case hex digits, one name's always the
    /// same and two names' different.
    #[test]
    fn a_scratch_name_is_ten_hex_digits_of_the_name() {
        let names = [
            "sluice/try/main/39".to_string(),
            "session//Users/me/wt/a".to_string(),
            "preview/0123456789ab".to_string(),
            format!("session//{}", "w".repeat(300)),
        ];
        for name in &names {
            let short = scratch_name(name);
            assert_eq!(short.len(), 10, "{short}");
            assert!(
                short.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
                "{short}"
            );
            assert_eq!(short, scratch_name(name), "one name, two scratch names");
        }
        assert_ne!(scratch_name(&names[0]), scratch_name(&names[1]));
    }

    /// A repository's key is 10 lower-case hex digits of where the
    /// repository is, one path's always the same and two paths' different; a
    /// place's scratch is the user's directory, the key and the place's own
    /// 10, 22 bytes past the directory whatever the place is called.
    #[test]
    fn a_scratch_is_the_users_directory_the_repositorys_key_and_its_name() {
        crate::in_kit(|_kit, programs| {
            let common = Path::new("/Users/me/code/sluice/.git");
            let key = repository_key(common);
            assert_eq!(key.len(), 10, "{key}");
            assert!(
                key.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
                "{key}"
            );
            assert_eq!(key, repository_key(common), "one path, two keys");
            assert_ne!(key, repository_key(Path::new("/Users/me/code/other/.git")));

            let root = Path::new("/s");
            let places = Places::new(
                common,
                Arc::new(GitWorktrees::new(common, programs.clone())),
                Arc::new(Runs::new(common, "sluice".into(), programs.clone())),
            )
            .with_scratch_root(root.into());
            for name in [
                "sluice/try/main/39",
                &format!("session//{}", "w".repeat(300)),
            ] {
                let tmp = places.new_scratch(name).unwrap();
                assert_eq!(tmp, root.join(&key).join(scratch_name(name)));
                assert_eq!(
                    tmp.as_os_str().len(),
                    root.as_os_str().len() + 22,
                    "{}",
                    tmp.display()
                );
            }
        })
    }

    /// The user's directory is `/tmp` resolved and `sluice-<uid>`, as the
    /// sandbox matches paths.
    #[test]
    fn the_users_scratch_directory_is_resolved() {
        let dir = user_scratch().unwrap();
        assert_eq!(
            dir.parent(),
            Some(std::fs::canonicalize("/tmp").unwrap().as_path())
        );
        assert_eq!(
            dir.file_name().unwrap().to_string_lossy(),
            format!("sluice-{}", nix::unistd::geteuid())
        );
        #[cfg(target_os = "macos")]
        assert!(dir.starts_with("/private/tmp"), "{}", dir.display());
    }

    /// A scratch is kept only under a directory, not a link, of the user's
    /// own and closed to everyone else; a link, a file, another user's
    /// directory and one with any permission for others are each refused
    /// with what is wrong.
    #[test]
    fn only_the_users_own_closed_directory_holds_a_scratch() {
        crate::in_kit(|kit, _| {
            let root = kit.state().join("own");
            std::fs::create_dir_all(root.join("dir")).unwrap();
            std::fs::write(root.join("file"), "").unwrap();
            std::os::unix::fs::symlink(root.join("dir"), root.join("link")).unwrap();
            let kind = |p: &str| std::fs::symlink_metadata(root.join(p)).unwrap().file_type();
            let uid = 501;
            assert_eq!(own_dir(kind("dir"), uid, 0o40700, uid), Ok(()));
            assert_eq!(own_dir(kind("link"), uid, 0o700, uid), Err("is a link"));
            assert_eq!(
                own_dir(kind("file"), uid, 0o600, uid),
                Err("is not a directory")
            );
            assert_eq!(
                own_dir(kind("dir"), uid + 1, 0o700, uid),
                Err("belongs to another user")
            );
            for bit in [0o001, 0o002, 0o004, 0o010, 0o020, 0o040] {
                assert_eq!(
                    own_dir(kind("dir"), uid, 0o700 | bit, uid),
                    Err("may be entered by others"),
                    "{bit:o}"
                );
            }
        })
    }

    /// A place made after the scratch was listed keeps its scratch, its
    /// record written first; a directory the listing held that no record
    /// names is removed.
    #[test]
    fn a_scratch_made_after_the_listing_is_kept() {
        crate::in_kit(|kit, programs| {
            let root = kit.state().join("sweep");
            std::fs::create_dir_all(&root).unwrap();
            let places = Places::new(
                &root,
                Arc::new(GitWorktrees::new(&root, programs.clone())),
                Arc::new(Runs::new(&root, "sluice".into(), programs.clone())),
            )
            .with_scratch_root(root.join("user"));
            let users = places.repository_dir().unwrap().join("abcdef0123");
            places.make_scratch(&users).unwrap();
            let listed = places.list_scratch().unwrap();
            assert_eq!(listed, vec![users.clone()]);

            let name = "sluice/try/main/7";
            let made = Made::new(
                Kind::Made,
                "git-worktree",
                places.new_scratch(name).unwrap(),
            );
            places.write_record(name, &made).unwrap();
            let tmp = made.scratch.clone();
            places.make_scratch(&tmp).unwrap();

            assert_eq!(places.remove_unnamed(listed).unwrap(), vec![users.clone()]);
            assert!(tmp.is_dir(), "a scratch made after the listing was removed");
            assert!(!users.exists());
        })
    }

    /// A preview's name is one label of lower-case letters, digits and hyphens.
    #[test]
    fn a_slug_is_part_of_a_label() {
        assert_eq!(slug("Bolt/The_Edge--signs"), "bolt-the-edge-signs");
        assert_eq!(slug("/x/"), "x");
        assert_eq!(slug("API_Server"), "api-server");
    }

    /// A preview's short name is whole; a long one keeps the port and the
    /// revision and is cut to 63 with a hash; a slash and capitals fold.
    #[test]
    fn a_name_is_one_label_of_at_most_63() {
        assert_eq!(
            label("web", "abc1234", "bolt/x", "sluice", "3f9a1c"),
            "web-abc1234--bolt-x--sluice"
        );
        let long = label(
            "portal",
            "abc1234",
            "bolt/the-local-world-finishes-the-real-deploy",
            "switchboard",
            "3f9a1c",
        );
        assert_eq!(long.len(), 63, "{long}");
        assert!(
            long.starts_with("portal-abc1234--bolt-the-local-world"),
            "{long}"
        );
        assert!(long.ends_with("-3f9a1c"), "{long}");
        assert!(!long.contains("---"), "{long}");
        let other = label(
            "portal",
            "abc1234",
            "bolt/the-local-world-finishes-the-real-deploy-again",
            "switchboard",
            "77e0d2",
        );
        assert_ne!(long, other, "two long names that share a beginning");
        let caps = label("Web_Server", "ABC1234", "Unit/X", "Repo.Name", "000000");
        assert_eq!(caps, "web-server-ABC1234--unit-x--repo-name");
    }

    /// The repository's name in a preview's names, from its common directory.
    #[test]
    fn the_repository_is_named_from_its_common_directory() {
        assert_eq!(repository(Path::new("/c/sluice/sluice.git")), "sluice");
        assert_eq!(repository(Path::new("/c/switchboard/.git")), "switchboard");
        assert_eq!(repository(Path::new("/c/breadboard/.bare")), "breadboard");
        assert_eq!(repository(Path::new("/c/shop/git")), "shop");
    }

    /// An address is filled in with the names and ports; a port the
    /// policy does not list is refused, naming the address.
    #[test]
    fn an_address_is_filled_in() {
        let names = BTreeMap::from([("SLUICE_NAME_WEB".to_string(), "web-a--b--c".to_string())]);
        let ports = BTreeMap::from([("SLUICE_PORT_WEB".to_string(), "20000".to_string())]);
        assert_eq!(
            fill(
                "web",
                "https://{name.web}.localhost:{port.web}/x",
                &names,
                &ports
            )
            .unwrap(),
            "https://web-a--b--c.localhost:20000/x"
        );
        let e = fill("api", "https://{name.api}.localhost", &names, &ports).unwrap_err();
        assert!(
            format!("{e}").contains("[preview] addresses api names {name.api}"),
            "{e}"
        );
    }

    /// A folder of the test's own under the kit's state folder.
    struct Dir(std::path::PathBuf);

    impl Dir {
        fn new(state: &Path, what: &str) -> Dir {
            let dir = state.join(what);
            std::fs::create_dir_all(&dir).unwrap();
            Dir(std::fs::canonicalize(&dir).unwrap())
        }
    }

    /// The repository's worktrees as git keeps them, in the test's own
    /// process: a checkout added is a folder, and one locked is refused
    /// removal in git's words, as `git worktree remove --force` refuses it.
    #[derive(Default)]
    struct Kept(std::sync::Mutex<BTreeMap<std::path::PathBuf, Listed>>);

    impl Worktrees for Kept {
        fn listed(&self, path: &Path) -> anyhow::Result<bool> {
            Ok(self.0.locked().contains_key(path))
        }

        fn entry(&self, path: &Path) -> anyhow::Result<Option<Listed>> {
            Ok(self.0.locked().get(path).cloned())
        }

        fn checked_out(&self) -> anyhow::Result<Vec<CheckedOut>> {
            Ok(Vec::new())
        }

        fn add(&self, path: &Path, rev: &Rev) -> anyhow::Result<()> {
            std::fs::create_dir_all(path)?;
            self.0.locked().insert(
                path.to_path_buf(),
                Listed {
                    head: Some(rev.clone()),
                    locked: None,
                },
            );
            Ok(())
        }

        fn clean(&self, _: &Path) -> anyhow::Result<bool> {
            Ok(true)
        }

        fn unlock(&self, path: &Path) -> anyhow::Result<()> {
            if let Some(listed) = self.0.locked().get_mut(path) {
                listed.locked = None;
            }
            Ok(())
        }

        fn remove(&self, path: &Path) -> anyhow::Result<Result<(), String>> {
            if let Some(why) = self.0.locked().get(path).and_then(|l| l.locked.clone()) {
                return Ok(Err(format!(
                    "fatal: cannot remove a locked working tree, lock reason: {why}"
                )));
            }
            std::fs::remove_dir_all(path)?;
            self.0.locked().remove(path);
            Ok(Ok(()))
        }

        fn prune(&self) -> anyhow::Result<()> {
            Ok(())
        }
    }

    /// Runs of which none is going and none stored a release.
    struct NoRuns;

    impl PlaceRuns for NoRuns {
        fn discard(&self, _: &str) -> anyhow::Result<()> {
            Ok(())
        }
        fn discard_all(&self, _: &str) -> anyhow::Result<()> {
            Ok(())
        }
        fn end_keeping(&self, _: &str) -> anyhow::Result<()> {
            Ok(())
        }
        fn release_dir(&self, place: &str) -> std::path::PathBuf {
            std::path::PathBuf::from(place)
        }
        fn release_gone(&self, _: &str, _: &Path) -> anyhow::Result<bool> {
            Ok(false)
        }
        fn remove(&self, _: &str) -> anyhow::Result<()> {
            Ok(())
        }
        fn release_keeping(&self, _: &str) -> anyhow::Result<()> {
            Ok(())
        }
        fn remove_all_with(&self, _: &str, _: ReleaseWith) -> anyhow::Result<()> {
            Ok(())
        }
    }

    /// The places of a repository whose common directory is `dir`, over
    /// `kept` and no runs.
    fn kept_places(dir: &Dir, kept: &Arc<Kept>) -> Places {
        Places::new(&dir.0, kept.clone(), Arc::new(NoRuns)).with_scratch_root(dir.0.join("u"))
    }

    /// A candidate's checkout locked for any reason but git's own
    /// `initializing` is a hold sluice keeps: its release fails naming the
    /// lock, or that it gives no reason, and git's words; the checkout
    /// stays, and once unlocked it is released.
    #[test]
    fn a_checkout_locked_for_another_reason_is_held() {
        crate::in_kit(|kit, _| {
            let dir = Dir::new(kit.state(), "locked-held");
            let kept = Arc::new(Kept::default());
            let p = kept_places(&dir, &kept);
            let name = "sluice/try/bolt/x/1";
            let rev = Rev("0123456789abcdef0123456789abcdef01234567".into());
            for (reason, said) in [
                ("a person looks at it", "reason: a person looks at it"),
                ("", "no reason given"),
            ] {
                let place = p.materialize(name, &rev, &Settings::new()).unwrap();
                kept.0.locked().get_mut(&place.path).unwrap().locked = Some(reason.into());
                let err = format!("{:#}", p.release(name).unwrap_err());
                assert!(
                    err.contains(&format!(
                        "{} is locked ({said}), a hold sluice keeps: git worktree remove: \
                         fatal: cannot remove a locked working tree",
                        place.path.display()
                    )),
                    "{err}"
                );
                assert!(place.path.is_dir(), "the checkout stays");
                assert_eq!(p.made().unwrap(), [name]);
                kept.0.locked().get_mut(&place.path).unwrap().locked = None;
                p.release(name).unwrap();
                assert!(!place.path.exists());
                assert!(p.made().unwrap().is_empty());
            }
        })
    }

    /// A worktree's place is no place sluice made, and is gone only once its
    /// folder is: git listing no such worktree leaves it held
    /// (`a-candidates-place-is-released-at-its-verdict-and-a-sessions-place-never`).
    #[test]
    fn a_worktrees_place_is_gone_only_with_its_folder() {
        crate::in_kit(|kit, _| {
            let dir = Dir::new(kit.state(), "session-gone");
            let kept = Arc::new(Kept::default());
            let p = kept_places(&dir, &kept);
            let worktree = dir.0.join("wt");
            std::fs::create_dir_all(&worktree).unwrap();
            let place = p
                .adopt(
                    worktree.to_str().unwrap(),
                    "bolt/x",
                    &Settings::new(),
                    "now",
                )
                .unwrap();
            assert!(!kept.listed(&worktree).unwrap());
            assert!(!p.gone(&place.name).unwrap());
            assert!(!p.session_places().unwrap()[0].gone);
            std::fs::remove_dir_all(&worktree).unwrap();
            assert!(p.gone(&place.name).unwrap());
            assert!(p.session_places().unwrap()[0].gone);
        })
    }
}
