//! The records seam's `remote refs` profile: a branch's state on the remote
//! its policy names, for every host that submits to it, readable from each
//! while another is unreachable
//! (`each-host-reads-a-shared-branchs-records-while-another-is-unreachable`).
//!
//! ```text
//! refs/sluice/state/<branch>         one root commit: the branch's documents
//!                                    as `local files` lays them out, and
//!                                    `version`; written by a push leased on
//!                                    the commit read
//! refs/sluice/runs/<signer>          each signer's signed run statements,
//!                                    only added to
//! refs/sluice/ids                    the next submission id
//! refs/sluice/logs/<branch>/<cand>   a failed candidate's task outputs
//! refs/sluice/heads/<oid>            a submitted head another machine
//!                                    forms combinations of
//! refs/sluice/combinations/<b>/<id>  a combination another machine runs
//! ```
//!
//! The core decides when a head or a combination is pushed; this profile
//! pushes one only where its copy of the remote's refs lacks it, and
//! removes one only where the copy holds it, so a call made again costs
//! nothing.
//!
//! Every read reads these refs as the last ask of the remote fetched them,
//! into `refs/sluice-fetched/<remote>/`, or as this host last wrote them,
//! and fetches nothing: only an act asks the remote, through the
//! repository's one fetcher ([`PushedRefs::ask`];
//! `sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`). A
//! write leased on a ref the remote moved since fetches that ref again, as
//! a part of the write; a branch's state is fetched so with every signer's
//! runs, in one fetch. A signer adds a run's record before the run's end
//! is written in the state, so the runs read beside a state are never
//! older than an end it holds, and a round never reads a pass whose
//! record is on the remote as unsigned.
//!
//! What a host keeps of its own, its runs' tasks and the logs it read, is in
//! `<common>/sluice-remote/<remote>/`, a `local files` of its own. A replay
//! is recorded there too: it is no one's observation
//! (`an-outcome-is-observed-and-a-replay-says-it-is-one`), so no signer
//! signs it. Beside it, what the host observed of each branch and a refusal
//! of its reads that stands, under `observed/` and `refused/`. Its locks are
//! the host's one lock of each branch on any remote, under
//! `<common>/sluice-remote/locks/`, held by the records seam that routes the
//! branch here, and a run's tasks are kept only while that lock is held.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, bail, Context, Result};
use sluice_core::records::{
    parse_lines, to_line, HomeDoc, ResultKind, ResultLine, HOME_FILE, RESULT_SCHEMA,
};
use sluice_seams::{
    log_kind, Changes, Enforced, Guard, ReadRefused, ResultAsk, Rev, RunLogs, Snapshot, State,
    TaskProgress, Written, FINISHED, KEPT_LOGS, RUN_LOG,
};

use super::local_files::LocalFiles;
use super::local_refs::LocalRefs;
use super::pushed_refs::{Call, Pushed, PushedRefs};
use crate::signing::dsse::Envelope;
use crate::signing::ssh;
use crate::signing::statement::{Claims, Held, Run, RunResult, Statement};
use crate::Locked as _;

/// The file of a branch's state commit holding its version.
const VERSION: &str = "version";

/// How many times an add to a shared ref is tried before it fails: an add
/// refused because another host of the same signer added first is put on
/// top and pushed again, which decides nothing.
const ADD_TRIES: usize = 8;

/// A signer the branch's policy names, as this profile verifies it.
#[derive(Clone, Debug)]
pub enum SignerKey {
    /// Its allowed-signers lines, and a digest of them that tells this
    /// key from another the same signer is listed with elsewhere.
    Ssh {
        allowed: Vec<ssh::Allowed>,
        digest: String,
    },
    /// A forge job's keyless identity, its workflow at its ref in the
    /// branch's repository, verified against the roots sluice carries;
    /// `None` where the policy's table or the branch's remote names none,
    /// which verifies nothing.
    Keyless(Option<crate::profiles::github::keyless::Identity>),
    /// A key in a key service, by its ARN, verified by the public half the
    /// policy lists with no service asked; and a digest of the two that
    /// tells this key from another the same signer is listed with elsewhere.
    Kms {
        key: String,
        public: p256::ecdsa::VerifyingKey,
        digest: String,
    },
}

impl SignerKey {
    /// The allowed-signers lines of `text`, `ssh-keygen`'s form.
    pub fn ssh(text: &str) -> Result<SignerKey> {
        let allowed = ssh::allowed(text)?;
        let lines: String = allowed
            .iter()
            .map(|a| {
                let at = a.key.fingerprint(ssh_key::HashAlg::Sha256);
                format!("{} {at}\n", a.principal)
            })
            .collect();
        Ok(SignerKey::Ssh {
            digest: sha256_hex(lines.as_bytes()),
            allowed,
        })
    }

    /// A `kms` signer: `key` a key's ARN, `public` its public half as the
    /// policy lists it, the base64 of its DER SubjectPublicKeyInfo.
    pub fn kms(key: &str, public: &str) -> Result<SignerKey> {
        Ok(SignerKey::Kms {
            key: key.into(),
            public: crate::signing::kms::public_half(public)?,
            digest: sha256_hex(format!("{key} {}", public.trim()).as_bytes()),
        })
    }

    /// Whether `key` is among those listed: a signature it makes verifies,
    /// and a host may take a run only with a listed key
    /// (`a-run-is-taken-only-by-its-system-and-a-listed-key`).
    pub fn lists(&self, key: &ssh_key::PublicKey) -> bool {
        match self {
            SignerKey::Ssh { allowed, .. } => {
                allowed.iter().any(|a| a.key.key_data() == key.key_data())
            }
            // A pool's job holds no key
            // (`a-launched-run-runs-in-one-job-and-is-signed-in-another`);
            // its signer is listed by its identity, so a job may claim.
            SignerKey::Keyless(identity) => identity.is_some(),
            // A kms signer's one listed key is its key in the key service,
            // so no host signs as one: whatever SSH key it holds, it is not
            // accepted, leads nothing and claims nothing
            // (`no-host-signs-as-a-key-service-signer`).
            SignerKey::Kms { .. } => false,
        }
    }

    /// What names this key among every key a signer is listed with.
    fn digest(&self) -> &str {
        match self {
            SignerKey::Ssh { digest, .. } => digest,
            SignerKey::Keyless(_) => "keyless",
            SignerKey::Kms { digest, .. } => digest,
        }
    }
}

/// This host's signer and its key, from the host's `[signing]`.
pub struct Signing {
    pub signer: String,
    pub key: ssh_key::PrivateKey,
}

/// A branch's state as last read: its version, the commit holding it, and
/// every file of its tree by path, with the blob each is.
#[derive(Clone, Debug, Default)]
struct Read {
    version: u64,
    commit: Option<String>,
    files: BTreeMap<String, (String, Vec<u8>)>,
}

pub struct RemoteRefs {
    pushed: Arc<PushedRefs>,
    own: LocalFiles,
    /// The host's locks of the branches on its remotes, one each whatever
    /// remote holds it, so no two steps act on one branch at once.
    locks: Arc<LocalFiles>,
    signing: Option<Signing>,
    read: Mutex<BTreeMap<String, Read>>,
    /// Statements already verified, by their blob, the signer they were
    /// read for and the digest of the key they were verified with, so a
    /// round verifies only what it has not seen and a statement verified
    /// with one branch's key is never read as verified with another's.
    verified: Mutex<BTreeMap<(String, String, String), Option<Vec<ResultLine>>>>,
    /// Held while this host's sign of life is written, so a round's and the
    /// one `sluice host` shows on its own clock never push its ref at once.
    beating: Mutex<()>,
}

impl RemoteRefs {
    /// The remote `pushed` names. It keeps no signer's key: a
    /// branch's runs are verified with the list its own policy names,
    /// handed to [`RemoteRefs::results_with`].
    pub fn new(common: &Path, pushed: Arc<PushedRefs>, signing: Option<Signing>) -> Self {
        let own = LocalFiles::at(common.join("sluice-remote").join(pushed.remote()));
        let locks = Arc::new(LocalFiles::at(common.join("sluice-remote").join("locks")));
        RemoteRefs {
            pushed,
            own,
            locks,
            signing,
            read: Mutex::default(),
            verified: Mutex::default(),
            beating: Mutex::default(),
        }
    }

    /// The same profile, its branches locked through `locks`, the lock the
    /// records seam takes for every branch it routes to a remote: a round
    /// keeps its tasks under the lock it took.
    pub fn sharing_locks(self, locks: Arc<LocalFiles>) -> Self {
        RemoteRefs { locks, ..self }
    }

    pub fn remote(&self) -> &str {
        self.pushed.remote()
    }

    /// Each branch it reads as last fetched, with the remote's refusal of
    /// the last ask, while it stands, so each read it answers says so in
    /// the remote's words.
    pub fn stale_all(&self) -> BTreeMap<String, ReadRefused> {
        let Some(refused) = self.pushed.refusal() else {
            return BTreeMap::new();
        };
        fetched_branches(&self.pushed)
            .unwrap_or_default()
            .into_iter()
            .map(|(branch, _)| (branch, refused.clone()))
            .collect()
    }

    /// The tip of `name` that a leased write is made on: as this host last
    /// fetched or wrote it at the write's first try, and fetched again at
    /// each try after the remote refused the lease, as a part of the write.
    fn tip_for_write(&self, name: &str, again: bool) -> Result<Option<String>> {
        match again {
            false => Ok(self.pushed.read_ref(&self.fetched(name))?.map(|r| r.0)),
            true => self.fetch(name),
        }
    }

    /// `commit`, which the remote took as `name`, read here as fetched.
    fn wrote(&self, name: &str, commit: &str) -> Result<()> {
        self.pushed
            .local()
            .write_ref(&self.fetched(name), &Rev(commit.to_string()))
    }

    /// Raise the remote's count past `number`, so it gives no number up to
    /// it, by a leased write of `refs/sluice/ids`; a count already past it
    /// is left as it is. A submission carried here keeps its number so
    /// (`a-carried-submission-keeps-its-number-where-the-new-home-holds-none`).
    pub fn raise_ids_past(&self, number: u64) -> Result<()> {
        let name = "refs/sluice/ids";
        for n in 0..ADD_TRIES {
            let tip = self.tip_for_write(name, n > 0)?;
            let next: u64 = match &tip {
                Some(c) => match self.tree(c)?.get("next") {
                    Some((_, b)) => std::str::from_utf8(b)?.trim().parse()?,
                    None => 1,
                },
                None => 1,
            };
            if next > number {
                return Ok(());
            }
            let files = BTreeMap::from([(
                "next".to_string(),
                self.blob(format!("{}\n", number + 1).as_bytes())?,
            )]);
            let commit = self.commit(&files, None, &format!("next id {}", number + 1))?;
            if self.push_leased(&commit, name, tip.as_deref())? {
                return self.wrote(name, &commit);
            }
        }
        bail!(
            "raising the submission ids on {} was refused {ADD_TRIES} times",
            self.remote()
        )
    }

    /// `branch`'s home document in its state on the remote as this host
    /// last fetched it, read with no process and without touching what a
    /// write is leased on; `None` where the state fetched holds none, or
    /// none was fetched.
    pub fn held_home(&self, branch: &str) -> Result<Option<HomeDoc>> {
        fetched_home(self.pushed.local(), self.remote(), branch)
    }

    /// The results each signer in `signers` signed, each verified with the
    /// key `signers` lists for it and with no other, and this host's own
    /// replays. `signers` is the list the policy of the branch whose gate
    /// reads them names
    /// (`a-run-counts-only-through-a-signer-the-gate-trusts`). Where this
    /// host's own replays on the remote are kept.
    pub fn own_results_path(&self) -> PathBuf {
        self.own.results_path()
    }

    /// `signer`'s runs on the remote as this host last fetched them, read
    /// for a branch whose policy lists `key` for it: what the host
    /// process's results index reads.
    pub fn signer_ref<'a>(&'a self, signer: &'a str, key: &'a SignerKey) -> FetchedRuns<'a> {
        FetchedRuns {
            refs: self,
            signer,
            key,
        }
    }

    pub fn results_with(&self, signers: &BTreeMap<String, SignerKey>) -> Result<Vec<u8>> {
        let mut bytes = self.own.results_log()?;
        for (signer, key) in signers {
            for l in self.signed(signer, key)? {
                bytes.extend(to_line(&l));
            }
        }
        Ok(bytes)
    }

    /// Where a remote ref is fetched to here.
    fn fetched(&self, name: &str) -> String {
        let rest = name.strip_prefix("refs/sluice/").unwrap_or(name);
        format!("refs/sluice-fetched/{}/{rest}", self.remote())
    }

    /// Fetch `name` from the remote; `None` when it has none.
    fn fetch(&self, name: &str) -> Result<Option<String>> {
        Ok(self
            .pushed
            .fetch_ref(name, &self.fetched(name))?
            .map(|r| r.0))
    }

    /// Fetch the branch state `name` and every signer's runs in one fetch,
    /// as an ask fetches them: a signer adds a run's record before the
    /// run's end is written in the state, so the runs fetched with it are
    /// as new as every end it holds. Where the remote holds no `name`,
    /// nothing is fetched.
    fn fetch_state(&self, name: &str) -> Result<()> {
        let state = format!("+{name}:{}", self.fetched(name));
        let runs = format!("+refs/sluice/runs/*:{}", self.fetched("refs/sluice/runs/*"));
        self.pushed.fetch_specs(name, &[&state, &runs], false)?;
        Ok(())
    }

    /// Every file of a commit's tree, by path, with its blob, read with
    /// no process.
    fn tree(&self, commit: &str) -> Result<BTreeMap<String, (String, Vec<u8>)>> {
        self.pushed.local().tree_files(commit)
    }

    /// `branch`'s state at `commit`, as kept when it was last read there.
    fn state_at(&self, branch: &str, name: &str, commit: Option<String>) -> Result<Read> {
        let kept = self.read.locked().get(branch).cloned();
        let read = match (commit, kept) {
            (None, _) => Read::default(),
            (Some(commit), Some(r)) if r.commit.as_deref() == Some(commit.as_str()) => r,
            (Some(commit), _) => {
                let files = self.tree(&commit)?;
                let version = match files.get(VERSION) {
                    Some((_, v)) => std::str::from_utf8(v)?
                        .trim()
                        .parse()
                        .with_context(|| format!("{name}'s version"))?,
                    None => bail!("{name} on {} has no version", self.remote()),
                };
                Read {
                    version,
                    commit: Some(commit),
                    files,
                }
            }
        };
        self.read.locked().insert(branch.into(), read.clone());
        Ok(read)
    }

    /// The repository, as gix writes the records' objects to it with no
    /// process: the one its remote's profile opened, taken into this thread
    /// at each call, as the bound core moves between threads.
    fn objects(&self) -> Result<gix::Repository> {
        Ok(self.pushed.local().repository().to_thread_local())
    }

    /// A blob of `bytes` in the repository, written with no process.
    fn blob(&self, bytes: &[u8]) -> Result<String> {
        let repo = self.objects()?;
        let id = repo
            .write_blob(bytes)
            .map_err(|e| anyhow!("writing a blob: {e}"))?;
        Ok(id.to_string())
    }

    /// A commit of `files` (path to blob), with `parent` where there is
    /// one, its tree and itself written with no process, at the time now.
    /// Its author and committer are whoever pushes it, the records'
    /// [`PushedRefs::author`], read before anything is written: an author
    /// that cannot be read fails the write, as a refused push does.
    fn commit(
        &self,
        files: &BTreeMap<String, String>,
        parent: Option<&str>,
        message: &str,
    ) -> Result<String> {
        use gix::objs::tree::EntryKind;
        let author = self.pushed.author()?;
        let repo = self.objects()?;
        let mut tree = repo
            .edit_tree(gix::ObjectId::empty_tree(gix::hash::Kind::Sha1))
            .map_err(|e| anyhow!("making a tree: {e}"))?;
        for (path, oid) in files {
            let blob = gix::ObjectId::from_hex(oid.as_bytes())
                .map_err(|e| anyhow!("{oid} is not an object id: {e}"))?;
            tree.upsert(path.as_str(), EntryKind::Blob, blob)
                .map_err(|e| anyhow!("putting {path} in a tree: {e}"))?;
        }
        let tree = tree
            .write()
            .map_err(|e| anyhow!("writing a tree: {e}"))?
            .detach();
        let parents = parent
            .map(|p| {
                gix::ObjectId::from_hex(p.as_bytes())
                    .map_err(|e| anyhow!("{p} is not an object id: {e}"))
            })
            .transpose()?;
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .context("the clock is before 1970")?
            .as_secs() as i64;
        let who = gix::actor::Signature {
            name: author.name.as_str().into(),
            email: author.email.as_str().into(),
            time: gix::date::Time { seconds, offset: 0 },
        };
        let commit = gix::objs::Commit {
            tree,
            parents: parents.into_iter().collect(),
            author: who.clone(),
            committer: who,
            encoding: None,
            message: format!("{message}\n").into(),
            extra_headers: vec![],
        };
        let id = repo
            .write_object(&commit)
            .map_err(|e| anyhow!("writing a commit: {e}"))?;
        Ok(id.to_string())
    }

    /// Push `spec`, setting the remote's ref `name` to `to` (`None`: a
    /// removal), leased on `name` holding `lease` where there is one, an
    /// empty one its absence, under the retry policy
    /// (`a-push-is-tried-again-only-with-its-first-lease`): tried again
    /// only when the remote never judged it, and read back when its answer
    /// was lost.
    fn push(
        &self,
        lease: Option<&str>,
        spec: &str,
        name: &str,
        to: Option<&str>,
    ) -> Result<Pushed> {
        self.pushed.push(lease, spec, name, to)
    }

    /// Push `commit` to `name`, leased on `expected` (`None`: the remote
    /// has no such ref). `Ok(false)` when the lease failed.
    fn push_leased(&self, commit: &str, name: &str, expected: Option<&str>) -> Result<bool> {
        let spec = format!("{commit}:{name}");
        let pushed = self.push(Some(expected.unwrap_or("")), &spec, name, Some(commit))?;
        if let Pushed::Refused(out) = &pushed {
            let report = String::from_utf8_lossy(&out.stdout);
            if report.contains("stale info")
                || report.contains("fetch first")
                || report.contains("rejected")
            {
                return Ok(false);
            }
        }
        match pushed.why() {
            None => Ok(true),
            Some(why) => bail!("pushing {name} to {} failed: {why}", self.remote()),
        }
    }

    /// Remove `name` from the remote.
    fn delete(&self, name: &str) -> Result<()> {
        let spec = format!(":{name}");
        if let Some(why) = self.push(None, &spec, name, None)?.why() {
            bail!("removing {name} from {} failed: {why}", self.remote());
        }
        Ok(())
    }

    /// Remove `name` from the remote where the copy of the remote's refs
    /// holds it, by this host's push or its last ask, and clear the copy's
    /// ref after; a ref the copy lacks costs no call.
    fn unpublish(&self, name: &str) -> Result<()> {
        let fetched = self.fetched(name);
        if self.pushed.read_ref(&fetched)?.is_none() {
            return Ok(());
        }
        self.delete_if_present(name)?;
        self.pushed.local().delete_ref(&fetched)
    }

    /// Remove `name` from the remote when it holds it.
    fn delete_if_present(&self, name: &str) -> Result<()> {
        let spec = format!(":{name}");
        let pushed = self.push(None, &spec, name, None)?;
        if let Pushed::Refused(out) = &pushed {
            let said = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            if said.contains("does not exist") {
                return Ok(());
            }
        }
        match pushed.why() {
            None => Ok(()),
            Some(why) => bail!("removing {name} from {} failed: {why}", self.remote()),
        }
    }

    /// Add `files` to the ref `name`, on top of whatever it holds, again on
    /// top of what another host added first.
    fn add(&self, name: &str, files: &BTreeMap<String, Vec<u8>>, message: &str) -> Result<()> {
        let mut blobs = BTreeMap::new();
        for (path, bytes) in files {
            blobs.insert(path.clone(), self.blob(bytes)?);
        }
        for n in 0..ADD_TRIES {
            let tip = self.tip_for_write(name, n > 0)?;
            let mut all: BTreeMap<String, String> = match &tip {
                Some(c) => self
                    .tree(c)?
                    .into_iter()
                    .map(|(p, (oid, _))| (p, oid))
                    .collect(),
                None => BTreeMap::new(),
            };
            all.extend(blobs.clone());
            let commit = self.commit(&all, tip.as_deref(), message)?;
            if self.push_leased(&commit, name, tip.as_deref())? {
                // What was pushed is read here as fetched, so the host
                // process's index reads a round's own runs with no fetch.
                self.pushed
                    .local()
                    .write_ref(&self.fetched(name), &Rev(commit.clone()))?;
                return Ok(());
            }
        }
        bail!(
            "adding to {name} on {} was refused {ADD_TRIES} times",
            self.remote()
        )
    }

    /// `branch`'s state as the last ask fetched it, or as this host last
    /// wrote it, kept for a write: nothing is fetched. A write leased on
    /// it that the remote refuses fetches it again, with every signer's
    /// runs.
    fn read_remote(&self, branch: &str) -> Result<Read> {
        self.read_fetched(branch)
    }

    /// `branch`'s state as last fetched, with no fetch: read whole only
    /// once the fetched commit moved since it was last read.
    fn read_fetched(&self, branch: &str) -> Result<Read> {
        let name = state_ref(branch)?;
        let at = self.pushed.read_ref(&self.fetched(&name))?.map(|r| r.0);
        self.state_at(branch, &name, at)
    }

    /// The statements under a signer's ref as the last ask or refused
    /// write of a branch's state fetched it, or as this host last added to
    /// it, verified, as result lines; one that does not verify is left out
    /// and logged.
    fn signed(&self, signer: &str, key: &SignerKey) -> Result<Vec<ResultLine>> {
        let name = format!("refs/sluice/runs/{signer}");
        let Some(commit) = self.pushed.read_ref(&self.fetched(&name))?.map(|r| r.0) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for (path, (oid, bytes)) in self.tree(&commit)? {
            let seen = (oid, signer.to_string(), key.digest().to_string());
            if let Some(known) = self.verified.locked().get(&seen) {
                out.extend(known.clone().unwrap_or_default());
                continue;
            }
            let lines = match verify(signer, key, &bytes) {
                Ok(lines) => Some(lines),
                Err(e) => {
                    tracing::warn!(
                        sluice.signer = signer,
                        sluice.path = %path,
                        "a run record that does not verify is left out: {e:#}"
                    );
                    None
                }
            };
            out.extend(lines.clone().unwrap_or_default());
            self.verified.locked().insert(seen, lines);
        }
        Ok(out)
    }

    /// The branches whose state is on the remote, as the last ask fetched
    /// them.
    fn remote_branches(&self) -> Result<Vec<String>> {
        Ok(fetched_branches(&self.pushed)?
            .into_iter()
            .map(|(branch, _)| branch)
            .collect())
    }
}

impl RemoteRefs {
    /// Where this host keeps what it last saw of `host`'s beats.
    fn beat_observation(&self, host: &str) -> PathBuf {
        self.pushed
            .git_dir()
            .join("sluice-remote")
            .join(self.remote())
            .join("beats")
            .join(format!("{}.json", host.replace('/', "%2F")))
    }

    /// Where this host keeps what it last saw of `branch`.
    fn observation(&self, branch: &str) -> Result<PathBuf> {
        self.own_file("observed", branch)
    }

    /// Where this host keeps a refusal of its reads of `branch`.
    fn refusal_file(&self, branch: &str) -> Result<PathBuf> {
        self.own_file("refused", branch)
    }

    /// `branch`'s file under `what` in what this host keeps of the remote.
    fn own_file(&self, what: &str, branch: &str) -> Result<PathBuf> {
        state_ref(branch)?;
        Ok(self
            .pushed
            .git_dir()
            .join("sluice-remote")
            .join(self.remote())
            .join(what)
            .join(format!("{branch}.json")))
    }
}

/// A branch's state as read, as the records seam gives it: its version,
/// and its files but the version and anything dotted.
fn snapshot(r: Read) -> Snapshot {
    Snapshot {
        version: r.version,
        files: r
            .files
            .into_iter()
            .filter(|(p, _)| p != VERSION && !p.starts_with('.'))
            .map(|(p, (_, b))| (p, b))
            .collect(),
    }
}

/// `branch`'s home document in its state on `remote` as this host last
/// fetched it into `local`, read with no process and with no profile of the
/// remote opened, so a branch whose home is this host's own files asks its
/// remote nothing for it; `None` where the state fetched holds none, or
/// none was fetched.
pub(crate) fn fetched_home(
    local: &LocalRefs,
    remote: &str,
    branch: &str,
) -> Result<Option<HomeDoc>> {
    let name = state_ref(branch)?;
    let rest = name.strip_prefix("refs/sluice/").unwrap_or(&name);
    let Some(at) = local.read_ref(&format!("refs/sluice-fetched/{remote}/{rest}"))? else {
        return Ok(None);
    };
    let entries = local.tree_entries(at.as_str())?;
    let Some((_, oid)) = entries.iter().find(|(p, _)| p == HOME_FILE) else {
        return Ok(None);
    };
    let bytes = local.blob(oid)?;
    Ok(Some(serde_json::from_slice(&bytes).with_context(|| {
        format!("reading {branch}'s {HOME_FILE} on {remote}")
    })?))
}

/// The branches whose state this host fetched from `pushed`'s remote, with
/// the commit each was fetched at, read with no process.
pub(crate) fn fetched_branches(pushed: &PushedRefs) -> Result<Vec<(String, Rev)>> {
    pushed
        .local()
        .refs_under(&format!("refs/sluice-fetched/{}/state/", pushed.remote()))
}
/// A signer's runs on a remote as this host last fetched them, read for a
/// branch whose policy lists `key` for the signer.
pub struct FetchedRuns<'a> {
    refs: &'a RemoteRefs,
    signer: &'a str,
    key: &'a SignerKey,
}

impl crate::host_process::results::SignerRef for FetchedRuns<'_> {
    fn signer(&self) -> &str {
        self.signer
    }

    fn digest(&self) -> &str {
        self.key.digest()
    }

    fn entries(&self) -> Result<Vec<(String, String)>> {
        let name = format!("refs/sluice/runs/{}", self.signer);
        match self.refs.pushed.read_ref(&self.refs.fetched(&name))? {
            Some(commit) => self.refs.pushed.local().tree_entries(commit.as_str()),
            None => Ok(Vec::new()),
        }
    }

    fn blob(&self, oid: &str) -> Result<Vec<u8>> {
        self.refs.pushed.local().blob(oid)
    }

    fn verify(&self, bytes: &[u8]) -> Result<Vec<ResultLine>> {
        verify(self.signer, self.key, bytes)
    }
}

/// Keep `doc` at `path`, written whole, or remove it with `None`.
/// When this host last pushed a held landing, as the file at `path` keeps
/// it, `{"pushed": "<time>"}`; `None` where none is kept, or it cannot be
/// read, as a push long ago.
pub(super) fn read_pushed(path: &Path) -> Result<Option<String>> {
    match std::fs::read(path) {
        Ok(b) => Ok(serde_json::from_slice::<serde_json::Value>(&b)
            .ok()
            .and_then(|v| v["pushed"].as_str().map(str::to_string))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn keep_file(path: &Path, doc: Option<&[u8]>) -> Result<()> {
    let Some(doc) = doc else {
        return match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        };
    };
    std::fs::create_dir_all(path.parent().expect("a parent"))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, doc)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// `refs/sluice/state/<branch>`, for a branch git may name.
fn state_ref(branch: &str) -> Result<String> {
    if branch.is_empty()
        || branch
            .split('/')
            .any(|c| c.is_empty() || c.starts_with('.'))
    {
        bail!("{branch:?} cannot name a branch's records");
    }
    Ok(format!("refs/sluice/state/{branch}"))
}

/// A run record's lines, when `key` signed it and its statement is a run's.
/// The claims are kept as signed: whether they count is the gate's, by what
/// the policy lets the signer claim
/// (`a-claim-counts-only-when-its-signer-may-make-it`). What the executor
/// held the run to and its grant are read from the statement's `held`
/// alone, and a statement with none reads with no limits and no grant.
fn verify(signer: &str, key: &SignerKey, bytes: &[u8]) -> Result<Vec<ResultLine>> {
    let (s, who) = match key {
        SignerKey::Ssh { allowed, .. } => {
            let envelope: Envelope =
                serde_json::from_slice(bytes).context("not a DSSE envelope")?;
            let who = ssh::verify(&envelope, allowed)?
                .map(|a| a.principal.clone())
                .ok_or_else(|| anyhow!("no key {signer} lists signed it"))?;
            (Statement::from_envelope(&envelope)?, who)
        }
        // A bundle verified against the roots sluice carries, by the
        // signer's workflow and ref; one that does not verify is left out,
        // naming the identity it carried.
        SignerKey::Keyless(identity) => {
            let identity = identity.as_ref().ok_or_else(|| {
                anyhow!("[signers.{signer}] github names no workflow and ref this host can verify")
            })?;
            let bundle = std::str::from_utf8(bytes).context("not a Sigstore bundle")?;
            let statement = crate::profiles::github::keyless::verify(bundle, identity)?;
            let s: Statement = serde_json::from_value(statement)
                .context("the bundle's statement is no run's")
                .and_then(Statement::checked)?;
            let who = s
                .predicate
                .claim
                .clone()
                .unwrap_or_else(|| signer.to_string());
            (s, who)
        }
        // An envelope the listed key signed, under its ARN, verified by the
        // listed half alone; one under another ARN, or that the half does
        // not verify, is left out, naming the key.
        SignerKey::Kms { key, public, .. } => {
            let envelope: Envelope =
                serde_json::from_slice(bytes).context("not a DSSE envelope")?;
            crate::signing::kms::verify(&envelope, key, public)
                .with_context(|| format!("[signers.{signer}] kms names the key {key}"))?;
            let s = Statement::from_envelope(&envelope)?;
            let who = s
                .predicate
                .claim
                .clone()
                .unwrap_or_else(|| signer.to_string());
            (s, who)
        }
    };
    let run = s.predicate;
    let held = run.held.clone().unwrap_or_default();
    Ok(run
        .results
        .iter()
        .map(|r| ResultLine {
            schema: RESULT_SCHEMA.into(),
            at: run.at.clone(),
            kind: if r.replayed {
                ResultKind::Replayed
            } else {
                ResultKind::Ran
            },
            task: r.check.clone(),
            hash: r.key.clone(),
            outcome: r.outcome,
            host: Some(who.clone()),
            executor: Some(Enforced {
                kind: run.claims.executor.clone(),
                confined: run.claims.confined,
                processors: None,
                memory: held.memory,
                network: held.network,
                docker: held.docker,
                grant: held.grant.clone(),
            }),
            branch: run.branch.clone(),
            combination: run.combination.clone(),
            worktree: None,
            // A run on no named system claims none.
            system: Some(run.claims.system.clone()).filter(|s| !s.is_empty()),
            signer: Some(signer.into()),
            took_ms: r.took_ms,
            attempts: r.attempts,
            tests: r.tests.clone(),
            figures: r.figures.clone(),
        })
        .collect())
}

/// The run records of `lines`, each signed with `key`, by the path each is
/// kept at on the signer's ref: the combination, the system, and the
/// record's digest. A replay is signed with the run it came in, as a
/// replay: the signer saw it answered from the cache, and it counts only
/// through a pass signed for its key
/// (`a-replay-counts-only-through-a-trusted-pass-for-its-key`).
fn signed_runs(
    lines: Vec<ResultLine>,
    key: &ssh_key::PrivateKey,
) -> Result<BTreeMap<String, Vec<u8>>> {
    let executor = lines.iter().find_map(|l| l.executor.clone());
    let ran: Vec<ResultLine> = lines
        .into_iter()
        .map(|mut l| {
            if l.executor.is_none() {
                l.executor = executor.clone();
            }
            l
        })
        .collect();
    let mut files = BTreeMap::new();
    for s in statements(&ran) {
        let mut e = s.envelope()?;
        ssh::sign(&mut e, key)?;
        let bytes = serde_json::to_vec(&e)?;
        let path = format!(
            "{}/{}/{}.json",
            s.predicate.combination.0,
            if s.predicate.claims.system.is_empty() {
                "any"
            } else {
                &s.predicate.claims.system
            },
            &sha256_hex(&bytes)[..16]
        );
        files.insert(path, bytes);
    }
    Ok(files)
}

/// What one statement's lines share: their branch, combination, executor
/// kind, confinement, system, and what the executor held them to with
/// its grant.
type RunOf = (String, String, String, bool, String, Option<HeldKey>);

/// A [`Held`] as a key lines are grouped by.
type HeldKey = (Option<u64>, Option<String>, bool, Option<String>);

/// The statements of `lines`, one per run: the lines of one combination on
/// one system by one executor, held to one set of limits under one grant,
/// so results under two grants are never weighed together
/// (`a-keys-results-are-weighed-only-under-one-grant`).
fn statements(lines: &[ResultLine]) -> Vec<Statement> {
    let mut by: BTreeMap<RunOf, Vec<&ResultLine>> = BTreeMap::new();
    for l in lines {
        let e = l.executor.as_ref();
        by.entry((
            l.branch.clone(),
            l.combination.0.clone(),
            e.map(|e| e.kind.clone()).unwrap_or_default(),
            e.is_some_and(|e| e.confined),
            l.system.clone().unwrap_or_default(),
            e.and_then(held_key),
        ))
        .or_default()
        .push(l);
    }
    by.into_iter()
        .map(
            |((branch, combination, executor, confined, system, _), ls)| {
                Statement::of(Run {
                    results: ls
                        .iter()
                        .map(|l| RunResult {
                            check: l.task.clone(),
                            key: l.hash.clone(),
                            outcome: l.outcome,
                            replayed: l.kind == ResultKind::Replayed,
                            files: BTreeMap::new(),
                            took_ms: l.took_ms,
                            attempts: l.attempts,
                            tests: l.tests.clone(),
                            figures: l.figures.clone(),
                        })
                        .collect(),
                    claims: Claims {
                        executor,
                        confined,
                        system,
                    },
                    branch,
                    combination: Rev::new(combination),
                    claim: None,
                    at: ls.iter().map(|l| l.at.clone()).max().unwrap_or_default(),
                    // One held key, so the first line holds it for all.
                    held: ls[0].executor.as_ref().and_then(held_of),
                    pushed: None,
                })
            },
        )
        .collect()
}

/// What `e` held a run to beyond the claims, `None` where it held nothing
/// and named no grant.
fn held_of(e: &Enforced) -> Option<Held> {
    let held = Held {
        memory: e.memory,
        network: e.network,
        docker: e.docker,
        grant: e.grant.clone(),
    };
    (held != Held::default()).then_some(held)
}

fn held_key(e: &Enforced) -> Option<HeldKey> {
    held_of(e).map(|h| {
        (
            h.memory,
            h.network.map(|n| format!("{n:?}")),
            h.docker,
            h.grant,
        )
    })
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl State for RemoteRefs {
    fn lock<'a>(&'a self, branch: &str) -> Result<Option<Box<dyn Guard + 'a>>> {
        self.locks.lock(branch)
    }

    fn wait_lock<'a>(&'a self, branch: &str) -> Result<Box<dyn Guard + 'a>> {
        self.locks.wait_lock(branch)
    }

    /// Pushed only where the copy of the remote's refs lacks the head, and
    /// a push the remote took writes the copy's ref, so a head on the
    /// remote, by this host's push or its last ask, is pushed no more.
    fn publish_head(&self, _branch: &str, head: &Rev) -> Result<()> {
        let name = format!("refs/sluice/heads/{head}");
        if self.pushed.read_ref(&self.fetched(&name))?.is_some() {
            return Ok(());
        }
        let spec = format!("{head}:{name}");
        if let Some(why) = self.push(None, &spec, &name, Some(head.as_str()))?.why() {
            bail!("pushing the head {head} to {} failed: {why}", self.remote());
        }
        self.wrote(&name, head.as_str())
    }

    /// Only a head the copy of the remote's refs holds, by this host's push
    /// or its last ask, is removed, so a round removes each once and a head
    /// never pushed costs no call.
    fn unpublish_head(&self, _branch: &str, head: &Rev) -> Result<()> {
        self.unpublish(&format!("refs/sluice/heads/{head}"))
    }

    /// A host's sign of life, `refs/sluice/hosts/<host>`, rewritten by that
    /// host alone, one write at a time.
    fn beat(&self, host: &str, beat: &[u8]) -> Result<()> {
        let _one = self.beating.locked();
        let blob = self.blob(beat)?;
        let commit = self.commit(
            &BTreeMap::from([("beat.json".to_string(), blob)]),
            None,
            &format!("{host} is alive"),
        )?;
        let name = format!("refs/sluice/hosts/{host}");
        let spec = format!("+{commit}:{name}");
        if let Some(why) = self.push(None, &spec, &name, Some(&commit))?.why() {
            bail!("showing {host} alive on {} failed: {why}", self.remote());
        }
        Ok(())
    }

    /// Every host's last beat: its commit, which changes with every beat,
    /// and its document, as the last ask fetched them, with no fetch.
    fn beats(&self) -> Result<BTreeMap<String, (String, Vec<u8>)>> {
        let prefix = format!("refs/sluice-fetched/{}/hosts/", self.remote());
        let mut out = BTreeMap::new();
        for (host, at) in self.pushed.local().refs_under(&prefix)? {
            let beat = self
                .tree(at.as_str())?
                .remove("beat.json")
                .map(|(_, b)| b)
                .unwrap_or_default();
            out.insert(host, (at.0, beat));
        }
        Ok(out)
    }

    fn observed_beat(&self, host: &str) -> Result<Option<(String, String)>> {
        let path = self.beat_observation(host);
        match std::fs::read(&path) {
            Ok(b) => {
                let v: serde_json::Value = serde_json::from_slice(&b)?;
                Ok(v["marker"]
                    .as_str()
                    .map(str::to_string)
                    .zip(v["at"].as_str().map(str::to_string)))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn observe_beat(&self, host: &str, marker: &str, at: &str) -> Result<()> {
        let path = self.beat_observation(host);
        std::fs::create_dir_all(path.parent().expect("a parent"))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(
            &tmp,
            crate::json::line(&serde_json::json!({"marker": marker, "at": at})),
        )?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }

    /// Pushed only where the copy of the remote's refs lacks the
    /// combination at `rev`, and a push the remote took writes the copy's
    /// ref.
    fn publish_candidate(&self, branch: &str, id: &str, rev: &Rev) -> Result<()> {
        state_ref(branch)?;
        let name = format!("refs/sluice/combinations/{branch}/{id}");
        if self.pushed.read_ref(&self.fetched(&name))?.as_ref() == Some(rev) {
            return Ok(());
        }
        let spec = format!("+{rev}:{name}");
        if let Some(why) = self.push(None, &spec, &name, Some(rev.as_str()))?.why() {
            bail!(
                "opening the combination {id} on {} failed: {why}",
                self.remote()
            );
        }
        self.wrote(&name, rev.as_str())
    }

    /// Only a combination the copy of the remote's refs holds is removed,
    /// so one never pushed costs no call.
    fn unpublish_candidate(&self, branch: &str, id: &str) -> Result<()> {
        self.unpublish(&format!("refs/sluice/combinations/{branch}/{id}"))
    }

    /// An act's ask of the remote, which brings every submitted head and
    /// every combination open to claims.
    fn fetch_work(&self, branch: &str) -> Result<()> {
        state_ref(branch)?;
        self.pushed.ask()
    }

    /// Into the ref the branch's fetch of every candidate fills, so the
    /// two agree; a candidate the remote no longer holds fetches nothing.
    fn fetch_candidate(&self, branch: &str, id: &str) -> Result<()> {
        state_ref(branch)?;
        self.fetch(&format!("refs/sluice/combinations/{branch}/{id}"))?;
        Ok(())
    }

    fn observed(&self, branch: &str) -> Result<Option<(u64, String)>> {
        let path = self.observation(branch)?;
        match std::fs::read(&path) {
            Ok(b) => {
                let v: serde_json::Value = serde_json::from_slice(&b)?;
                Ok(v["version"]
                    .as_u64()
                    .zip(v["at"].as_str().map(str::to_string)))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn observe(&self, branch: &str, version: u64, at: &str) -> Result<()> {
        let path = self.observation(branch)?;
        std::fs::create_dir_all(path.parent().expect("a parent"))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(
            &tmp,
            crate::json::line(&serde_json::json!({"version": version, "at": at})),
        )?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }

    fn held_pushed(&self, branch: &str) -> Result<Option<String>> {
        read_pushed(&self.own_file("held", branch)?)
    }

    fn pool_waits(&self, branch: &str) -> Result<BTreeMap<String, String>> {
        match std::fs::read(self.own_file("pool-waits", branch)?) {
            Ok(b) => Ok(serde_json::from_slice(&b).unwrap_or_default()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(e.into()),
        }
    }

    fn keep_pool_waits(&self, branch: &str, waits: &BTreeMap<String, String>) -> Result<()> {
        let doc = crate::json::line(&serde_json::to_value(waits)?);
        keep_file(
            &self.own_file("pool-waits", branch)?,
            (!waits.is_empty()).then_some(doc.as_bytes()),
        )
    }

    fn note_held_pushed(&self, branch: &str, at: &str) -> Result<()> {
        keep_file(
            &self.own_file("held", branch)?,
            Some(crate::json::line(&serde_json::json!({ "pushed": at })).as_bytes()),
        )
    }

    /// Every branch on the remote reads as last fetched while the
    /// remote's refusal of the last ask stands.
    fn stale(&self, _branch: &str) -> Option<ReadRefused> {
        self.pushed.refusal()
    }

    fn intake_refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.own_file("intake", branch)?) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn keep_intake_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        keep_file(&self.own_file("intake", branch)?, doc)
    }

    fn pool_refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.own_file("pool", branch)?) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn keep_pool_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        keep_file(&self.own_file("pool", branch)?, doc)
    }

    fn refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.refusal_file(branch)?) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn keep_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        let path = self.refusal_file(branch)?;
        let Some(doc) = doc else {
            return match std::fs::remove_file(&path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.into()),
            };
        };
        std::fs::create_dir_all(path.parent().expect("a parent"))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, doc)?;
        std::fs::rename(&tmp, &path)?;
        Ok(())
    }

    fn read(&self, branch: &str) -> Result<Snapshot> {
        Ok(snapshot(self.read_remote(branch)?))
    }

    fn read_held(&self, branch: &str) -> Result<Snapshot> {
        Ok(snapshot(self.read_fetched(branch)?))
    }

    fn read_finished(&self, branch: &str, name: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.read_all_finished(branch)?.remove(name))
    }

    /// As last fetched, with no fetch, as [`State::read_held`] reads.
    fn read_finished_held(&self, branch: &str, name: &str) -> Result<Option<Vec<u8>>> {
        let path = format!("{FINISHED}/{name}");
        Ok(self
            .read_fetched(branch)?
            .files
            .remove(&path)
            .map(|(_, bytes)| bytes))
    }

    fn read_all_finished(&self, branch: &str) -> Result<BTreeMap<String, Vec<u8>>> {
        let r = self.read_remote(branch)?;
        let prefix = format!("{FINISHED}/");
        Ok(r.files
            .into_iter()
            .filter_map(|(p, (_, b))| p.strip_prefix(&prefix).map(|n| (n.to_string(), b)))
            .collect())
    }

    fn write(&self, branch: &str, read_at: u64, changes: Changes) -> Result<Written> {
        let held = self.read.locked().get(branch).cloned();
        let read = match held {
            Some(r) if r.version == read_at => r,
            _ => {
                let r = self.read_remote(branch)?;
                if r.version != read_at {
                    return Ok(Written::Refused);
                }
                r
            }
        };
        let mut files: BTreeMap<String, String> = read
            .files
            .iter()
            .map(|(p, (oid, _))| (p.clone(), oid.clone()))
            .collect();
        for (path, bytes) in &changes.put {
            files.insert(path.clone(), self.blob(bytes)?);
        }
        for (path, bytes) in &changes.append {
            let mut all = read
                .files
                .get(path)
                .map(|(_, b)| b.clone())
                .unwrap_or_default();
            all.extend_from_slice(bytes);
            files.insert(path.clone(), self.blob(&all)?);
        }
        for path in &changes.remove {
            files.remove(path);
        }
        let version = read_at + 1;
        files.insert(
            VERSION.into(),
            self.blob(format!("{version}\n").as_bytes())?,
        );
        let commit = self.commit(&files, None, &format!("{branch} at {version}"))?;
        let name = state_ref(branch)?;
        if !self.push_leased(&commit, &name, read.commit.as_deref())? {
            self.read.locked().remove(branch);
            // The write's own fetch, of the state with every signer's
            // runs, so the next read reads what the remote holds and
            // judges a run's end on its signer's runs as new as it; one
            // that fails leaves the next write to fetch again.
            if let Err(e) = self.fetch_state(&name) {
                tracing::warn!(
                    sluice.branch = branch,
                    "reading {name} again from {} after its write was refused failed: {e:#}",
                    self.remote()
                );
            }
            return Ok(Written::Refused);
        }
        self.read.locked().remove(branch);
        // The state this write left is the state this host holds of the
        // remote, so what it reads with no fetch, the home among it, is
        // what it wrote.
        self.pushed
            .local()
            .write_ref(&self.fetched(&name), &Rev(commit.clone()))?;
        // A submission moved to the finished records has left sluice, and
        // its head with it.
        let prefix = format!("{FINISHED}/");
        for (path, bytes) in &changes.put {
            if !path.starts_with(&prefix) || !path.ends_with(".json") {
                continue;
            }
            let head = serde_json::from_slice::<serde_json::Value>(bytes)
                .ok()
                .and_then(|v| v["head"].as_str().map(str::to_string));
            if let Some(head) = head {
                self.unpublish(&format!("refs/sluice/heads/{head}"))?;
            }
        }
        Ok(Written::Written(version))
    }

    fn branches(&self) -> Result<Vec<String>> {
        self.remote_branches()
    }

    /// The remote's count, one for every branch whose records it holds,
    /// across every host.
    fn allocate_id(&self, _branch: &str) -> Result<u64> {
        let name = "refs/sluice/ids";
        for n in 0..ADD_TRIES {
            let tip = self.tip_for_write(name, n > 0)?;
            let next: u64 = match &tip {
                Some(c) => match self.tree(c)?.get("next") {
                    Some((_, b)) => std::str::from_utf8(b)?.trim().parse()?,
                    None => 1,
                },
                None => 1,
            };
            let files = BTreeMap::from([(
                "next".to_string(),
                self.blob(format!("{}\n", next + 1).as_bytes())?,
            )]);
            let commit = self.commit(&files, None, &format!("next id {}", next + 1))?;
            if self.push_leased(&commit, name, tip.as_deref())? {
                self.wrote(name, &commit)?;
                return Ok(next);
            }
        }
        bail!(
            "taking a submission id on {} was refused {ADD_TRIES} times",
            self.remote()
        )
    }

    /// This host's own replays alone: the profile keeps no signer's key, so
    /// a branch's signed runs are read with [`RemoteRefs::results_with`]
    /// and its own policy's list.
    fn results_for(&self, _: &str, ask: &ResultAsk) -> Result<Vec<u8>> {
        Ok(ask.answer(&self.results_with(&BTreeMap::new())?))
    }

    /// Nothing this host signs counts: with no list, no signed run is
    /// verified here.
    fn verifies_own(&self, _: &str, _: &Rev) -> Result<bool> {
        Ok(false)
    }

    /// Added to `refs/sluice/runs/<signer>` on top of whatever it holds
    /// (`a-signers-run-records-are-only-added-to`).
    fn add_signed(&self, _branch: &str, signer: &str, path: &str, record: &[u8]) -> Result<()> {
        let files = BTreeMap::from([(path.to_string(), record.to_vec())]);
        self.add(
            &format!("refs/sluice/runs/{signer}"),
            &files,
            &format!("sluice: {signer}'s run {path}"),
        )
    }

    /// A run is signed by this host's key and added to its signer's ref; a
    /// replay is kept here alone. With no signing key nothing is recorded,
    /// and the round says so.
    fn record_results(&self, lines: &[u8]) -> Result<()> {
        let lines: Vec<ResultLine> = parse_lines(lines)?;
        if lines.is_empty() {
            return Ok(());
        }
        let Some(signing) = &self.signing else {
            bail!(
                "this host has no signing key, so it records no result on {}: \
                 name one under [signing] in the host's config",
                self.remote()
            );
        };
        let files = signed_runs(lines, &signing.key)?;
        self.add(
            &format!("refs/sluice/runs/{}", signing.signer),
            &files,
            "runs",
        )
    }

    /// The outputs are kept here as `local files` keeps them, and on the
    /// remote for every other host; only the last `KEPT_LOGS` candidates
    /// of the branch keep theirs there.
    fn keep_logs(&self, branch: &str, candidate: &str, logs: &RunLogs) -> Result<RunLogs> {
        let kept = self.own.keep_logs(branch, candidate, logs)?;
        if logs.run.is_none() && logs.tasks.is_empty() {
            return Ok(kept);
        }
        // The run's own output as `run.out`, in the same commit as each
        // task's `<task>.log`.
        let files: BTreeMap<String, Vec<u8>> = logs
            .run
            .iter()
            .map(|text| (RUN_LOG.to_string(), text.clone().into_bytes()))
            .chain(logs.tasks.iter().map(|l| {
                (
                    format!("{}.log", l.task.replace('/', "_")),
                    l.text.clone().into_bytes(),
                )
            }))
            .collect();
        let name = format!("refs/sluice/logs/{branch}/{candidate}");
        let mut blobs = BTreeMap::new();
        for (p, b) in &files {
            blobs.insert(p.clone(), self.blob(b)?);
        }
        let commit = self.commit(&blobs, None, &format!("logs of {candidate}"))?;
        let spec = format!("+{commit}:{name}");
        if let Some(why) = self.push(None, &spec, &name, Some(&commit))?.why() {
            bail!(
                "keeping {candidate}'s logs on {} failed: {why}",
                self.remote()
            );
        }
        let listed = self.pushed.remote_git(Call::List {
            patterns: &[&format!("refs/sluice/logs/{branch}/*")],
        })?;
        let mut names: Vec<String> = String::from_utf8_lossy(&listed.stdout)
            .lines()
            .filter_map(|l| l.split('\t').nth(1).map(str::to_string))
            .filter(|n| log_kind(n.rsplit('/').next().unwrap_or_default()) == log_kind(candidate))
            .collect();
        // Candidates are numbered in order of forming: the oldest go, of
        // this one's kind.
        names.sort_by_key(|n| {
            n.rsplit('/')
                .next()
                .and_then(|c| {
                    c.trim_start_matches(|l: char| l.is_ascii_alphabetic())
                        .split('-')
                        .next()?
                        .parse::<u64>()
                        .ok()
                })
                .unwrap_or(0)
        });
        let excess = names.len().saturating_sub(KEPT_LOGS);
        let gone: BTreeSet<&String> = names.iter().take(excess).collect();
        for n in gone {
            self.delete(n)?;
        }
        Ok(kept)
    }

    fn progress(&self, branch: &str) -> Result<BTreeMap<String, Vec<TaskProgress>>> {
        self.own.progress(branch)
    }

    fn put_progress(
        &self,
        branch: &str,
        candidate: &str,
        tasks: Option<&[TaskProgress]>,
    ) -> Result<()> {
        self.own
            .put_progress_under(&self.locks, branch, candidate, tasks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::github::keyless::Identity;
    use sluice_seams::{Outcome, TaskLog};

    const KMS_KEY: &str =
        "arn:aws:kms:us-east-1:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab";

    /// `key`'s public half as a policy lists a key service's: the base64
    /// of its DER SubjectPublicKeyInfo.
    fn kms_public(key: &p256::ecdsa::SigningKey) -> String {
        use base64::Engine as _;
        const PREFIX: &[u8] = &[
            0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06,
            0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
        ];
        let point = key.verifying_key().to_encoded_point(false);
        base64::engine::general_purpose::STANDARD.encode([PREFIX, point.as_bytes()].concat())
    }

    /// A pool's run record of `cli:build`, claimed by `claim`, signed under
    /// [`KMS_KEY`] by `key` with a high S, as a key service may sign.
    fn kms_record(key: &p256::ecdsa::SigningKey, claim: &str) -> Vec<u8> {
        use p256::ecdsa::signature::hazmat::PrehashSigner as _;
        let statement = Statement::of(Run {
            results: vec![RunResult {
                check: "cli:build".into(),
                key: "cli-build-key".into(),
                outcome: Outcome::Pass,
                replayed: false,
                files: BTreeMap::new(),
                took_ms: Some(1_000),
                attempts: Some(1),
                tests: None,
                figures: Default::default(),
            }],
            claims: Claims {
                executor: "codebuild".into(),
                confined: false,
                system: "linux-x64".into(),
            },
            branch: "main".into(),
            combination: Rev::new("c0ffee"),
            claim: Some(claim.into()),
            at: "2026-11-16T12:00:00Z".into(),
            held: None,
            pushed: None,
        });
        let envelope = crate::signing::kms::envelope_of(&statement, KMS_KEY, |digest| {
            let sig: p256::ecdsa::Signature = key.sign_prehash(digest).unwrap();
            let low = sig.normalize_s().unwrap_or(sig);
            let (r, s) = low.split_scalars();
            let high = p256::ecdsa::Signature::from_scalars(r, -s).unwrap();
            Ok(high.to_der().as_bytes().to_vec())
        })
        .unwrap();
        serde_json::to_vec(&envelope).unwrap()
    }

    /// `a-run-counts-only-through-a-signer-the-gate-trusts`,
    /// `no-host-signs-as-a-key-service-signer`: a `kms` signer's record,
    /// signed by the listed key with a high S, reads as signed by the
    /// signer and claimed by its pool's job, verified by the public half
    /// the policy lists alone, so no key service is reached; and the signer
    /// lists no host's SSH key.
    #[test]
    fn a_kms_record_verifies_by_the_listed_half_alone() {
        let key = p256::ecdsa::SigningKey::random(&mut rand_core::OsRng);
        let signer = SignerKey::kms(KMS_KEY, &kms_public(&key)).unwrap();
        let read = verify("codebuild", &signer, &kms_record(&key, "pool/codebuild/4")).unwrap();
        assert_eq!(read.len(), 1, "{read:?}");
        let l = &read[0];
        assert_eq!((l.task.as_str(), l.outcome), ("cli:build", Outcome::Pass));
        assert_eq!(l.signer.as_deref(), Some("codebuild"));
        assert_eq!(l.host.as_deref(), Some("pool/codebuild/4"));
        assert_eq!(l.system.as_deref(), Some("linux-x64"));
        assert!(!signer.lists(ssh_key().public_key()));
    }

    /// `a-run-counts-only-through-a-signer-the-gate-trusts`: a record under
    /// the listed ARN that another P-256 key signed counts for nothing, and
    /// why names the signer and the key; one the listed key signed under
    /// another ARN counts for nothing either.
    #[test]
    fn a_kms_record_by_another_key_counts_for_nothing() {
        let (listed, other) = (
            p256::ecdsa::SigningKey::random(&mut rand_core::OsRng),
            p256::ecdsa::SigningKey::random(&mut rand_core::OsRng),
        );
        let signer = SignerKey::kms(KMS_KEY, &kms_public(&listed)).unwrap();
        let why = format!(
            "{:#}",
            verify(
                "codebuild",
                &signer,
                &kms_record(&other, "pool/codebuild/4")
            )
            .unwrap_err()
        );
        assert!(
            why.contains("[signers.codebuild]")
                && why.contains(KMS_KEY)
                && why.contains("does not verify"),
            "{why}"
        );
        let elsewhere = String::from_utf8(kms_record(&listed, "pool/codebuild/5"))
            .unwrap()
            .replace(KMS_KEY, "arn:aws:kms:us-east-1:111122223333:key/another");
        let why = format!(
            "{:#}",
            verify("codebuild", &signer, elsewhere.as_bytes()).unwrap_err()
        );
        assert!(
            why.contains("[signers.codebuild]") && why.contains("key/another"),
            "{why}"
        );
    }

    /// A result of `task` on `main`'s combination `c0ffee`, run by a
    /// confined container on `linux-x64`.
    fn ran(task: &str, outcome: Outcome) -> ResultLine {
        ResultLine {
            schema: RESULT_SCHEMA.into(),
            at: "2026-10-19T12:00:00Z".into(),
            kind: ResultKind::Ran,
            task: task.into(),
            hash: format!("{task}-key"),
            outcome,
            host: Some("box".into()),
            executor: Some(Enforced {
                kind: "container".into(),
                confined: true,
                processors: None,
                memory: None,
                network: None,
                docker: false,
                grant: None,
            }),
            branch: "main".into(),
            combination: Rev::new("c0ffee"),
            worktree: None,
            system: Some("linux-x64".into()),
            signer: None,
            took_ms: None,
            attempts: None,
            tests: None,
            figures: Default::default(),
        }
    }

    fn ssh_key() -> ssh_key::PrivateKey {
        ssh_key::PrivateKey::random(&mut rand_core::OsRng, ssh_key::Algorithm::Ed25519).unwrap()
    }

    /// `key`'s public half as a policy lists it for `principal`.
    fn listed(principal: &str, key: &ssh_key::PrivateKey) -> SignerKey {
        SignerKey::ssh(&format!(
            "{principal} {}",
            key.public_key().to_openssh().unwrap()
        ))
        .unwrap()
    }

    /// Every line of every record of `files`, as `signer` listed as `key`
    /// reads it.
    fn read(files: &BTreeMap<String, Vec<u8>>, key: &SignerKey) -> Result<Vec<ResultLine>> {
        let mut out = Vec::new();
        for bytes in files.values() {
            out.extend(verify("box", key, bytes)?);
        }
        out.sort_by(|a, b| a.task.cmp(&b.task));
        Ok(out)
    }

    /// `a-run-counts-only-through-a-signer-the-gate-trusts`: a host signs
    /// its runs; they read verified, by the signer, named by the principal
    /// its key is listed under, a replay signed with its run, as a replay;
    /// and a record no listed key signed counts as nothing.
    #[test]
    fn signed_runs_are_read_verified_by_the_listed_key() {
        let (key, stranger) = (ssh_key(), ssh_key());
        let mut replay = ran("c:test", Outcome::Pass);
        replay.kind = ResultKind::Replayed;
        replay.host = None;
        replay.executor = None;
        let files = signed_runs(
            vec![
                ran("a:test", Outcome::Pass),
                ran("b:test", Outcome::Fail),
                replay,
            ],
            &key,
        )
        .unwrap();
        assert_eq!(files.len(), 1, "one run: {:?}", files.keys());
        assert!(files.keys().all(|p| p.starts_with("c0ffee/linux-x64/")));
        let lines = read(&files, &listed("exec@build-1", &key)).unwrap();
        let seen: Vec<(&str, ResultKind, Outcome)> = lines
            .iter()
            .map(|l| (l.task.as_str(), l.kind, l.outcome))
            .collect();
        assert_eq!(
            seen,
            [
                ("a:test", ResultKind::Ran, Outcome::Pass),
                ("b:test", ResultKind::Ran, Outcome::Fail),
                ("c:test", ResultKind::Replayed, Outcome::Pass),
            ]
        );
        assert!(lines.iter().all(|l| l.signer.as_deref() == Some("box")
            && l.host.as_deref() == Some("exec@build-1")
            && l.system.as_deref() == Some("linux-x64")
            && l.executor.as_ref().is_some_and(|e| e.confined)));
        assert!(read(&files, &listed("other", &stranger)).is_err());
    }

    /// run-signing's "A run that names its files counts as the same run
    /// without them": a signed run that names a file and says it pushed it
    /// reads line for line as the same run signed with neither, and so does
    /// one that says it did not push it.
    #[test]
    fn a_run_that_names_its_files_counts_as_one_that_names_none() {
        // The key that signed the example alone, as a policy lists it.
        let example = SignerKey::ssh(
            "exec@build-1 ssh-ed25519 \
             AAAAC3NzaC1lZDI1NTE5AAAAIKsPoRE1n3H/52LTPidFwYDcHGgPs2xXBYxBVWai5Qp6",
        )
        .unwrap();
        let signed = crate::signing::statement::tests::SIGNED_RUN.as_bytes();
        let lines = verify("box", &example, signed).unwrap();
        let seen: Vec<(&str, ResultKind, Outcome)> = lines
            .iter()
            .map(|l| (l.task.as_str(), l.kind, l.outcome))
            .collect();
        assert_eq!(
            seen,
            [
                ("cli:build", ResultKind::Ran, Outcome::Pass),
                ("cli:lint", ResultKind::Ran, Outcome::Pass),
                ("cli:test", ResultKind::Ran, Outcome::Fail),
                ("site:archive", ResultKind::Replayed, Outcome::Pass),
            ]
        );

        let envelope: Envelope = serde_json::from_slice(signed).unwrap();
        let run = Statement::from_envelope(&envelope).unwrap().predicate;
        assert_eq!(run.pushed, Some(true));
        let key = ssh_key();
        let read = |run: Run| {
            let mut e = Statement::of(run).envelope().unwrap();
            ssh::sign(&mut e, &key).unwrap();
            let bytes = serde_json::to_vec(&e).unwrap();
            verify("box", &listed("exec@build-1", &key), &bytes).unwrap()
        };
        let mut none = run.clone();
        none.pushed = None;
        for r in &mut none.results {
            r.files.clear();
        }
        assert_eq!(lines, read(none));
        let unpushed = Run {
            pushed: Some(false),
            ..run
        };
        assert_eq!(lines, read(unpushed));
    }

    /// `a-keys-results-are-weighed-only-under-one-grant`: one combination's
    /// results run under two grants, held to `network = "localhost"` and
    /// the container engine, are signed as two statements, and each reads
    /// back with those limits and the grant it was run under.
    #[test]
    fn a_signed_runs_grant_is_read_from_its_statement() {
        let key = ssh_key();
        let under = |task: &str, grant: &str| {
            let mut l = ran(task, Outcome::Pass);
            l.executor = Some(Enforced {
                network: Some(sluice_seams::Network::Localhost),
                docker: true,
                grant: Some(grant.into()),
                ..l.executor.unwrap()
            });
            l
        };
        let files = signed_runs(
            vec![
                under("a:test", "sb1:g1"),
                under("b:test", "sb1:g2"),
                under("c:test", "sb1:g1"),
            ],
            &key,
        )
        .unwrap();
        assert_eq!(files.len(), 2, "{:?}", files.keys());
        let held: Vec<(String, Option<sluice_seams::Network>, bool, Option<String>)> =
            read(&files, &listed("box", &key))
                .unwrap()
                .into_iter()
                .map(|l| {
                    let e = l.executor.unwrap();
                    (l.task, e.network, e.docker, e.grant)
                })
                .collect();
        let localhost = Some(sluice_seams::Network::Localhost);
        assert_eq!(
            held,
            [
                ("a:test".into(), localhost, true, Some("sb1:g1".into())),
                ("b:test".into(), localhost, true, Some("sb1:g2".into())),
                ("c:test".into(), localhost, true, Some("sb1:g1".into())),
            ]
        );
    }

    /// A bundle of the public-good instance, issued to prefix-dev's
    /// workflow `action.yaml` on its `main`, its statement a conda
    /// package's: the recorded one the forge tests read.
    const PUBLIC_GOOD: &str = include_str!("../../tests/profiles/forge/public-good.sigstore.json");

    /// `a-run-counts-only-through-a-signer-the-gate-trusts`: a `github`
    /// signer lists a pool's job, which holds no key, so its job may claim,
    /// and one whose table or remote names no workflow lists nothing; a
    /// bundle issued to another workflow is left out, naming the identity
    /// it carried; one issued to the signer's own workflow that holds no
    /// run's statement counts for nothing; and a signer with no identity
    /// verifies nothing.
    #[test]
    fn a_github_signers_record_counts_only_from_its_own_workflow() {
        let ours = SignerKey::Keyless(Some(Identity::workflow(
            "acme",
            "widgets",
            ".github/workflows/sluice.yml",
            "refs/heads/main",
        )));
        let key = ssh_key::PrivateKey::random(&mut rand_core::OsRng, ssh_key::Algorithm::Ed25519)
            .unwrap();
        assert!(ours.lists(key.public_key()));
        assert!(!SignerKey::Keyless(None).lists(key.public_key()));

        let said = format!(
            "{:#}",
            verify("forge", &ours, PUBLIC_GOOD.as_bytes()).unwrap_err()
        );
        assert!(
            said.contains(
                "prefix-dev/sigstore-example/.github/workflows/action.yaml@refs/heads/main"
            ),
            "the identity it carried: {said}"
        );

        let theirs = SignerKey::Keyless(Some(Identity::workflow(
            "prefix-dev",
            "sigstore-example",
            ".github/workflows/action.yaml",
            "refs/heads/main",
        )));
        let said = format!(
            "{:#}",
            verify("forge", &theirs, PUBLIC_GOOD.as_bytes()).unwrap_err()
        );
        assert!(
            said.contains("the bundle's statement is no run's"),
            "{said}"
        );

        let said = format!(
            "{:#}",
            verify("forge", &SignerKey::Keyless(None), PUBLIC_GOOD.as_bytes()).unwrap_err()
        );
        assert!(
            said.contains("[signers.forge] github names no workflow and ref"),
            "{said}"
        );
    }

    use crate::profiles::local_files::LocalFiles;
    use crate::profiles::local_refs::LocalRefs;
    use crate::profiles::pushed_refs::fake::World;
    use crate::scratch_repo::ScratchRepo;
    use sluice_core::records::RecordedTests;
    use sluice_seams::read_refused;

    /// A world whose `origin` holds `main`, and two hosts' clones of it.
    fn two_hosts(kit: &weir_resident::kit::Kit, name: &str) -> (World, ScratchRepo, ScratchRepo) {
        let world = World::new(kit, name, &[("README", "scratch\n")]);
        let (a, b) = (world.clone("a"), world.clone("b"));
        (world, a, b)
    }

    /// `repo`'s records of `origin` through the world's way, signing as
    /// the signer `signing` names with its key, where it names one.
    fn host(
        world: &World,
        repo: &ScratchRepo,
        signing: Option<(&str, ssh_key::PrivateKey)>,
    ) -> RemoteRefs {
        RemoteRefs::new(
            &repo.git_dir(),
            Arc::new(world.pushed(repo)),
            signing.map(|(signer, key)| Signing {
                signer: signer.into(),
                key,
            }),
        )
    }

    fn put(files: &[(&str, &str)]) -> Changes {
        Changes {
            put: files
                .iter()
                .map(|(p, b)| (p.to_string(), b.as_bytes().to_vec()))
                .collect(),
            ..Changes::default()
        }
    }

    fn lines(ls: &[ResultLine]) -> Vec<u8> {
        ls.iter().flat_map(to_line).collect()
    }

    /// The revision `repo`'s ref `name` holds.
    fn ref_at(repo: &ScratchRepo, name: &str) -> Option<Rev> {
        LocalRefs::open(repo.path())
            .unwrap()
            .read_ref(name)
            .unwrap()
    }

    /// An identity of the test's own: it reaches each remote at its own
    /// address and names `a fake <fake@identity.invalid>` as the author of
    /// what it pushes.
    struct Named;

    impl crate::identity::Identity for Named {
        fn name(&self) -> String {
            "a fake identity".into()
        }

        fn url(&self, remote_url: &str) -> Option<String> {
            Some(remote_url.into())
        }

        fn credentials(&self, _url: &str) -> Result<crate::identity::Credentials> {
            Ok(crate::identity::Credentials {
                username: "x-fake".into(),
                password: "tok".into(),
                about: "the fake's token".into(),
            })
        }

        fn renew(&self, url: &str, _refused: &str) -> Result<crate::identity::Credentials> {
            self.credentials(url)
        }

        fn author(&self, _url: &str) -> Result<crate::identity::Author> {
            Ok(crate::identity::Author {
                name: "a fake".into(),
                email: "fake@identity.invalid".into(),
            })
        }
    }

    /// Who wrote the commit `origin`'s ref `name` holds, and who committed
    /// it.
    fn written_by(world: &World, name: &str) -> (String, String) {
        let at = world.on_origin(name).expect("the ref is on origin");
        let id = gix::ObjectId::from_hex(at.as_str().as_bytes()).unwrap();
        let commit = world.origin.repo.find_commit(id).unwrap();
        let who = |s: gix::actor::SignatureRef<'_>| format!("{} <{}>", s.name, s.email);
        (
            who(commit.author().unwrap()),
            who(commit.committer().unwrap()),
        )
    }

    /// A branch's state written by a host that reaches the remote as an
    /// identity is a commit naming the identity's author as its author
    /// and committer, and one written by a host with its own credentials
    /// names sluice.
    #[test]
    fn a_records_commit_names_whoever_pushes_it() {
        crate::in_kit(|kit, _| {
            let (world, a, b) = two_hosts(&kit, "rr-author");
            let named = RemoteRefs::new(
                &a.git_dir(),
                Arc::new(world.pushed_as(&a, Some(Arc::new(Named)))),
                None,
            );
            assert_eq!(
                named
                    .write("main", 0, put(&[("branch.json", "{}\n")]))
                    .unwrap(),
                Written::Written(1)
            );
            let fake = "a fake <fake@identity.invalid>".to_string();
            assert_eq!(
                written_by(&world, "refs/sluice/state/main"),
                (fake.clone(), fake)
            );
            let own = host(&world, &b, None);
            own.fetch_work("main").unwrap();
            assert_eq!(
                own.write("main", 1, put(&[("branch.json", "{\"b\":1}\n")]))
                    .unwrap(),
                Written::Written(2)
            );
            let sluice = "sluice <sluice@localhost>".to_string();
            assert_eq!(
                written_by(&world, "refs/sluice/state/main"),
                (sluice.clone(), sluice)
            );
        })
    }

    /// `a-records-write-is-all-or-nothing-from-the-version-it-read`: the
    /// state is one ref on the remote, read from any host once it asked,
    /// its version apart from its files; of two writes from one version
    /// exactly one is written, the other's write fetching it again, and
    /// the branch is listed.
    #[test]
    fn two_hosts_write_one_version_and_one_is_refused() {
        crate::in_kit(|kit, _| {
            let (world, a, b) = two_hosts(&kit, "rr-write");
            let (ha, hb) = (host(&world, &a, None), host(&world, &b, None));
            let empty = ha.read("main").unwrap();
            assert_eq!((empty.version, empty.files.len()), (0, 0));
            {
                let _g = ha.lock("main").unwrap().unwrap();
                assert_eq!(
                    ha.write("main", 0, put(&[("branch.json", "{}\n")]))
                        .unwrap(),
                    Written::Written(1)
                );
            }
            hb.fetch_work("main").unwrap();
            let seen = hb.read("main").unwrap();
            assert_eq!(seen.version, 1);
            assert_eq!(seen.files["branch.json"], b"{}\n");
            assert!(!seen.files.contains_key("version"));
            let at_a = ha.read("main").unwrap().version;
            let at_b = hb.read("main").unwrap().version;
            let wa = ha
                .write("main", at_a, put(&[("branch.json", "{\"a\":1}\n")]))
                .unwrap();
            let wb = hb
                .write("main", at_b, put(&[("branch.json", "{\"b\":1}\n")]))
                .unwrap();
            assert_eq!((wa, wb), (Written::Written(2), Written::Refused));
            assert_eq!(
                hb.read("main").unwrap().files["branch.json"],
                b"{\"a\":1}\n"
            );
            assert_eq!(ha.branches().unwrap(), ["main"]);
        })
    }

    /// `a-host-fetches-only-for-an-act-even-under-load@c0d95988d7a2`: a
    /// round, which holds its branch's lock, reads the branch's state as
    /// the last ask fetched it, or as it wrote it, and fetches nothing; its
    /// write is leased on what it read, so a write another host made
    /// meanwhile refuses it, and fetches the state again as a part of the
    /// write; the next round reads what the last ask fetched.
    #[test]
    fn a_round_reads_the_state_as_last_asked() {
        crate::in_kit(|kit, _| {
            let (world, a, b) = two_hosts(&kit, "rr-round");
            let (ha, hb) = (host(&world, &a, None), host(&world, &b, None));
            assert_eq!(
                hb.write("main", 0, put(&[("branch.json", "{}\n")]))
                    .unwrap(),
                Written::Written(1)
            );
            ha.fetch_work("main").unwrap();
            let round = ha.lock("main").unwrap().unwrap();
            assert_eq!(ha.read("main").unwrap().version, 1);
            assert_eq!(
                hb.write("main", 1, put(&[("branch.json", "{\"b\":1}\n")]))
                    .unwrap(),
                Written::Written(2)
            );
            let fetches = world.remotes.made("fetch");
            assert_eq!(ha.read("main").unwrap().version, 1, "read as fetched");
            assert_eq!(world.remotes.made("fetch"), fetches, "no fetch");
            assert_eq!(
                ha.write("main", 1, put(&[("branch.json", "{\"a\":1}\n")]))
                    .unwrap(),
                Written::Refused
            );
            assert_eq!(world.remotes.made("fetch"), fetches + 1, "the write's own");
            let again = ha.read("main").unwrap();
            assert_eq!(again.version, 2, "fetched again by the refused write");
            assert_eq!(
                ha.write("main", 2, put(&[("branch.json", "{\"a\":2}\n")]))
                    .unwrap(),
                Written::Written(3)
            );
            let own = ha.read("main").unwrap();
            assert_eq!(own.version, 3);
            assert_eq!(own.files["branch.json"], b"{\"a\":2}\n");
            drop(round);
            hb.fetch_work("main").unwrap();
            assert_eq!(
                hb.write("main", 3, put(&[("branch.json", "{\"b\":2}\n")]))
                    .unwrap(),
                Written::Written(4)
            );
            let _next = ha.lock("main").unwrap().unwrap();
            assert_eq!(ha.read("main").unwrap().version, 3, "as last asked");
            super::super::fetches::floor_passes();
            ha.fetch_work("main").unwrap();
            assert_eq!(ha.read("main").unwrap().version, 4, "the next ask");
        })
    }

    /// A log is appended to, and a finished record is kept beside the live
    /// ones, never read with them.
    #[test]
    fn appends_and_finished_records_keep_their_places() {
        crate::in_kit(|kit, _| {
            let (world, a, _b) = two_hosts(&kit, "rr-append");
            let h = host(&world, &a, None);
            let mut c = put(&[(".finished/7.json", "{\"id\":7}\n")]);
            c.append.insert("log.jsonl".into(), b"one\n".to_vec());
            assert_eq!(h.write("bolt/x", 0, c).unwrap(), Written::Written(1));
            let mut c = Changes::default();
            c.append.insert("log.jsonl".into(), b"two\n".to_vec());
            assert_eq!(h.write("bolt/x", 1, c).unwrap(), Written::Written(2));
            let snap = h.read("bolt/x").unwrap();
            assert_eq!(snap.files["log.jsonl"], b"one\ntwo\n");
            assert!(!snap.files.keys().any(|k| k.starts_with('.')));
            assert_eq!(
                h.read_finished("bolt/x", "7.json").unwrap().unwrap(),
                b"{\"id\":7}\n"
            );
        })
    }

    /// A write putting a finished record that is there replaces it, read
    /// back as written by name and with the rest, on another host too, and
    /// the live index is left as it was.
    #[test]
    fn a_finished_record_put_again_replaces_it_and_leaves_the_index() {
        crate::in_kit(|kit, _| {
            let (world, a, b) = two_hosts(&kit, "rr-finished-again");
            let (ha, hb) = (host(&world, &a, None), host(&world, &b, None));
            let index = "{\"id\":5,\"state\":\"landed\",\"worktree\":\"unit/a\"}\n";
            let mut c = put(&[(".finished/5.json", "{\"id\":5}\n")]);
            c.append
                .insert("finished.jsonl".into(), index.as_bytes().to_vec());
            assert_eq!(ha.write("bolt/x", 0, c).unwrap(), Written::Written(1));
            let delivered = "{\"id\":5,\"delivered\":\"2026-10-28T09:00:00Z\"}\n";
            let mut c = put(&[(".finished/5.json", delivered)]);
            c.append.insert("log.jsonl".into(), b"delivered\n".to_vec());
            assert_eq!(ha.write("bolt/x", 1, c).unwrap(), Written::Written(2));
            hb.fetch_work("main").unwrap();
            for h in [&ha, &hb] {
                assert_eq!(
                    h.read_finished("bolt/x", "5.json").unwrap().unwrap(),
                    delivered.as_bytes()
                );
                let all = h.read_all_finished("bolt/x").unwrap();
                assert_eq!(all.keys().collect::<Vec<_>>(), ["5.json"]);
                assert_eq!(all["5.json"], delivered.as_bytes());
                assert_eq!(
                    h.read("bolt/x").unwrap().files["finished.jsonl"],
                    index.as_bytes()
                );
            }
        })
    }

    /// `each-host-reads-a-shared-branchs-records-while-another-is-unreachable`:
    /// an ask the remote refuses leaves the state last fetched, and says
    /// why: the remote, what the ask asked and git's words; the records'
    /// other asks within the wait are refused reads too, and the next ask
    /// that reaches the remote after the wait is current again.
    #[test]
    fn a_refused_ask_is_stale_with_why() {
        crate::in_kit(|kit, _| {
            let (world, a, _b) = two_hosts(&kit, "rr-refused");
            let h = host(&world, &a, None);
            {
                let _g = h.lock("main").unwrap().unwrap();
                h.write("main", 0, put(&[("branch.json", "{}\n")])).unwrap();
            }
            h.fetch_work("main").unwrap();
            assert_eq!(h.read("main").unwrap().version, 1);
            assert_eq!(h.stale("main"), None);
            let aside = world.origin.path().with_extension("aside");
            std::fs::rename(world.origin.path(), &aside).unwrap();
            super::super::fetches::floor_passes();
            let asked = h.fetch_work("main");
            let last = h.read("main").map(|s| s.version);
            let stale = h.stale("main");
            let again = h.fetch_work("main");
            std::fs::rename(&aside, world.origin.path()).unwrap();
            assert_eq!(last.unwrap(), 1, "the state last fetched");
            let stale = stale.expect("a stale read");
            assert_eq!(stale.remote, "origin");
            assert_eq!(stale.asked, "every branch and sluice's records");
            assert!(
                stale
                    .said
                    .contains("does not appear to be a git repository"),
                "{stale:?}"
            );
            for (e, said) in [(asked, "the ask's refusal"), (again, "the wait's refusal")] {
                let e = e.unwrap_err();
                let refused = read_refused(&e).expect("a refused read");
                assert_eq!(refused, &stale, "{said}");
            }
            assert_eq!(h.read("main").unwrap().version, 1);
            super::super::fetches::floor_passes();
            h.fetch_work("main").unwrap();
            assert_eq!(h.stale("main"), None);
        })
    }

    /// This host's refusal of a branch's remote is kept beside what it
    /// observed, replaced and removed whole, by either profile; it is never
    /// a branch's records.
    #[test]
    fn each_profile_keeps_a_refusal_beside_the_records() {
        crate::in_kit(|kit, _| {
            let (world, a, _b) = two_hosts(&kit, "rr-kept");
            let h = host(&world, &a, None);
            let local = LocalFiles::new(&a.git_dir());
            {
                let _g = local.lock("bolt/x").unwrap().unwrap();
                local
                    .write("bolt/x", 0, put(&[("branch.json", "{}\n")]))
                    .unwrap();
            }
            let at = [
                a.git_dir().join("sluice-remote/origin/refused/bolt/x.json"),
                a.git_dir().join("sluice/.refused/bolt/x.json"),
            ];
            for (s, at) in [(&h as &dyn State, &at[0]), (&local, &at[1])] {
                assert_eq!(s.refusal("bolt/x").unwrap(), None);
                s.keep_refusal("bolt/x", Some(b"{\"rounds\":1}\n")).unwrap();
                assert_eq!(std::fs::read(at).unwrap(), b"{\"rounds\":1}\n");
                s.keep_refusal("bolt/x", Some(b"{\"rounds\":2}\n")).unwrap();
                assert_eq!(
                    s.refusal("bolt/x").unwrap().as_deref(),
                    Some(&b"{\"rounds\":2}\n"[..])
                );
                s.keep_refusal("main", Some(b"{}\n")).unwrap();
                s.keep_refusal("bolt/x", None).unwrap();
                assert_eq!(s.refusal("bolt/x").unwrap(), None);
                assert!(!at.exists());
                s.keep_refusal("bolt/x", None).unwrap();
            }
            assert_eq!(local.branches().unwrap(), ["bolt/x"]);
            assert!(!local
                .read("bolt/x")
                .unwrap()
                .files
                .keys()
                .any(|k| k.contains("refused")));
        })
    }

    /// run-claims' "A run waits a pool's usual start before the pool takes
    /// it", as the lead's store keeps its waits: what a lead keeps of when
    /// it began to wait for each run is in its own files alone, read back
    /// whole and replaced whole, kept by a host process that starts again,
    /// and never another host's, so a new lead measures afresh ("A new
    /// lead"); an empty keep removes it, and a branch in this host's own
    /// files keeps none, having no pools.
    #[test]
    fn a_leads_waits_before_a_pool_are_its_own() {
        crate::in_kit(|kit, _| {
            let (world, a, b) = two_hosts(&kit, "rr-pool-waits");
            let waits = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
                pairs
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect()
            };
            let lead = host(&world, &a, None);
            assert!(lead.pool_waits("main").unwrap().is_empty());
            let first = waits(&[("c1/run-1", "2026-12-16T12:00:00Z")]);
            lead.keep_pool_waits("main", &first).unwrap();
            let at = a
                .git_dir()
                .join("sluice-remote/origin/pool-waits/main.json");
            assert!(at.exists());
            // Its host process starts again and reads what it kept.
            assert_eq!(host(&world, &a, None).pool_waits("main").unwrap(), first);
            // Replaced whole.
            let next = waits(&[
                ("c1/run-2", "2026-12-16T12:00:40Z"),
                ("c2/run-1", "2026-12-16T12:01:00Z"),
            ]);
            lead.keep_pool_waits("main", &next).unwrap();
            assert_eq!(lead.pool_waits("main").unwrap(), next);
            assert!(lead.pool_waits("bolt/x").unwrap().is_empty());
            // A new lead on another host measures from its own first sight.
            assert!(host(&world, &b, None)
                .pool_waits("main")
                .unwrap()
                .is_empty());
            // Never the branch's records.
            assert!(!lead
                .read("main")
                .unwrap()
                .files
                .keys()
                .any(|k| k.contains("wait")));
            lead.keep_pool_waits("main", &BTreeMap::new()).unwrap();
            assert!(!at.exists());
            assert!(lead.pool_waits("main").unwrap().is_empty());
            // A branch in this host's own files has no pools to wait for.
            let local = LocalFiles::new(&a.git_dir());
            local.keep_pool_waits("bolt/x", &first).unwrap();
            assert!(local.pool_waits("bolt/x").unwrap().is_empty());
        })
    }

    /// Submission ids are numbered once across every host, whichever branch
    /// takes one.
    #[test]
    fn ids_are_numbered_once_across_hosts() {
        crate::in_kit(|kit, _| {
            let (world, a, b) = two_hosts(&kit, "rr-ids");
            let (ha, hb) = (host(&world, &a, None), host(&world, &b, None));
            assert_eq!(ha.allocate_id("main").unwrap(), 1);
            assert_eq!(hb.allocate_id("bolt/x").unwrap(), 2);
            assert_eq!(ha.allocate_id("main").unwrap(), 3);
        })
    }

    /// A statement verified with one branch's key for a signer is not read
    /// as verified when another branch's key for that signer is asked, in
    /// the same profile, and is again when the first is.
    #[test]
    fn a_statement_verified_with_one_key_is_unverified_with_another() {
        crate::in_kit(|kit, _| {
            let (world, a, b) = two_hosts(&kit, "rr-two-keys");
            let (key_a, key_b) = (ssh_key(), ssh_key());
            host(&world, &a, Some(("box", key_a.clone())))
                .record_results(&lines(&[ran("a:test", Outcome::Pass)]))
                .unwrap();
            let h = host(&world, &b, None);
            h.fetch_work("main").unwrap();
            let read = |signers: &BTreeMap<String, SignerKey>| -> Vec<String> {
                parse_lines::<ResultLine>(&h.results_with(signers).unwrap())
                    .unwrap()
                    .into_iter()
                    .map(|l| l.task)
                    .collect()
            };
            let with_a = BTreeMap::from([("box".into(), listed("box", &key_a))]);
            let with_b = BTreeMap::from([("box".into(), listed("box", &key_b))]);
            assert_eq!(read(&with_a), ["a:test"]);
            assert!(
                read(&with_b).is_empty(),
                "verified with key A, asked with B"
            );
            assert_eq!(read(&with_a), ["a:test"]);
        })
    }

    /// A failed result's tests are signed with its outcome: a host signs a
    /// run whose `app:test` failed with `app::cli::totals_add_up` failed,
    /// and another host reads the branch's results back with that test
    /// among the line's failed tests; a statement whose tests were changed
    /// after it was signed does not verify.
    #[test]
    fn a_signed_result_names_its_failed_test() {
        crate::in_kit(|kit, _| {
            let (world, a, b) = two_hosts(&kit, "rr-signed-tests");
            let key = ssh_key();
            let mut failed = ran("app:test", Outcome::Fail);
            failed.tests = Some(RecordedTests::Read {
                failed: vec!["app::cli::totals_add_up".into()],
                flaky: vec!["app::cli::a_refund_is_refused".into()],
            });
            host(&world, &a, Some(("box", key.clone())))
                .record_results(&lines(std::slice::from_ref(&failed)))
                .unwrap();
            let h = host(&world, &b, None);
            h.fetch_work("main").unwrap();
            let signers = BTreeMap::from([("box".into(), listed("box", &key))]);
            let read = parse_lines::<ResultLine>(&h.results_with(&signers).unwrap()).unwrap();
            let line = read.iter().find(|l| l.task == "app:test").unwrap();
            assert_eq!(line.signer.as_deref(), Some("box"));
            let tests = line.tests.as_ref().expect("the signed line's tests");
            assert!(
                tests
                    .failed()
                    .contains(&"app::cli::totals_add_up".to_string()),
                "{tests:?}"
            );
            assert_eq!(tests.flaky(), ["app::cli::a_refund_is_refused"]);

            let files = signed_runs(vec![failed], &key).unwrap();
            let signed: Envelope = serde_json::from_slice(files.values().next().unwrap()).unwrap();
            let mut statement: serde_json::Value =
                serde_json::from_slice(&signed.body().unwrap()).unwrap();
            statement["predicate"]["results"][0]["tests"] =
                serde_json::json!({"read": {"failed": []}});
            let mut forged = Envelope::new(
                &signed.payload_type,
                &serde_json::to_vec(&statement).unwrap(),
            );
            forged.signatures = signed.signatures.clone();
            let forged = serde_json::to_vec(&forged).unwrap();
            assert!(verify("box", &listed("box", &key), &forged).is_err());
            let intact = serde_json::to_vec(&signed).unwrap();
            assert_eq!(
                verify("box", &listed("box", &key), &intact).unwrap().len(),
                1
            );
        })
    }

    /// `a-signers-run-records-are-only-added-to`: two hosts of one signer
    /// each add their runs, the second on top of what the first added, and
    /// neither loses the other's.
    #[test]
    fn two_hosts_of_one_signer_keep_both_adds() {
        crate::in_kit(|kit, _| {
            let (world, a, b) = two_hosts(&kit, "rr-adds");
            let (ka, kb) = (ssh_key(), ssh_key());
            host(&world, &a, Some(("sessions", ka.clone())))
                .record_results(&lines(&[ran("a:test", Outcome::Pass)]))
                .unwrap();
            host(&world, &b, Some(("sessions", kb.clone())))
                .record_results(&lines(&[ran("b:test", Outcome::Pass)]))
                .unwrap();
            let both = SignerKey::ssh(&format!(
                "a {}\nb {}\n",
                ka.public_key().to_openssh().unwrap(),
                kb.public_key().to_openssh().unwrap()
            ))
            .unwrap();
            let reader = host(&world, &a, None);
            reader.fetch_work("main").unwrap();
            let signers = BTreeMap::from([("sessions".into(), both)]);
            let mut tasks: Vec<String> =
                parse_lines::<ResultLine>(&reader.results_with(&signers).unwrap())
                    .unwrap()
                    .into_iter()
                    .map(|l| l.task)
                    .collect();
            tasks.sort();
            assert_eq!(tasks, ["a:test", "b:test"]);
        })
    }

    /// A host with no signing key records no run on the remote, and says why.
    #[test]
    fn a_host_with_no_signing_key_records_nothing_and_says_so() {
        crate::in_kit(|kit, _| {
            let (world, a, _b) = two_hosts(&kit, "rr-unsigned");
            let err = host(&world, &a, None)
                .record_results(&lines(&[ran("a:test", Outcome::Pass)]))
                .unwrap_err();
            assert!(format!("{err:#}").contains("[signing]"), "{err:#}");
            assert_eq!(world.remotes.made("push"), 0);
        })
    }

    /// `a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`:
    /// a failed candidate's outputs are kept on the remote too, for the
    /// last `KEPT_LOGS` candidates of the branch.
    #[test]
    fn logs_are_kept_on_the_remote_for_the_last_candidates() {
        crate::in_kit(|kit, _| {
            let (world, a, _b) = two_hosts(&kit, "rr-logs");
            let h = host(&world, &a, None);
            let ids = (1..=(KEPT_LOGS + 2)).map(|n| (n, format!("c{n}")));
            for (n, id) in [(1, "a1-0".to_string())].into_iter().chain(ids) {
                let kept = h
                    .keep_logs(
                        "main",
                        &id,
                        &RunLogs {
                            run: Some(format!("run {n}\n")),
                            tasks: vec![TaskLog {
                                task: "a:test".into(),
                                text: format!("a:test {n}\n"),
                            }],
                        },
                    )
                    .unwrap();
                assert!(std::fs::read_to_string(&kept.tasks[0].text)
                    .unwrap()
                    .contains(&format!("a:test {n}")));
                assert!(std::fs::read_to_string(kept.run.unwrap())
                    .unwrap()
                    .contains(&format!("run {n}")));
            }
            let kept: Vec<String> = LocalRefs::open(world.origin.path())
                .unwrap()
                .refs_under("refs/sluice/logs/main/")
                .unwrap()
                .into_iter()
                .map(|(name, _)| name)
                .collect();
            assert_eq!(kept.len(), KEPT_LOGS + 1);
            assert!(!kept.contains(&"c1".to_string()));
            assert!(kept.contains(&format!("c{}", KEPT_LOGS + 2)));
            // An asked run's stands beside them, and drops none.
            assert!(kept.contains(&"a1-0".to_string()));
        })
    }

    /// `a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`:
    /// a failed run's own output is pushed as `run.out` in the same commit
    /// as each of its tasks' outputs, and kept here as `local files` keeps
    /// it.
    #[test]
    fn a_runs_output_is_pushed_beside_its_tasks() {
        crate::in_kit(|kit, _| {
            let (world, a, _b) = two_hosts(&kit, "rr-run-out");
            let h = host(&world, &a, None);
            let kept = h
                .keep_logs(
                    "main",
                    "c1",
                    &RunLogs {
                        run: Some("moon ran a:test\n".into()),
                        tasks: vec![TaskLog {
                            task: "a:test".into(),
                            text: "assertion failed\n".into(),
                        }],
                    },
                )
                .unwrap();
            let here = kept.run.expect("the run's output is kept here");
            assert!(here.ends_with(&format!("c1/{RUN_LOG}")), "{here}");
            assert_eq!(std::fs::read_to_string(&here).unwrap(), "moon ran a:test\n");
            let origin = LocalRefs::open(world.origin.path()).unwrap();
            let pushed = origin.refs_under("refs/sluice/logs/main/").unwrap();
            assert_eq!(pushed.len(), 1, "{pushed:?}");
            assert_eq!(pushed[0].0, "c1");
            let files = origin.tree_files(pushed[0].1.as_str()).unwrap();
            let text = |path: &str| String::from_utf8(files[path].1.clone()).unwrap();
            assert_eq!(files.len(), 2, "{:?}", files.keys().collect::<Vec<_>>());
            assert_eq!(text(RUN_LOG), "moon ran a:test\n");
            assert_eq!(text("a:test.log"), "assertion failed\n");
        })
    }

    /// `a-push-is-tried-again-only-with-its-first-lease`: the state's
    /// leased push refused at its lease, another host having written first,
    /// is one push, and the write is refused.
    #[test]
    fn a_state_write_refused_at_the_lease_is_one_push() {
        crate::in_kit(|kit, _| {
            let (world, a, b) = two_hosts(&kit, "rr-lease-once");
            let (ha, hb) = (host(&world, &a, None), host(&world, &b, None));
            let at_a = ha.read("main").unwrap().version;
            let at_b = hb.read("main").unwrap().version;
            let wa = ha
                .write("main", at_a, put(&[("branch.json", "{\"a\":1}\n")]))
                .unwrap();
            let pushes = world.remotes.made("push");
            let wb = hb
                .write("main", at_b, put(&[("branch.json", "{\"b\":1}\n")]))
                .unwrap();
            assert_eq!((wa, wb), (Written::Written(1), Written::Refused));
            assert_eq!(world.remotes.made("push"), pushes + 1, "one push");
        })
    }

    /// An ask of the remote brings, in its one fetch, the records,
    /// the branch into its tracking ref, the work another host submitted
    /// and the combinations formed on the branch.
    #[test]
    fn a_ticks_ask_brings_the_branch_and_the_work_in_one_fetch() {
        crate::in_kit(|kit, _| {
            let (world, a, b) = two_hosts(&kit, "rr-with-branch");
            let (ha, hb) = (host(&world, &a, None), host(&world, &b, None));
            {
                let _g = hb.lock("main").unwrap().unwrap();
                hb.write("main", 0, put(&[("branch.json", "{}\n")]))
                    .unwrap();
            }
            let base = ref_at(&b, "refs/heads/main").unwrap();
            let moved = world.moved("main", &[("moved", "on the remote\n")]);
            let head = b.commit(&[&base], &[("work", "b's\n")]);
            hb.publish_head("main", &head).unwrap();
            let combination = b.commit(&[&base], &[("both", "1 and 2\n")]);
            hb.publish_candidate("main", "c1", &combination).unwrap();
            let holds = |rev: &Rev| {
                a.repo
                    .has_object(gix::ObjectId::from_hex(rev.as_str().as_bytes()).unwrap())
            };
            assert!(!holds(&head) && !holds(&combination));

            let fetches = world.remotes.made("fetch");
            ha.fetch_work("main").unwrap();
            assert_eq!(world.remotes.made("fetch"), fetches + 1, "one fetch");
            let read = ha.read_held("main").unwrap();
            assert_eq!(read.version, 1);
            assert_eq!(read.files["branch.json"], b"{}\n");
            assert_eq!(ha.stale("main"), None);
            assert_eq!(ref_at(&a, "refs/remotes/origin/main"), Some(moved));
            assert!(holds(&head), "the head submitted from b");
            assert!(holds(&combination), "the combination b formed");
        })
    }

    /// Where the remote no longer holds the branch, an ask brings
    /// its records all the same, and leaves no revision of the branch to
    /// name as the remote's.
    #[test]
    fn a_branch_the_remote_lacks_still_gives_the_records() {
        crate::in_kit(|kit, _| {
            let (world, a, _b) = two_hosts(&kit, "rr-no-branch");
            let h = host(&world, &a, None);
            {
                let _g = h.lock("main").unwrap().unwrap();
                h.write("main", 0, put(&[("branch.json", "{}\n")])).unwrap();
            }
            assert!(ref_at(&a, "refs/remotes/origin/main").is_some());
            LocalRefs::open(world.origin.path())
                .unwrap()
                .delete_ref("refs/heads/main")
                .unwrap();
            h.fetch_work("main").unwrap();
            let read = h.read_held("main").unwrap();
            assert_eq!(read.version, 1);
            assert_eq!(read.files["branch.json"], b"{}\n");
            assert_eq!(h.stale("main"), None);
            assert_eq!(ref_at(&a, "refs/remotes/origin/main"), None);
        })
    }

    /// `each-host-reads-a-shared-branchs-records-while-another-is-unreachable`:
    /// a remote out of reach at an ask leaves the records as last
    /// fetched, and the read says it is stale, in the remote's words; the
    /// branch's tracking ref stays as it was.
    #[test]
    fn a_remote_out_of_reach_gives_the_records_last_fetched() {
        crate::in_kit(|kit, _| {
            let (world, a, _b) = two_hosts(&kit, "rr-with-branch-stale");
            let h = host(&world, &a, None);
            {
                let _g = h.lock("main").unwrap().unwrap();
                h.write("main", 0, put(&[("branch.json", "{}\n")])).unwrap();
            }
            h.fetch_work("main").unwrap();
            assert_eq!(h.read_held("main").unwrap().version, 1);
            let tracked = ref_at(&a, "refs/remotes/origin/main");
            let aside = world.origin.path().with_extension("aside");
            std::fs::rename(world.origin.path(), &aside).unwrap();
            super::super::fetches::floor_passes();
            let asked = h.fetch_work("main");
            let read = h.read_held("main").unwrap();
            std::fs::rename(&aside, world.origin.path()).unwrap();
            assert!(
                read_refused(&asked.unwrap_err()).is_some(),
                "the ask refused"
            );
            assert_eq!(read.version, 1, "the records last fetched");
            let stale = h.stale("main").expect("a stale read");
            assert_eq!(stale.remote, "origin");
            assert!(
                stale
                    .said
                    .contains("does not appear to be a git repository"),
                "{stale:?}"
            );
            assert_eq!(ref_at(&a, "refs/remotes/origin/main"), tracked);
        })
    }

    /// Every write of the records to the remote, and a landing on the
    /// branch, pushes the branch or a ref under `refs/sluice/`, and
    /// nothing else.
    #[test]
    fn sluice_pushes_only_the_branch_and_refs_under_refs_sluice() {
        crate::in_kit(|kit, _| {
            let (world, a, _b) = two_hosts(&kit, "rr-only-sluice");
            let k = ssh_key();
            let h = host(&world, &a, Some(("box", k)));
            let base = ref_at(&a, "refs/heads/main").unwrap();
            let head = a.commit(&[&base], &[("work", "a's\n")]);
            {
                let _g = h.lock("main").unwrap().unwrap();
                h.write("main", 0, put(&[("branch.json", "{}\n")])).unwrap();
            }
            h.allocate_id("main").unwrap();
            h.raise_ids_past(7).unwrap();
            h.publish_head("main", &head).unwrap();
            h.fetch_work("main").unwrap();
            h.unpublish_head("main", &head).unwrap();
            h.publish_candidate("main", "c1", &head).unwrap();
            h.unpublish_candidate("main", "c1").unwrap();
            h.beat("box", b"{}\n").unwrap();
            h.record_results(&lines(&[ran("a:test", Outcome::Pass)]))
                .unwrap();
            h.add_signed("main", "box", "c0ffee/any/1.json", b"{}\n")
                .unwrap();
            let logs = RunLogs {
                run: Some("ran\n".into()),
                tasks: vec![TaskLog {
                    task: "a:test".into(),
                    text: "ran\n".into(),
                }],
            };
            h.keep_logs("main", "c1", &logs).unwrap();
            let landing = world.pushed(&a);
            assert_eq!(
                sluice_seams::Branch::move_to(&landing, "main", &base, &head).unwrap(),
                sluice_seams::Moved::Moved
            );
            let pushed: Vec<String> = world
                .remotes
                .calls()
                .into_iter()
                .filter(|l| l[0] == "push")
                .map(|l| l.last().unwrap().rsplit(':').next().unwrap().to_string())
                .collect();
            assert!(pushed.len() > 10, "{pushed:?}");
            for name in &pushed {
                assert!(
                    name == "refs/heads/main" || name.starts_with("refs/sluice/"),
                    "sluice pushed {name}"
                );
            }
        })
    }

    /// A mark an older sluice left on the remote under
    /// `refs/sluice/intake/` is fetched by no ask and no read, and neither
    /// pushed nor pruned: the remote keeps it as it was.
    #[test]
    fn an_older_intake_mark_is_fetched_and_moved_by_nothing() {
        crate::in_kit(|kit, _| {
            let (world, a, _b) = two_hosts(&kit, "rr-intake-mark");
            let h = host(&world, &a, None);
            {
                let _g = h.lock("main").unwrap().unwrap();
                h.write("main", 0, put(&[("branch.json", "{}\n")])).unwrap();
            }
            let main = world.on_origin("refs/heads/main").unwrap();
            world.origin.set_ref("refs/sluice/intake/main", &main);
            let pushes = world.remotes.made("push");
            h.fetch_work("main").unwrap();
            h.read("main").unwrap();
            sluice_seams::Branch::fetch(&world.pushed(&a), "main").unwrap();
            let fetched = LocalRefs::open(a.path())
                .unwrap()
                .refs_under("refs/sluice-fetched/origin/intake/")
                .unwrap();
            assert!(fetched.is_empty(), "{fetched:?}");
            assert!(world
                .remotes
                .calls()
                .iter()
                .flatten()
                .all(|word| !word.contains("intake")));
            assert_eq!(world.remotes.made("push"), pushes, "nothing pushed");
            assert_eq!(world.on_origin("refs/sluice/intake/main"), Some(main));
        })
    }

    /// A branch another host pushed to the remote since this host's last ask
    /// is held here, with no fetch of its own, once the next ask has run.
    #[test]
    fn a_branch_pushed_since_the_last_ask_is_held_after_the_next() {
        crate::in_kit(|kit, _| {
            let (world, a, _b) = two_hosts(&kit, "rr-late-branch");
            let h = host(&world, &a, None);
            let reads = world.pushed(&a);
            h.fetch_work("main").unwrap();
            let main = world.on_origin("refs/heads/main").unwrap();
            let late = world.origin.commit(&[&main], &[("late.txt", "late\n")]);
            world.origin.set_ref("refs/heads/bolt/late", &late);
            assert_eq!(
                sluice_seams::Branch::held(&reads, "bolt/late").unwrap(),
                None
            );
            super::super::fetches::floor_passes();
            h.fetch_work("main").unwrap();
            let fetches = world.remotes.made("fetch");
            assert_eq!(
                sluice_seams::Branch::held(&reads, "bolt/late").unwrap(),
                Some(late.clone())
            );
            assert_eq!(world.remotes.made("fetch"), fetches, "held with no fetch");
            let holds = gix::ObjectId::from_hex(late.as_str().as_bytes()).unwrap();
            assert!(a.repo.has_object(holds), "its commit is here");
        })
    }

    /// A submission moved to the finished records has left sluice, and its
    /// head with it: the write that puts its finished record takes the
    /// head it published off the remote, and a head no finished record
    /// names stays.
    #[test]
    fn a_finished_submissions_head_leaves_the_remote_with_its_write() {
        crate::in_kit(|kit, _| {
            let (world, a, _b) = two_hosts(&kit, "rr-finished-head");
            let h = host(&world, &a, None);
            let base = ref_at(&a, "refs/heads/main").unwrap();
            let one = a.commit(&[&base], &[("one", "1\n")]);
            let two = a.commit(&[&base], &[("two", "2\n")]);
            for head in [&one, &two] {
                h.publish_head("main", head).unwrap();
            }
            let doc = format!("{{\"id\":1,\"head\":\"{one}\"}}\n");
            assert_eq!(
                h.write("main", 0, put(&[(".finished/1.json", &doc)]))
                    .unwrap(),
                Written::Written(1)
            );
            assert_eq!(world.on_origin(&format!("refs/sluice/heads/{one}")), None);
            assert_eq!(
                world.on_origin(&format!("refs/sluice/heads/{two}")),
                Some(two)
            );
            let kept = a.commit(&[&base], &[("kept", "3\n")]);
            let pushes = world.remotes.made("push");
            let doc = format!("{{\"id\":2,\"head\":\"{kept}\"}}\n");
            assert_eq!(
                h.write("main", 1, put(&[(".finished/2.json", &doc)]))
                    .unwrap(),
                Written::Written(2)
            );
            assert_eq!(
                world.remotes.made("push"),
                pushes + 1,
                "the records' write alone: a head never pushed is removed with no call"
            );
        })
    }

    /// A head on the remote, by this host's push or by its last ask, is
    /// pushed no more.
    #[test]
    fn a_head_on_the_remote_is_pushed_no_more() {
        crate::in_kit(|kit, _| {
            let (world, a, b) = two_hosts(&kit, "rr-head-once");
            let (ha, hb) = (host(&world, &a, None), host(&world, &b, None));
            let base = ref_at(&a, "refs/heads/main").unwrap();
            let head = a.commit(&[&base], &[("work", "a's\n")]);
            let pushes = world.remotes.made("push");
            ha.publish_head("main", &head).unwrap();
            ha.publish_head("main", &head).unwrap();
            assert_eq!(world.remotes.made("push"), pushes + 1, "pushed once");
            assert_eq!(
                world.on_origin(&format!("refs/sluice/heads/{head}")),
                Some(head.clone())
            );
            hb.fetch_work("main").unwrap();
            let pushes = world.remotes.made("push");
            hb.publish_head("main", &head).unwrap();
            assert_eq!(
                world.remotes.made("push"),
                pushes,
                "a head the last ask found is not pushed again"
            );
        })
    }

    /// A combination this host never pushed, and the remote does not hold,
    /// is removed with no call to the remote; one it pushed is removed with
    /// one call, and the copy of the remote's refs no longer holds it.
    #[test]
    fn a_combination_never_pushed_is_removed_with_no_call() {
        crate::in_kit(|kit, _| {
            let (world, a, _b) = two_hosts(&kit, "rr-combination-unpushed");
            let h = host(&world, &a, None);
            let base = ref_at(&a, "refs/heads/main").unwrap();
            let rev = a.commit(&[&base], &[("work", "a's\n")]);
            let pushes = world.remotes.made("push");
            h.unpublish_candidate("main", "c1").unwrap();
            assert_eq!(world.remotes.made("push"), pushes, "no call");
            h.publish_candidate("main", "c2", &rev).unwrap();
            h.publish_candidate("main", "c2", &rev).unwrap();
            assert_eq!(world.remotes.made("push"), pushes + 1, "pushed once");
            let name = "refs/sluice/combinations/main/c2";
            assert_eq!(world.on_origin(name), Some(rev));
            h.unpublish_candidate("main", "c2").unwrap();
            h.unpublish_candidate("main", "c2").unwrap();
            assert_eq!(world.remotes.made("push"), pushes + 2, "removed once");
            assert_eq!(world.on_origin(name), None);
            assert_eq!(
                ref_at(&a, "refs/sluice-fetched/origin/combinations/main/c2"),
                None
            );
        })
    }
}
