//! The records seam as an instance binds it: a branch to the home its
//! records name in `home.json`, `local files` for the host's own and `remote
//! refs` for a remote's, and only a branch with no home anywhere by its
//! policy, a `remote` and signers to that remote and every other to `local
//! files`
//! (`a-queues-home-is-read-from-its-records-and-moves-in-written-steps`).
//! The results, which name no branch, go to the remote once a branch has
//! been routed there; a branch's next number comes from the count of the
//! records that hold it, so a remote's are numbered once across every host
//! and the host's own once on the host.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Context, Result};
use sluice_core::home::{HomeStore, Owed};
use sluice_core::policy::{Policy, POLICY_PATH};
use sluice_core::records::{
    parse_lines, to_document, to_line, HomeDoc, HomeState, ResultLine, HERE, HOME_FILE,
};
use sluice_seams::{
    Branch, Carried, Changes, Guard, ReadRefused, ResultAsk, Rev, RunLogs, Setting, Snapshot,
    State, TaskProgress, Written,
};

use super::branches::Branches;
use super::local_files::LocalFiles;
use super::remote_refs::{RemoteRefs, SignerKey, Signing};
use crate::instance;
use crate::signing::ssh;
use crate::Locked as _;

pub struct Records {
    local: LocalFiles,
    /// The locks of the branches routed to a remote: one host's steps, one
    /// at a time. Each remote's profile shares them, so a round keeps its
    /// tasks under the lock it took.
    locks: Arc<LocalFiles>,
    branches: Branches,
    common: PathBuf,
    signing: Option<instance::Signing>,
    remotes: Mutex<BTreeMap<String, Arc<RemoteRefs>>>,
    /// Where each branch was last routed within this pass, read again at
    /// every lock, read and write and forgotten at the next pass.
    routes: Mutex<BTreeMap<String, Route>>,
    /// The branches `sluice host`'s last ask read as last fetched, with the
    /// remote's refusal, which a read's binding holds as the host does.
    seeded: BTreeMap<String, ReadRefused>,
    /// Where each branch was last read from, so a write is refused where
    /// a move took its records elsewhere since.
    read_from: Mutex<BTreeMap<String, Option<String>>>,
    /// This host as its peers name it, which a submission it made names as
    /// its host.
    host: String,
    /// Whether it is bound for branch protection, which verifies and
    /// signs no run.
    guarding: bool,
    /// Each branch's signers and their keys, as its own policy names
    /// them, with the revision they were read at, or none where no
    /// revision was there to read; read again only once the branch's
    /// revision moves.
    lists: Mutex<BTreeMap<String, (Option<Rev>, Signers)>>,
    /// How many times a branch's policy was read whole for its signers.
    lists_read: std::sync::atomic::AtomicU64,
    /// The public half of the key this host signs with, once read.
    own_key: Mutex<Option<ssh_key::PublicKey>>,
    /// Where the results log is read from.
    results_from: ResultsFrom,
}

/// Where a binding reads the results log from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResultsFrom {
    /// The log and each signer's runs, read by the binding itself: a
    /// binding that no host process serves, a test's or the hook's.
    #[default]
    Here,
    /// The host process's index of each log, in the host process itself:
    /// a repository's task's binding and a connection's.
    Indexed,
    /// The host process, asked with `results` and started where none
    /// answers: a command's. Where it cannot be asked, the command reads
    /// them itself, and says so.
    Asked,
}

/// A branch's signers and the keys its runs are verified with.
type Signers = Arc<BTreeMap<String, SignerKey>>;

/// Where a branch's records are.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Route {
    /// The remote whose refs hold them; `None` for the host's own files.
    remote: Option<String>,
    /// Where no home holds them anywhere: routed by the policy at this
    /// revision, which the first write's home names.
    by_policy: Option<Option<Rev>>,
}

/// The host's own files as one home of a branch, for the core's carry.
struct OwnHome<'a> {
    local: &'a LocalFiles,
    branch: &'a str,
}

impl HomeStore for OwnHome<'_> {
    fn name(&self) -> String {
        HERE.into()
    }

    fn read(&self) -> Result<Snapshot> {
        self.local.read(self.branch)
    }

    fn read_finished(&self, name: &str) -> Result<Option<Vec<u8>>> {
        self.local.read_finished(self.branch, name)
    }

    fn write(&self, read_at: u64, changes: Changes) -> Result<Written> {
        self.local.write(self.branch, read_at, changes)
    }

    fn raise_past(&self, number: u64) -> Result<()> {
        self.local.raise_ids_past(number)
    }

    fn next_number(&self) -> Result<u64> {
        self.local.allocate_id(self.branch)
    }
}

/// A remote's refs as one home of a branch, for the core's carry, its state
/// written leased on the version read.
struct RemoteHome {
    refs: Arc<RemoteRefs>,
    branch: String,
}

impl HomeStore for RemoteHome {
    fn name(&self) -> String {
        self.refs.remote().to_string()
    }

    fn read(&self) -> Result<Snapshot> {
        self.refs.read(&self.branch)
    }

    fn read_finished(&self, name: &str) -> Result<Option<Vec<u8>>> {
        self.refs.read_finished(&self.branch, name)
    }

    fn write(&self, read_at: u64, changes: Changes) -> Result<Written> {
        self.refs.write(&self.branch, read_at, changes)
    }

    fn raise_past(&self, number: u64) -> Result<()> {
        self.refs.raise_ids_past(number)
    }

    fn next_number(&self) -> Result<u64> {
        self.refs.allocate_id(&self.branch)
    }
}

/// Both of a branch's locks on the host, held together: its own files'
/// and its remote's, so whichever home a move leaves its records in, the
/// round that moved them still holds the lock they are written under.
struct BothLocks<'a> {
    _own: Box<dyn Guard + 'a>,
    _remote: Box<dyn Guard + 'a>,
}

impl Guard for BothLocks<'_> {}

impl Records {
    pub fn new(common: &Path, branches: Branches, signing: Option<instance::Signing>) -> Self {
        Records {
            local: LocalFiles::new(common),
            locks: Arc::new(LocalFiles::at(common.join("sluice-remote").join("locks"))),
            branches,
            common: common.to_path_buf(),
            signing,
            remotes: Mutex::default(),
            routes: Mutex::default(),
            seeded: BTreeMap::new(),
            read_from: Mutex::default(),
            host: super::checks::hostname(),
            guarding: false,
            lists: Mutex::default(),
            lists_read: std::sync::atomic::AtomicU64::new(0),
            own_key: Mutex::default(),
            results_from: ResultsFrom::Here,
        }
    }

    /// The same binding, for the host its peers call `name`.
    pub fn as_host(self, name: &str) -> Self {
        Records {
            host: name.into(),
            ..self
        }
    }

    /// The same binding, reading the results log from `from`. The same
    /// records, reading each branch of `stale` as last fetched, with the
    /// refusal, where its own remote's read says nothing of it.
    pub fn seeded(self, stale: BTreeMap<String, ReadRefused>) -> Self {
        Records {
            seeded: stale,
            ..self
        }
    }

    /// Each branch its remotes read as last fetched, with the refusal.
    pub fn stale_all(&self) -> BTreeMap<String, ReadRefused> {
        let mut all = self.seeded.clone();
        for r in self.opened() {
            all.extend(r.stale_all());
        }
        all
    }

    pub fn reading_results(self, from: ResultsFrom) -> Self {
        Records {
            results_from: from,
            ..self
        }
    }

    /// The results `ask` names, as `branch`'s gate reads them, read by this
    /// binding itself from the log and each signer's runs.
    fn results_here(&self, branch: &str, ask: &ResultAsk) -> Result<Vec<u8>> {
        let mut bytes = self.local.results_for(branch, ask)?;
        let routed = self.route(branch)?;
        let remotes: Vec<Arc<RemoteRefs>> = self.remotes.locked().values().cloned().collect();
        if remotes.is_empty() {
            return Ok(bytes);
        }
        let signers = self.signers_of(branch, routed.as_ref().map(|r| r.remote()))?;
        for r in remotes {
            bytes.extend(ask.answer(&r.results_with(&signers)?));
        }
        Ok(bytes)
    }

    /// The logs of this host's own results that may hold `branch`'s: the
    /// repository's, and the one it keeps for each remote.
    pub fn own_results(&self, branch: &str) -> Result<Vec<std::path::PathBuf>> {
        self.route(branch)?;
        let mut logs = vec![self.local.results_path()];
        logs.extend(self.remotes.locked().values().map(|r| r.own_results_path()));
        Ok(logs)
    }

    /// The same, from the host process's index of each log: the host's own
    /// results, then each remote's replays and the runs each signer
    /// `branch`'s policy names signed there, as the host last fetched them,
    /// a statement verified once for each key. Each answer that verified a
    /// statement says how many in the host process's log.
    fn results_indexed(&self, branch: &str, ask: &ResultAsk) -> Result<Vec<u8>> {
        use crate::host_process::results::{self, SignerRef};
        let own = results::of(&self.local.results_path());
        let mut bytes = own.answer(ask, &[])?;
        let routed = self.route(branch)?;
        let remotes: Vec<Arc<RemoteRefs>> = self.remotes.locked().values().cloned().collect();
        if remotes.is_empty() {
            return Ok(bytes);
        }
        let signers = self.signers_of(branch, routed.as_ref().map(|r| r.remote()))?;
        for r in remotes {
            let index = results::of(&r.own_results_path());
            let refs: Vec<_> = signers
                .iter()
                .map(|(name, key)| r.signer_ref(name, key))
                .collect();
            let dyns: Vec<&dyn SignerRef> = refs.iter().map(|f| f as &dyn SignerRef).collect();
            let before = index.verifications();
            bytes.extend(index.answer(ask, &dyns)?);
            let verified = index.verifications() - before;
            if verified > 0 {
                crate::host_process::log(&format!(
                    "sluice host: {}: verified {verified} signed run record(s) on {}",
                    self.common.display(),
                    r.remote()
                ));
            }
        }
        Ok(bytes)
    }

    /// How many times this binding read a branch's policy whole for the
    /// signers its runs are verified with: once a revision the branch
    /// moves to, never again while it stands.
    pub fn lists_read(&self) -> u64 {
        self.lists_read.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// The same binding, for branch protection: a remote's profile is
    /// given no signer's key and no signing, and no fetch is made to read
    /// them, since the hook verifies and signs no run. Where each
    /// branch is is read as every command reads it.
    pub fn guarding(self) -> Self {
        Records {
            guarding: true,
            ..self
        }
    }

    /// Start a pass: the policies its routing read and the last pass
    /// did not use are forgotten.
    pub fn next_pass(&self) {
        self.branches.next_pass();
        self.routes.locked().clear();
    }

    /// The host's own records, for what only this host keeps.
    pub fn local(&self) -> &LocalFiles {
        &self.local
    }

    /// The `remote refs` profile `branch` is routed to, or `None` for local
    /// files, read from its records
    /// (`a-queues-home-is-read-from-its-records-and-moves-in-written-steps`):
    /// this host's own `home.json` of it, open or moving to its own files and
    /// closed to the home its pointer names; where it has none, the state's
    /// on each remote that may hold it, as last fetched, one open or moving;
    /// and only where neither holds a home, the policy the routing reads, its
    /// remote's when it names signers and a remote for it, each revision's
    /// policy read only as far as that needs. A remote home closed toward the
    /// hosts' own files routes to this host's own. Read afresh at every call
    /// and kept for nothing past the pass ([`Records::next_pass`]).
    ///
    /// The signers its runs are verified by are not the routing's: they are
    /// the branch's own, read from its revision on the remote, never from
    /// the host's own copy nor from another branch's policy
    /// ([`Records::signers_of`]).
    pub fn route(&self, branch: &str) -> Result<Option<Arc<RemoteRefs>>> {
        let route = self.find_route(branch)?;
        let remote = match &route.remote {
            Some(r) => Some(self.open(r)?),
            None => None,
        };
        self.routes.locked().insert(branch.into(), route);
        Ok(remote)
    }

    /// Where `branch`'s records are, as [`Records::route`] reads it.
    fn find_route(&self, branch: &str) -> Result<Route> {
        let here = Route {
            remote: None,
            by_policy: None,
        };
        let on = |remote: &str| Route {
            remote: Some(remote.to_string()),
            by_policy: None,
        };
        let remotes = self.home_remotes(branch)?;
        if let Some(own) = self.own_home(branch)? {
            match own.state {
                HomeState::Moving => return Ok(here),
                HomeState::Open => {
                    // This host's own queue open while a remote's that
                    // came from it is live: one queue in two homes.
                    for r in &remotes {
                        let split = self.held_home(r, branch)?.is_some_and(|h| {
                            h.is_live()
                                && h.came_from.as_ref().is_some_and(|c| {
                                    c.home == HERE && c.host.as_deref() == Some(self.host.as_str())
                                })
                        });
                        if split {
                            return Err(sluice_core::home::two_homes(branch, HERE, r));
                        }
                    }
                    return Ok(here);
                }
                HomeState::Closed => {
                    let to = own.closed_to().unwrap_or(HERE).to_string();
                    if to == HERE {
                        return Ok(here);
                    }
                    return Ok(match self.held_home(&to, branch)? {
                        Some(h) if h.closed_to() == Some(HERE) => here,
                        _ => on(&to),
                    });
                }
            }
        }
        for r in &remotes {
            match self.held_home(r, branch)? {
                Some(h) if h.is_live() => return Ok(on(r)),
                Some(h) if h.closed_to() == Some(HERE) => return Ok(here),
                _ => {}
            }
        }
        Ok(match self.branches.policy_of(branch)? {
            Some((at, policy)) if !policy.signers.is_empty() => match policy.remote_of(branch)? {
                Some(remote) => Route {
                    remote: Some(remote),
                    by_policy: Some(Some(at)),
                },
                None => Route {
                    remote: None,
                    by_policy: Some(Some(at)),
                },
            },
            Some((at, _)) => Route {
                remote: None,
                by_policy: Some(Some(at)),
            },
            None => Route {
                remote: None,
                by_policy: Some(None),
            },
        })
    }

    /// The remotes that may hold `branch`'s home: its remote as the policy
    /// the routing reads names it, signers or none, and every remote that
    /// may hold a branch's state ([`Records::signed_remotes`]). A policy
    /// that cannot be read names none here; its refusal is said where the
    /// branch is routed by it.
    fn home_remotes(&self, branch: &str) -> Result<Vec<String>> {
        let mut out = Vec::new();
        if let Ok(Some((_, policy))) = self.branches.policy_of(branch) {
            if let Ok(Some(remote)) = policy.remote_of(branch) {
                out.push(remote);
            }
        }
        for r in self.signed_remotes()? {
            if !out.contains(&r) {
                out.push(r);
            }
        }
        Ok(out)
    }

    /// `branch`'s home document in this host's own files, as they read now.
    fn own_home(&self, branch: &str) -> Result<Option<HomeDoc>> {
        let read = self.local.read(branch)?;
        match read.files.get(HOME_FILE) {
            Some(bytes) => Ok(Some(serde_json::from_slice(bytes).with_context(|| {
                format!("reading {branch}'s {HOME_FILE} in this host's own files")
            })?)),
            None => Ok(None),
        }
    }

    /// `branch`'s home document on `remote`, as this host last fetched it,
    /// with no fetch and with no profile of the remote opened: a remote
    /// opened is one every pass reads the hosts' signs of life and results
    /// from, which a branch whose home is this host's own files never
    /// needs.
    fn held_home(&self, remote: &str, branch: &str) -> Result<Option<HomeDoc>> {
        super::remote_refs::fetched_home(self.branches.local(), remote, branch)
    }

    /// The remotes that may hold a branch's state: those the default
    /// branch's policy, read here with no fetch, names for a branch while it
    /// names signers, and those this host has fetched a state from before. A
    /// repository with no signers asks no remote. A default branch whose
    /// policy cannot be read names none: its refusal is its own, said
    /// wherever that branch is read, and the remotes this host has read a
    /// state from are listed all the same
    /// (`a-branch-that-cannot-be-read-is-refused-alone`).
    fn signed_remotes(&self) -> Result<Vec<String>> {
        let mut out = Vec::new();
        if let Some((default, _)) = super::default_branch(self.branches.local())? {
            if let Ok(Some((_, policy))) = self.branches.policy_of(&default) {
                if !policy.signers.is_empty() {
                    for (_, rules) in &policy.branches {
                        if let Some(r) = &rules.remote {
                            if !out.contains(r) {
                                out.push(r.clone());
                            }
                        }
                    }
                }
            }
        }
        for remote in self.branches.remotes()? {
            if !out.contains(&remote) && self.branches.fetched_state(&remote)? {
                out.push(remote);
            }
        }
        Ok(out)
    }

    /// `remote`'s profile, opened once for every branch routed there. It
    /// reads no signer: each branch's runs on it are verified with the
    /// signers that branch's own policy names ([`Records::signers_of`]).
    /// Bound for guarding, it is given no signing. Each remote's profile
    /// opened so far, taken out of the lock before any is called.
    fn opened(&self) -> Vec<Arc<RemoteRefs>> {
        self.remotes.locked().values().cloned().collect()
    }

    fn open(&self, remote: &str) -> Result<Arc<RemoteRefs>> {
        if let Some(r) = self.remotes.locked().get(remote) {
            return Ok(r.clone());
        }
        let signing = match self.signing.as_ref().filter(|_| !self.guarding) {
            Some(s) => Some(Signing {
                signer: s.signer.clone(),
                key: ssh::private_key(&s.key)?,
            }),
            None => None,
        };
        let r = Arc::new(
            RemoteRefs::new(&self.common, self.branches.on_remote(remote)?, signing)
                .sharing_locks(self.locks.clone()),
        );
        self.remotes.locked().insert(remote.into(), r.clone());
        Ok(r)
    }

    /// The signers `branch`'s runs are verified with, and their keys: those
    /// its own policy names, read whole, at its revision, never another
    /// branch's, whichever was read first.
    ///
    /// For a branch on its remote, the revision is its remote's: its
    /// tracking ref as last fetched, or, the first time this process reads
    /// it and only where no tick of this process asked the remote, fetched
    /// as every read of a branch on its remote is, as last fetched when the
    /// remote can't be read. Where the remote holds no revision of it and
    /// the host no tracking ref, it has no signer: the host's own copy is
    /// never read for one. A branch in the host's own files reads them at
    /// the revision its routing read, only where that names signers.
    ///
    /// Read again only once that revision moves, never while it stands. A
    /// policy refused there fails, naming the branch, the remote and the
    /// revision. Bound for guarding, it reads no key and fetches nothing.
    fn signers_of(&self, branch: &str, routed: Option<&str>) -> Result<Signers> {
        if self.guarding {
            return Ok(Signers::default());
        }
        let rev = match routed {
            Some(remote) => self.revision_on(remote, branch)?,
            None => self
                .branches
                .policy_of(branch)?
                .filter(|(_, policy)| !policy.signers.is_empty())
                .map(|(at, _)| at),
        };
        self.signers_at(branch, routed, rev)
    }

    /// `branch`'s signers as its policy at `rev` names them, none where
    /// there is no revision: the list kept for the branch while `rev` is
    /// the revision it was read at, otherwise read whole there and kept in
    /// its place.
    fn signers_at(&self, branch: &str, routed: Option<&str>, rev: Option<Rev>) -> Result<Signers> {
        if let Some((at, list)) = self.lists.locked().get(branch) {
            if *at == rev {
                return Ok(list.clone());
            }
        }
        let list = match &rev {
            Some(at) => Arc::new(self.read_signers(branch, routed, at)?),
            None => Signers::default(),
        };
        self.lists
            .locked()
            .insert(branch.into(), (rev, list.clone()));
        Ok(list)
    }

    /// `branch`'s revision on `remote` as [`Records::signers_of`]
    /// reads it: as the last ask of the remote fetched it, with no fetch;
    /// `None` when the host holds none.
    fn revision_on(&self, remote: &str, branch: &str) -> Result<Option<Rev>> {
        self.branches.on_remote(remote)?.held(branch)
    }

    /// The public half of the key `signing` names, read once.
    fn own_key(&self, signing: &instance::Signing) -> Result<ssh_key::PublicKey> {
        if let Some(k) = self.own_key.locked().as_ref() {
            return Ok(k.clone());
        }
        let k = ssh::private_key(&signing.key)?.public_key().clone();
        *self.own_key.locked() = Some(k.clone());
        Ok(k)
    }

    /// The keys of the signers the policy at `rev`, read whole, names for
    /// `branch`'s runs on `remote`, or in the host's own files.
    fn read_signers(
        &self,
        branch: &str,
        remote: Option<&str>,
        rev: &Rev,
    ) -> Result<BTreeMap<String, SignerKey>> {
        let mut signers = BTreeMap::new();
        let Some(bytes) = self.branches.file_at(rev, POLICY_PATH)? else {
            return Ok(signers);
        };
        self.lists_read
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let policy = Policy::parse(std::str::from_utf8(&bytes)?).with_context(|| match remote {
            Some(remote) => format!("{branch}'s policy on {remote} at {rev}"),
            None => format!("{branch}'s policy at {rev}"),
        })?;
        for (name, s) in &policy.signers {
            let key = match (&s.identity.0[..], &s.identity.1) {
                ("ssh", Setting::Text(v)) => {
                    let text = if v.split_whitespace().count() >= 2 {
                        v.clone()
                    } else {
                        let bytes = self.branches.file_at(rev, v)?.with_context(|| {
                            format!("[signers.{name}] ssh names {v}, which {rev} does not hold")
                        })?;
                        String::from_utf8(bytes)?
                    };
                    SignerKey::ssh(&text).with_context(|| format!("[signers.{name}] ssh"))?
                }
                // A forge job's identity, its workflow at its ref in the
                // repository the branch's remote names.
                ("github", table) => SignerKey::Keyless(self.keyless(table, remote)),
                // A key in a key service, by its ARN and the public half
                // listed beside it.
                ("kms", Setting::Tables(t)) => {
                    let text = |field: &str| match t.first().and_then(|t| t.get(field)) {
                        Some(Setting::Text(v)) => Ok(v.as_str()),
                        _ => Err(anyhow::anyhow!("[signers.{name}] kms names no {field}")),
                    };
                    SignerKey::kms(text("key")?, text("public")?)
                        .with_context(|| format!("[signers.{name}] kms"))?
                }
                _ => SignerKey::Keyless(None),
            };
            signers.insert(name.clone(), key);
        }
        Ok(signers)
    }

    /// The keyless identity a `github` signer's table names, `workflow` at
    /// `ref`, in the repository on GitHub the branch's `remote` is; `None`
    /// where either names none.
    fn keyless(
        &self,
        table: &Setting,
        remote: Option<&str>,
    ) -> Option<crate::profiles::github::keyless::Identity> {
        let Setting::Tables(t) = table else {
            return None;
        };
        let text = |key: &str| match t.first()?.get(key)? {
            Setting::Text(v) => Some(v.clone()),
            _ => None,
        };
        let workflow = text("workflow")?;
        let git_ref = text("ref").unwrap_or_else(|| "refs/heads/main".into());
        let url =
            crate::profiles::pushed_refs::remote_url(&self.common, remote.unwrap_or("origin"))
                .ok()?;
        let repo = crate::profiles::github::Repo::from_url(&url)?;
        Some(crate::profiles::github::keyless::Identity::workflow(
            &repo.owner,
            &repo.name,
            &workflow,
            &git_ref,
        ))
    }

    /// The first remote opened, which keeps what this host has observed
    /// of the others' signs of life.
    fn shared(&self) -> Option<Arc<RemoteRefs>> {
        self.remotes.locked().values().next().cloned()
    }
}

impl State for Records {
    /// Both of the branch's locks, its own files' first: a move between its
    /// homes stays under the lock its round took. Its route is read, so a
    /// branch refused by its homes is refused here.
    fn lock<'a>(&'a self, branch: &str) -> Result<Option<Box<dyn Guard + 'a>>> {
        self.route(branch)?;
        let Some(own) = self.local.lock(branch)? else {
            return Ok(None);
        };
        let Some(remote) = self.locks.lock(branch)? else {
            return Ok(None);
        };
        let both = Box::new(BothLocks {
            _own: own,
            _remote: remote,
        });
        Ok(Some(both))
    }

    fn wait_lock<'a>(&'a self, branch: &str) -> Result<Box<dyn Guard + 'a>> {
        self.route(branch)?;
        let own = self.local.wait_lock(branch)?;
        let remote = self.locks.wait_lock(branch)?;
        let both = Box::new(BothLocks {
            _own: own,
            _remote: remote,
        });
        Ok(both)
    }

    fn publish_head(&self, branch: &str, head: &Rev) -> Result<()> {
        match self.route(branch)? {
            None => Ok(()),
            Some(r) => r.publish_head(branch, head),
        }
    }

    fn unpublish_head(&self, branch: &str, head: &Rev) -> Result<()> {
        match self.route(branch)? {
            None => Ok(()),
            Some(r) => r.unpublish_head(branch, head),
        }
    }

    fn beat(&self, host: &str, beat: &[u8]) -> Result<()> {
        let remotes: Vec<Arc<RemoteRefs>> = self.remotes.locked().values().cloned().collect();
        for r in remotes {
            r.beat(host, beat)?;
        }
        Ok(())
    }

    fn beats(&self) -> Result<BTreeMap<String, (String, Vec<u8>)>> {
        let mut all = BTreeMap::new();
        let remotes: Vec<Arc<RemoteRefs>> = self.remotes.locked().values().cloned().collect();
        for r in remotes {
            all.extend(r.beats()?);
        }
        Ok(all)
    }

    fn observed_beat(&self, host: &str) -> Result<Option<(String, String)>> {
        match self.shared() {
            Some(r) => r.observed_beat(host),
            None => Ok(None),
        }
    }

    fn observe_beat(&self, host: &str, marker: &str, at: &str) -> Result<()> {
        match self.shared() {
            Some(r) => r.observe_beat(host, marker, at),
            None => Ok(()),
        }
    }

    fn publish_candidate(&self, branch: &str, id: &str, rev: &Rev) -> Result<()> {
        match self.route(branch)? {
            None => Ok(()),
            Some(r) => r.publish_candidate(branch, id, rev),
        }
    }

    fn unpublish_candidate(&self, branch: &str, id: &str) -> Result<()> {
        match self.route(branch)? {
            None => Ok(()),
            Some(r) => r.unpublish_candidate(branch, id),
        }
    }

    fn fetch_work(&self, branch: &str) -> Result<()> {
        match self.route(branch)? {
            None => Ok(()),
            Some(r) => r.fetch_work(branch),
        }
    }

    fn fetch_candidate(&self, branch: &str, id: &str) -> Result<()> {
        match self.route(branch)? {
            None => Ok(()),
            Some(r) => r.fetch_candidate(branch, id),
        }
    }

    fn observed(&self, branch: &str) -> Result<Option<(u64, String)>> {
        match self.route(branch)? {
            None => Ok(None),
            Some(r) => r.observed(branch),
        }
    }

    fn observe(&self, branch: &str, version: u64, at: &str) -> Result<()> {
        match self.route(branch)? {
            None => Ok(()),
            Some(r) => r.observe(branch, version, at),
        }
    }

    fn held_pushed(&self, branch: &str) -> Result<Option<String>> {
        match self.route(branch)? {
            None => self.local.held_pushed(branch),
            Some(r) => r.held_pushed(branch),
        }
    }

    /// A branch in this host's own files has no pools to wait for.
    fn pool_waits(&self, branch: &str) -> Result<BTreeMap<String, String>> {
        match self.route(branch)? {
            None => Ok(BTreeMap::new()),
            Some(r) => r.pool_waits(branch),
        }
    }

    fn keep_pool_waits(&self, branch: &str, waits: &BTreeMap<String, String>) -> Result<()> {
        match self.route(branch)? {
            None => Ok(()),
            Some(r) => r.keep_pool_waits(branch, waits),
        }
    }

    fn note_held_pushed(&self, branch: &str, at: &str) -> Result<()> {
        match self.route(branch)? {
            None => self.local.note_held_pushed(branch, at),
            Some(r) => r.note_held_pushed(branch, at),
        }
    }

    /// The core's one carry, between the host's own files and a remote's
    /// refs. Where the home the branch is routed to is moving, which only
    /// the round that keeps it asks, its queue goes to the home the move
    /// names, every live submission of it, or, coming home from a remote,
    /// those this host made; where it is not, what this host made left in a
    /// remote home closed toward the hosts' own files comes into its own.
    /// Each write reads its target first, a remote's leased on the version
    /// read (`a-records-write-is-all-or-nothing-from-the-version-it-read`).
    fn carry(&self, branch: &str) -> Result<Carried> {
        let routed = self.route(branch)?;
        let home = match &routed {
            None => self.own_home(branch)?,
            Some(r) => r.held_home(branch)?,
        };
        let own = || OwnHome {
            local: &self.local,
            branch,
        };
        let remote = |name: &str| -> Result<RemoteHome> {
            Ok(RemoteHome {
                refs: self.open(name)?,
                branch: branch.to_string(),
            })
        };
        let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let done = || Ok(());
        match home
            .as_ref()
            .and_then(|h| h.moving.as_ref().filter(|_| h.state == HomeState::Moving))
        {
            Some(moving) => {
                let chosen_at = moving.chosen_at.clone();
                let from: Box<dyn HomeStore + '_> = match &routed {
                    None => Box::new(own()),
                    Some(r) => Box::new(remote(r.remote())?),
                };
                let (to, owed): (Box<dyn HomeStore + '_>, Owed) = match moving.to.as_str() {
                    HERE => (Box::new(own()), Owed::Mine),
                    name => (Box::new(remote(name)?), Owed::All),
                };
                sluice_core::home::carry(
                    branch,
                    from.as_ref(),
                    to.as_ref(),
                    &self.host,
                    owed,
                    chosen_at,
                    &now,
                    &done,
                )
            }
            None if routed.is_none() => {
                for r in self.home_remotes(branch)? {
                    let closed_here = self
                        .held_home(&r, branch)?
                        .is_some_and(|h| h.closed_to() == Some(HERE));
                    if closed_here {
                        return sluice_core::home::carry(
                            branch,
                            &remote(&r)?,
                            &own(),
                            &self.host,
                            Owed::Mine,
                            None,
                            &now,
                            &done,
                        );
                    }
                }
                Ok(Carried::default())
            }
            None => Ok(Carried::default()),
        }
    }

    /// This host's own files where their home is closed, and each remote
    /// that may hold the branch whose home, as last fetched, is.
    fn closed_homes(&self, branch: &str) -> Result<Vec<String>> {
        let mut out = Vec::new();
        if self
            .own_home(branch)?
            .is_some_and(|h| h.state == HomeState::Closed)
        {
            out.push(HERE.to_string());
        }
        for r in self.home_remotes(branch)? {
            if self
                .held_home(&r, branch)?
                .is_some_and(|h| h.state == HomeState::Closed)
            {
                out.push(r);
            }
        }
        Ok(out)
    }

    /// A remote's closed home as last fetched, with no fetch.
    fn read_in(&self, branch: &str, home: &str) -> Result<Snapshot> {
        match home {
            HERE => self.local.read(branch),
            remote => self.open(remote)?.read_held(branch),
        }
    }

    fn read_finished_in(&self, branch: &str, home: &str, name: &str) -> Result<Option<Vec<u8>>> {
        match home {
            HERE => self.local.read_finished(branch, name),
            remote => self.open(remote)?.read_finished(branch, name),
        }
    }

    fn read(&self, branch: &str) -> Result<Snapshot> {
        let routed = self.route(branch)?;
        self.read_from.locked().insert(
            branch.into(),
            routed.as_ref().map(|r| r.remote().to_string()),
        );
        match routed {
            None => self.local.read(branch),
            Some(r) => r.read(branch),
        }
    }

    fn read_held(&self, branch: &str) -> Result<Snapshot> {
        match self.route(branch)? {
            None => self.local.read_held(branch),
            Some(r) => r.read_held(branch),
        }
    }

    fn stale(&self, branch: &str) -> Option<ReadRefused> {
        let own = || {
            let remote = self.routes.locked().get(branch)?.remote.clone()?;
            let r = self.remotes.locked().get(&remote).cloned()?;
            r.stale(branch)
        };
        own().or_else(|| self.seeded.get(branch).cloned())
    }

    fn refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        match self.route(branch)? {
            None => self.local.refusal(branch),
            Some(r) => r.refusal(branch),
        }
    }

    fn keep_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        match self.route(branch)? {
            None => self.local.keep_refusal(branch, doc),
            Some(r) => r.keep_refusal(branch, doc),
        }
    }

    fn intake_refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        match self.route(branch)? {
            None => self.local.intake_refusal(branch),
            Some(r) => r.intake_refusal(branch),
        }
    }

    fn keep_intake_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        match self.route(branch)? {
            None => self.local.keep_intake_refusal(branch, doc),
            Some(r) => r.keep_intake_refusal(branch, doc),
        }
    }

    fn pool_refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        match self.route(branch)? {
            None => self.local.pool_refusal(branch),
            Some(r) => r.pool_refusal(branch),
        }
    }

    fn keep_pool_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        match self.route(branch)? {
            None => self.local.keep_pool_refusal(branch, doc),
            Some(r) => r.keep_pool_refusal(branch, doc),
        }
    }

    fn read_finished(&self, branch: &str, name: &str) -> Result<Option<Vec<u8>>> {
        match self.route(branch)? {
            None => self.local.read_finished(branch, name),
            Some(r) => r.read_finished(branch, name),
        }
    }

    fn read_finished_held(&self, branch: &str, name: &str) -> Result<Option<Vec<u8>>> {
        match self.route(branch)? {
            None => self.local.read_finished(branch, name),
            Some(r) => r.read_finished_held(branch, name),
        }
    }

    fn read_all_finished(&self, branch: &str) -> Result<BTreeMap<String, Vec<u8>>> {
        match self.route(branch)? {
            None => self.local.read_all_finished(branch),
            Some(r) => r.read_all_finished(branch),
        }
    }

    /// Written where the branch is routed now, refused where a move took its
    /// records from the home they were read in. The first write into a home
    /// that holds no `home.json`, a branch routed by its policy, writes it,
    /// open, naming the home and the revision whose policy chose it.
    fn write(&self, branch: &str, read_at: u64, mut changes: Changes) -> Result<Written> {
        let routed = self.route(branch)?;
        let now = routed.as_ref().map(|r| r.remote().to_string());
        if let Some(read) = self.read_from.locked().get(branch) {
            if *read != now {
                return Ok(Written::Refused);
            }
        }
        let by_policy = self
            .routes
            .locked()
            .get(branch)
            .and_then(|r| r.by_policy.clone());
        if let Some(chosen_at) = by_policy {
            if !changes.put.contains_key(HOME_FILE) {
                let at = now.as_deref().unwrap_or(HERE);
                changes
                    .put
                    .insert(HOME_FILE.into(), to_document(&HomeDoc::open(at, chosen_at)));
            }
        }
        match routed {
            None => self.local.write(branch, read_at, changes),
            Some(r) => r.write(branch, read_at, changes),
        }
    }

    /// Every branch with records: this host's own, and every branch whose
    /// state is on one of the repository's remotes, as the last ask of the
    /// remote fetched them, read with no process.
    fn branches(&self) -> Result<Vec<String>> {
        let mut all = self.local.branches()?;
        let mut found = Vec::new();
        for remote in self.signed_remotes()? {
            let p = self.branches.on_remote(&remote)?;
            found.extend(
                super::remote_refs::fetched_branches(&p)?
                    .into_iter()
                    .map(|(b, _)| b),
            );
        }
        for b in found {
            if !all.contains(&b) {
                all.push(b);
            }
        }
        all.sort();
        Ok(all)
    }

    /// The count of the records that hold `branch`: its remote's where it
    /// is routed there, the host's own where its records are the host's,
    /// whatever other remote this binding has opened, so no new number
    /// repeats one the branch already holds.
    fn allocate_id(&self, branch: &str) -> Result<u64> {
        match self.route(branch)? {
            Some(r) => r.allocate_id(branch),
            None => self.local.allocate_id(branch),
        }
    }

    /// Of this host's own results, and the runs on every remote opened, each
    /// signer's verified with the key `branch`'s own policy lists for it at
    /// its revision and read for no signer it does not name
    /// ([`Records::signers_of`]), the lines `ask` names: from the host
    /// process's index in the host process, asked of it from a command, and
    /// read here otherwise.
    fn results_for(&self, branch: &str, ask: &ResultAsk) -> Result<Vec<u8>> {
        match self.results_from {
            ResultsFrom::Here => self.results_here(branch, ask),
            ResultsFrom::Indexed => self.results_indexed(branch, ask),
            ResultsFrom::Asked => {
                let asked = crate::host_process::client::Client::host()
                    .and_then(|c| c.results(&self.common, branch, ask));
                // A command reads no line of the results log itself.
                asked.map_err(|e| {
                    anyhow!("sluice's host process did not answer for {branch}'s results: {e:#}")
                })
            }
        }
    }

    /// Whether `branch`'s own policy at `at`, the list its runs are
    /// verified with there ([`Records::signers_at`]), lists the key this
    /// host signs with for the signer it signs as; read with no fetch, at
    /// the revision the round read. A host that signs nothing, or a
    /// binding for guarding, has no run that counts.
    fn verifies_own(&self, branch: &str, at: &Rev) -> Result<bool> {
        let Some(signing) = self.signing.as_ref().filter(|_| !self.guarding) else {
            return Ok(false);
        };
        let routed = self.route(branch)?;
        let signers = self.signers_at(
            branch,
            routed.as_ref().map(|r| r.remote()),
            Some(at.clone()),
        )?;
        let Some(listed) = signers.get(&signing.signer) else {
            return Ok(false);
        };
        Ok(listed.lists(&self.own_key(signing)?))
    }

    fn record_results(&self, lines: &[u8]) -> Result<()> {
        let lines: Vec<ResultLine> = parse_lines(lines)?;
        let mut by: BTreeMap<Option<String>, Vec<u8>> = BTreeMap::new();
        for l in &lines {
            let route = self.route(&l.branch)?.map(|r| r.remote().to_string());
            by.entry(route).or_default().extend(to_line(l));
        }
        for (route, bytes) in by {
            match route {
                None => self.local.record_results(&bytes)?,
                Some(remote) => {
                    let r = self.remotes.locked()[&remote].clone();
                    r.record_results(&bytes)?;
                }
            }
        }
        Ok(())
    }

    fn add_signed(&self, branch: &str, signer: &str, path: &str, record: &[u8]) -> Result<()> {
        match self.route(branch)? {
            None => self.local.add_signed(branch, signer, path, record),
            Some(r) => r.add_signed(branch, signer, path, record),
        }
    }

    fn keep_logs(&self, branch: &str, candidate: &str, logs: &RunLogs) -> Result<RunLogs> {
        match self.route(branch)? {
            None => self.local.keep_logs(branch, candidate, logs),
            Some(r) => r.keep_logs(branch, candidate, logs),
        }
    }

    fn progress(&self, branch: &str) -> Result<BTreeMap<String, Vec<TaskProgress>>> {
        match self.route(branch)? {
            None => self.local.progress(branch),
            Some(r) => r.progress(branch),
        }
    }

    fn put_progress(
        &self,
        branch: &str,
        candidate: &str,
        tasks: Option<&[TaskProgress]>,
    ) -> Result<()> {
        match self.route(branch)? {
            None => self.local.put_progress(branch, candidate, tasks),
            Some(r) => r.put_progress(branch, candidate, tasks),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use sluice_core::records::{parse_lines, to_line, HomeDoc, ResultKind, ResultLine, HOME_FILE};
    use sluice_seams::{read_refused, Changes, Enforced, Outcome, ResultAsk, Rev, State, Written};
    use ssh_key::{Algorithm, PrivateKey};

    use super::Records;
    use crate::profiles::branches::Branches;
    use crate::profiles::local_files::LocalFiles;
    use crate::profiles::local_refs::LocalRefs;
    use crate::profiles::pushed_refs::fake::{commit_over, World, TRACKING};
    use crate::profiles::remote_refs::{RemoteRefs, Signing};
    use crate::scratch_repo::ScratchRepo;

    fn key() -> PrivateKey {
        PrivateKey::random(&mut rand_core::OsRng, Algorithm::Ed25519).unwrap()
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

    /// A policy keeping `main` and `release` on origin, naming each signer
    /// in `signers` with its keys, every one trusted.
    fn signers_policy(signers: &[(&str, &[&PrivateKey])]) -> String {
        let mut out = String::new();
        for (name, keys) in signers {
            let lines: Vec<String> = keys
                .iter()
                .map(|k| format!("{name} {}", k.public_key().to_openssh().unwrap()))
                .collect();
            out += &format!("[signers.{name}]\nssh = \"{}\"\n\n", lines.join("\\n"));
        }
        let trust: Vec<String> = signers.iter().map(|(n, _)| format!("\"{n}\"")).collect();
        for b in ["main", "release"] {
            out += &format!(
                "[branches.{b}]\nremote = \"origin\"\ntrust = [{}]\n\n",
                trust.join(", ")
            );
        }
        out
    }

    /// A world whose `origin` holds `main` with `policy` as its policy.
    fn under(kit: &weir_resident::kit::Kit, name: &str, policy: &str) -> World {
        World::new(kit, name, &[(".config/sluice.toml", policy)])
    }

    /// `repo`'s records, as a command binds them, reaching `origin`
    /// through the world's way and signing as `signing` where it names a
    /// signer and the file of its key.
    fn records_signing(
        world: &World,
        repo: &ScratchRepo,
        signing: Option<crate::instance::Signing>,
    ) -> Records {
        let policy = Arc::new(crate::retry::Policy::command().recording());
        let branches = Branches::open_as(repo.path(), None, policy, world.programs())
            .unwrap()
            .through(world.remotes.clone());
        Records::new(&repo.git_dir(), branches, signing)
    }

    /// `repo`'s records, as a command binds them, verifying nothing it
    /// signs.
    fn records(world: &World, repo: &ScratchRepo) -> Records {
        records_signing(world, repo, None)
    }

    /// `repo`'s records of `origin` alone, as another host's profile
    /// writes them, signing as `signing` where it names a signer.
    fn remote(
        world: &World,
        repo: &ScratchRepo,
        signing: Option<(&str, &PrivateKey)>,
    ) -> RemoteRefs {
        RemoteRefs::new(
            &repo.git_dir(),
            Arc::new(world.pushed(repo)),
            signing.map(|(signer, key)| Signing {
                signer: signer.into(),
                key: key.clone(),
            }),
        )
    }

    /// A key file of `k`'s, as a host's `[signing]` names one, in a folder
    /// of its own under the kit's state folder.
    fn key_file(state: &std::path::Path, k: &PrivateKey) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        static FILES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = FILES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = state.join(format!("keys-{n}"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("signing");
        k.write_openssh_file(&path, ssh_key::LineEnding::LF)
            .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        path
    }

    /// The revision `repo`'s ref `name` holds.
    fn at(repo: &ScratchRepo, name: &str) -> Rev {
        LocalRefs::open(repo.path())
            .unwrap()
            .read_ref(name)
            .unwrap()
            .unwrap_or_else(|| panic!("{name} is in the repository"))
    }

    /// `branch` of `repo` moved on by a commit over it holding `files`,
    /// pushed to `origin` with its tracking ref, as `git push` leaves
    /// them: the commit.
    fn pushed_change(
        world: &World,
        repo: &ScratchRepo,
        branch: &str,
        files: &[(&str, &str)],
    ) -> Rev {
        let name = format!("refs/heads/{branch}");
        let from = at(repo, &name);
        let moved = commit_over(repo, &from, files);
        repo.set_ref(&name, &moved);
        world.push(repo, &moved, &name);
        repo.set_ref(&format!("refs/remotes/origin/{branch}"), &moved);
        moved
    }

    /// A branch `name` of `repo` made from `from` by a commit holding
    /// `files`, pushed to `origin` as a person pushes a branch where
    /// `push` says so: the commit.
    fn branch(
        world: &World,
        repo: &ScratchRepo,
        name: &str,
        from: &str,
        files: &[(&str, &str)],
        push: bool,
    ) -> Rev {
        let base = at(repo, &format!("refs/heads/{from}"));
        let made = commit_over(repo, &base, files);
        repo.set_ref(&format!("refs/heads/{name}"), &made);
        if push {
            world.push(repo, &made, &format!("refs/heads/{name}"));
            repo.set_ref(&format!("refs/remotes/origin/{name}"), &made);
        }
        made
    }

    fn ran(task: &str, outcome: Outcome) -> ResultLine {
        ResultLine {
            schema: sluice_core::records::RESULT_SCHEMA.into(),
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

    /// A pass of `task` on a combination of `branch`.
    fn passed_on(task: &str, branch: &str) -> ResultLine {
        let mut l = ran(task, Outcome::Pass);
        l.branch = branch.into();
        l
    }

    /// `ls` signed as `signer` with `k`, added to its ref on origin from
    /// `repo`.
    fn sign(world: &World, repo: &ScratchRepo, signer: &str, k: &PrivateKey, ls: &[ResultLine]) {
        let bytes: Vec<u8> = ls.iter().flat_map(to_line).collect();
        remote(world, repo, Some((signer, k)))
            .record_results(&bytes)
            .unwrap();
    }

    /// The tasks of the signed runs `branch`'s gate reads, in order.
    fn signed(r: &Records, branch: &str) -> Vec<String> {
        let mut tasks: Vec<String> =
            parse_lines::<ResultLine>(&r.results_for(branch, &ResultAsk::every()).unwrap())
                .unwrap()
                .into_iter()
                .filter(|l| l.signer.is_some())
                .map(|l| l.task)
                .collect();
        tasks.sort();
        tasks
    }

    /// A host whose `main` and `release` keep their records on origin,
    /// each branch's records written once from another host: the world,
    /// this host's clone, and the other host's records of origin, with
    /// its clone.
    fn asked(
        kit: &weir_resident::kit::Kit,
        name: &str,
    ) -> (World, ScratchRepo, (RemoteRefs, ScratchRepo)) {
        let world = under(kit, name, &signers_policy(&[("box", &[&key()])]));
        let main = world.on_origin("refs/heads/main").unwrap();
        world.origin.set_ref("refs/heads/release", &main);
        let a = world.clone("a");
        a.set_ref("refs/heads/release", &main);
        let b = world.clone("b");
        let other = remote(&world, &b, None);
        for branch in ["main", "release"] {
            other
                .write(branch, 0, put(&[("branch.json", "{}\n")]))
                .unwrap();
        }
        (world, a, (other, b))
    }

    /// `other`'s next write of `branch`'s records.
    fn write_elsewhere(other: &RemoteRefs, branch: &str) {
        let at = other.read(branch).unwrap().version;
        let mut c = Changes::default();
        c.append.insert("log.jsonl".into(), b"{}\n".to_vec());
        assert!(matches!(
            other.write(branch, at, c).unwrap(),
            Written::Written(_)
        ));
    }

    /// An ask of origin is one fetch for both branches' records, each read
    /// from what it brought with no fetch of its own; an ask within the
    /// floor joins the last; a branch whose records are added on origin is
    /// listed after the next ask.
    #[test]
    fn one_ask_brings_every_branchs_records() {
        crate::in_kit(|kit, _| {
            let (world, a, (other, _b)) = asked(&kit, "records-ask");
            let r = records(&world, &a);
            r.fetch_work("main").unwrap();
            let before = world.remotes.made("fetch");
            r.fetch_work("main").unwrap();
            assert_eq!(world.remotes.made("fetch"), before, "within the floor");
            super::super::fetches::floor_passes();
            r.fetch_work("main").unwrap();
            assert_eq!(
                world.remotes.made("fetch"),
                before + 1,
                "one fetch for two branches"
            );
            for branch in ["main", "release"] {
                let held = r.read_held(branch).unwrap();
                assert_eq!(held.version, 1, "{branch}");
                assert_eq!(held.files["branch.json"], b"{}\n", "{branch}");
                assert_eq!(r.stale(branch), None, "{branch}");
            }
            assert_eq!(
                world.remotes.made("fetch"),
                before + 1,
                "held, nothing fetched"
            );
            assert_eq!(r.branches().unwrap(), ["main", "release"]);

            other
                .write("bolt/y", 0, put(&[("branch.json", "{}\n")]))
                .unwrap();
            assert_eq!(r.branches().unwrap(), ["main", "release"]);
            super::super::fetches::floor_passes();
            r.fetch_work("main").unwrap();
            assert_eq!(r.branches().unwrap(), ["bolt/y", "main", "release"]);
        })
    }

    /// `a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them@31f5f6683fe2`:
    /// a pool's machine whose repository names `origin` and holds nothing
    /// of it, as a CodeBuild sign build's, reads none of `main`'s records,
    /// and an ask of `main`, whose remote it cannot read with no revision
    /// of `main`, calls no remote; its ask of every remote brings them in
    /// one call.
    #[test]
    fn a_repository_that_holds_nothing_reads_the_records_once_it_asks_every_remote() {
        crate::in_kit(|kit, _| {
            let (world, _a, _other) = asked(&kit, "records-ask-every-remote");
            let empty = ScratchRepo::new(kit.state(), "records-ask-every-remote-empty");
            empty.config(&format!(
                "[remote \"origin\"]\n\turl = {}\n",
                world.origin.path().display()
            ));
            let r = records(&world, &empty);
            assert!(r.read("main").unwrap().files.is_empty(), "nothing held");
            let before = world.remotes.made("fetch");
            sluice_seams::Branch::ask(&r.branches, "main").unwrap();
            assert_eq!(world.remotes.made("fetch"), before, "no remote to ask");
            assert!(r.read("main").unwrap().files.is_empty());

            sluice_seams::Branch::ask_every_remote(&r.branches).unwrap();
            assert_eq!(world.remotes.made("fetch"), before + 1, "one call");
            let read = r.read("main").unwrap();
            assert_eq!(read.version, 1);
            assert_eq!(read.files["branch.json"], b"{}\n");
        })
    }

    /// An ask origin refuses leaves both branches read as last fetched, each
    /// stale in the remote's words, and the ask a refused read; an ask within the
    /// wait after it gets the refusal, and the next ask after the wait,
    /// answered, ends it
    /// (`each-host-reads-a-shared-branchs-records-while-another-is-unreachable`).
    #[test]
    fn a_refused_ask_leaves_every_branch_as_last_fetched() {
        crate::in_kit(|kit, _| {
            let (world, a, (other, _b)) = asked(&kit, "records-ask-refused");
            let r = records(&world, &a);
            r.fetch_work("main").unwrap();
            write_elsewhere(&other, "main");
            let away = world.origin.path().with_extension("away");
            std::fs::rename(world.origin.path(), &away).unwrap();
            super::super::fetches::floor_passes();
            let asked = r.fetch_work("main");
            let held: Vec<_> = ["main", "release"]
                .iter()
                .map(|b| (r.read_held(b).unwrap().version, r.stale(b)))
                .collect();
            std::fs::rename(&away, world.origin.path()).unwrap();
            assert!(
                read_refused(&asked.unwrap_err()).is_some(),
                "the ask refused"
            );
            for (version, stale) in held {
                assert_eq!(version, 1, "as last fetched");
                let stale = stale.expect("stale");
                assert_eq!(stale.remote, "origin");
                assert!(
                    stale
                        .said
                        .contains("does not appear to be a git repository"),
                    "{stale:?}"
                );
            }
            assert!(r.fetch_work("main").is_err(), "the wait's refusal");
            assert!(r.stale("main").is_some(), "the wait's refusal");
            super::super::fetches::floor_passes();
            r.fetch_work("main").unwrap();
            assert_eq!(r.stale("main"), None);
            assert_eq!(r.read_held("main").unwrap().version, 2);
        })
    }

    /// `a-host-fetches-only-for-an-act-even-under-load@c0d95988d7a2`: a
    /// round's read of a branch, as every read, reads its records as the
    /// last ask fetched them; a write leased on them that another host's
    /// write refused fetches them again, as a part of the write; the next
    /// ask brings them.
    #[test]
    fn a_rounds_read_fetches_nothing() {
        crate::in_kit(|kit, _| {
            let (world, a, (other, _b)) = asked(&kit, "records-ask-round");
            let r = records(&world, &a);
            r.fetch_work("main").unwrap();
            write_elsewhere(&other, "main");
            let before = world.remotes.made("fetch");
            assert_eq!(r.read_held("main").unwrap().version, 1);
            assert_eq!(r.read("main").unwrap().version, 1);
            assert_eq!(world.remotes.made("fetch"), before, "no read fetched");
            let refused = r.write("main", 1, put(&[("branch.json", "{\"a\":1}\n")]));
            assert!(matches!(refused.unwrap(), Written::Refused));
            assert_eq!(world.remotes.made("fetch"), before + 1, "the write's own");
            assert_eq!(r.read("main").unwrap().version, 2);
            super::super::fetches::floor_passes();
            r.fetch_work("main").unwrap();
            assert_eq!(world.remotes.made("fetch"), before + 2);
        })
    }

    /// `a-host-fetches-only-for-an-act-even-under-load@c0d95988d7a2`: ten
    /// minutes of reads every 100 milliseconds, of each branch's records
    /// as a round and a tick read them, its revision as held, the runs,
    /// the signs of life, the branches and their staleness, call no
    /// remote; twenty asks within a floor make one call, and asks a floor
    /// apart one each.
    #[test]
    fn reads_call_no_remote() {
        crate::in_kit(|kit, _| {
            let (world, a, (other, _b)) = asked(&kit, "records-reads-under-load");
            let r = records(&world, &a);
            r.fetch_work("main").unwrap();
            // Host a's reads; another host's writes push, and fetch nothing.
            let calls = || world.remotes.made("fetch") + world.remotes.made("ls-remote");
            let before = calls();
            let tenth = std::time::Duration::from_millis(100);
            for n in 0..6000 {
                if n % 600 == 0 {
                    write_elsewhere(&other, "main");
                }
                for branch in ["main", "release"] {
                    r.read(branch).unwrap();
                    r.read_held(branch).unwrap();
                    let _ = r.stale(branch);
                    let _ = sluice_seams::Branch::held(&r.branches, branch).unwrap();
                }
                r.branches().unwrap();
                r.beats().unwrap();
                tokio::runtime::Handle::current().block_on(tokio::time::advance(tenth));
            }
            assert_eq!(calls(), before, "{:?}", world.remotes.calls());
            super::super::fetches::floor_passes();
            for _ in 0..20 {
                r.fetch_work("main").unwrap();
                tokio::runtime::Handle::current()
                    .block_on(tokio::time::advance(std::time::Duration::from_millis(400)));
            }
            assert_eq!(calls(), before + 1, "twenty asks within a floor");
            for n in 2..=4 {
                super::super::fetches::floor_passes();
                r.fetch_work("main").unwrap();
                assert_eq!(calls(), before + n, "asks a floor apart");
            }
        })
    }

    /// A world whose `main` names `main`'s signers and whose `release`, a
    /// branch of it on origin too, names `release`'s; and a host's clone
    /// holding both.
    fn branches_on_origin(
        kit: &weir_resident::kit::Kit,
        name: &str,
        main: &[(&str, &[&PrivateKey])],
        release: &[(&str, &[&PrivateKey])],
    ) -> (World, ScratchRepo) {
        let world = under(kit, name, &signers_policy(main));
        let a = world.clone("a");
        let policy = signers_policy(release);
        branch(
            &world,
            &a,
            "release",
            "main",
            &[(".config/sluice.toml", &policy)],
            true,
        );
        (world, a)
    }

    /// `main` lists key A for `box` and `release` key B; each branch's
    /// runs are verified with its own key, whichever branch one binding
    /// reads first.
    #[test]
    fn each_branch_reads_runs_with_its_own_key_whichever_is_read_first() {
        crate::in_kit(|kit, _| {
            let (ka, kb) = (key(), key());
            let (world, a) = branches_on_origin(
                &kit,
                "records-own-keys",
                &[("box", &[&ka])],
                &[("box", &[&kb])],
            );
            sign(&world, &a, "box", &ka, &[passed_on("a:test", "main")]);
            sign(&world, &a, "box", &kb, &[passed_on("b:test", "release")]);
            for order in [["main", "release"], ["release", "main"]] {
                let r = records(&world, &a);
                let read: BTreeMap<&str, Vec<String>> =
                    order.iter().map(|b| (*b, signed(&r, b))).collect();
                assert_eq!(read["main"], ["a:test"], "read {order:?}");
                assert_eq!(read["release"], ["b:test"], "read {order:?}");
            }
        })
    }

    /// A host signing as `box` with key A has runs that count for `main`,
    /// whose policy lists A, and none for `release`, whose policy lists B
    /// for `box`; a host that signs nothing has none; each branch's list is
    /// read once at a revision
    /// (`a-run-is-taken-only-by-its-system-and-a-listed-key`).
    #[test]
    fn a_hosts_runs_count_only_where_the_branch_lists_its_key() {
        crate::in_kit(|kit, _| {
            let (ka, kb) = (key(), key());
            let (world, a) = branches_on_origin(
                &kit,
                "records-own-claims",
                &[("box", &[&ka])],
                &[("box", &[&kb])],
            );
            let path = key_file(kit.state(), &ka);
            let r = records_signing(
                &world,
                &a,
                Some(crate::instance::Signing {
                    signer: "box".into(),
                    key: path,
                }),
            );
            let (main, release) = (at(&a, "refs/heads/main"), at(&a, "refs/heads/release"));
            assert!(r.verifies_own("main", &main).unwrap());
            assert!(!r.verifies_own("release", &release).unwrap());
            assert!(!records(&world, &a).verifies_own("main", &main).unwrap());
            assert_eq!(r.lists_read(), 2, "no read again at a revision read");
            assert!(r.verifies_own("main", &main).unwrap());
            assert_eq!(r.lists_read(), 2);
        })
    }

    /// A signer only the second branch names counts for it; a key added to
    /// `main` on origin while a binding lives counts once the host fetched
    /// the revision, its policy read again once for the move and not again
    /// while the revision stands.
    #[test]
    fn a_signer_only_the_second_branch_names_and_a_key_added_later_count() {
        crate::in_kit(|kit, _| {
            let (ka, kb, kc) = (key(), key(), key());
            let (world, a) = branches_on_origin(
                &kit,
                "records-later-key",
                &[("box", &[&ka])],
                &[("box", &[&ka]), ("ci", &[&kc])],
            );
            sign(&world, &a, "box", &ka, &[passed_on("a:test", "main")]);
            sign(&world, &a, "box", &kb, &[passed_on("b:test", "main")]);
            sign(&world, &a, "ci", &kc, &[passed_on("c:test", "release")]);
            let r = records(&world, &a);
            assert_eq!(signed(&r, "main"), ["a:test"]);
            assert_eq!(signed(&r, "release"), ["a:test", "c:test"]);
            let read = r.lists_read();
            assert_eq!(signed(&r, "main"), ["a:test"]);
            assert_eq!(r.lists_read(), read, "nothing moved, nothing read");

            world.moved(
                "main",
                &[(
                    ".config/sluice.toml",
                    &signers_policy(&[("box", &[&ka, &kb])]),
                )],
            );
            world.fetch(&a, &[TRACKING]);
            assert_eq!(signed(&r, "main"), ["a:test", "b:test"]);
            assert_eq!(r.lists_read(), read + 1, "read again for the move");
            assert_eq!(signed(&r, "main"), ["a:test", "b:test"]);
            assert_eq!(r.lists_read(), read + 1, "not again at the same revision");
            assert_eq!(signed(&r, "release"), ["a:test", "c:test"]);
        })
    }

    /// `release` is routed to origin, which holds no `release`, and
    /// the host's own `release` names `box`: no signed run counts for it,
    /// while `main`, which origin holds, reads box's run.
    #[test]
    fn a_branch_its_remote_does_not_hold_reads_no_signed_run() {
        crate::in_kit(|kit, _| {
            let ka = key();
            let world = under(&kit, "records-unheld", &signers_policy(&[("box", &[&ka])]));
            let a = world.clone("a");
            branch(
                &world,
                &a,
                "release",
                "main",
                &[("notes", "only here\n")],
                false,
            );
            sign(&world, &a, "box", &ka, &[passed_on("a:test", "release")]);
            let r = records(&world, &a);
            assert!(r.route("release").unwrap().is_some(), "routed to origin");
            assert!(signed(&r, "release").is_empty());
            assert_eq!(signed(&r, "main"), ["a:test"]);
        })
    }

    /// A round of a branch whose records are on its remote keeps its run's
    /// tasks under the lock the records seam took for it, and keeps none
    /// without that lock (swb-1, 2026-11-12: every round of a branch on its
    /// remote with a run testing refused at its tasks, so it wrote nothing).
    #[test]
    fn a_branch_on_its_remote_keeps_its_tasks_under_the_lock_its_records_took() {
        crate::in_kit(|kit, _| {
            use sluice_seams::{TaskProgress, TaskState};
            let world = under(
                &kit,
                "records-tasks",
                &signers_policy(&[("box", &[&key()])]),
            );
            let a = world.clone("a");
            let r = records(&world, &a);
            assert!(r.route("main").unwrap().is_some(), "routed to origin");
            let tasks = [TaskProgress {
                target: "a:test".into(),
                state: TaskState::Running,
                started: None,
                ended: None,
                exit: None,
            }];
            assert!(r.put_progress("main", "c1", Some(&tasks)).is_err());
            {
                let _g = r.lock("main").unwrap().expect("main's lock is free");
                r.put_progress("main", "c1", Some(&tasks)).unwrap();
                assert_eq!(r.progress("main").unwrap()["c1"], tasks);
            }
            assert!(r.put_progress("main", "c1", None).is_err());
            assert_eq!(r.progress("main").unwrap()["c1"], tasks);
            {
                let _g = r.wait_lock("main").unwrap();
                r.put_progress("main", "c1", None).unwrap();
            }
            assert!(r.progress("main").unwrap().is_empty());
        })
    }

    /// `scratch` keeps its records in the host's own files and its policy
    /// names no signer; `main` on origin names `box`. None of box's runs is
    /// read for `scratch`.
    #[test]
    fn a_branch_in_the_hosts_own_files_reads_with_its_own_list() {
        crate::in_kit(|kit, _| {
            let ka = key();
            let world = under(
                &kit,
                "records-own-files",
                &signers_policy(&[("box", &[&ka])]),
            );
            let a = world.clone("a");
            let scratch = [(".config/sluice.toml", "[branches.scratch]\n")];
            branch(&world, &a, "scratch", "main", &scratch, false);
            sign(&world, &a, "box", &ka, &[passed_on("a:test", "scratch")]);
            let r = records(&world, &a);
            assert_eq!(signed(&r, "main"), ["a:test"]);
            assert!(r.route("scratch").unwrap().is_none(), "in the host's files");
            assert!(signed(&r, "scratch").is_empty());
        })
    }

    /// With origin's records open for `main`, `scratch`, whose records are
    /// the host's own and which holds #1 to
    /// #3, takes its next number from the host's count, never origin's,
    /// and so never one it holds; `main` takes origin's (switchboard-kit's
    /// main on 2026-11-12, given #52 and #53 again from GitHub's count
    /// while the host's stood at 267).
    #[test]
    fn a_branch_in_the_hosts_own_files_numbers_from_the_hosts_count() {
        crate::in_kit(|kit, _| {
            let world = under(
                &kit,
                "records-own-count",
                &signers_policy(&[("box", &[&key()])]),
            );
            let a = world.clone("a");
            let scratch = [(".config/sluice.toml", "[branches.scratch]\n")];
            branch(&world, &a, "scratch", "main", &scratch, false);
            let own = LocalFiles::new(&a.git_dir());
            let held: Vec<(String, String)> = (0..3)
                .map(|_| own.allocate_id("scratch").unwrap())
                .map(|id| {
                    (
                        format!("submissions/{id}.json"),
                        format!(
                            "{{\"schema\":\"sluice/submission@1\",\"id\":{id},\"branch\":\"scratch\",\"state\":\"queued\"}}\n"
                        ),
                    )
                })
                .collect();
            {
                let _g = own.lock("scratch").unwrap().unwrap();
                let files: Vec<(&str, &str)> = held.iter().map(|(p, d)| (&p[..], &d[..])).collect();
                own.write("scratch", 0, put(&files)).unwrap();
            }
            let r = records(&world, &a);
            assert!(r.route("main").unwrap().is_some(), "origin's records open");
            assert!(r.route("scratch").unwrap().is_none(), "in the host's files");
            let next = r.allocate_id("scratch").unwrap();
            assert_eq!(next, 4, "the host's count");
            let holds = r.read("scratch").unwrap();
            assert!(!holds
                .files
                .contains_key(&format!("submissions/{next}.json")));
            assert_eq!(r.allocate_id("main").unwrap(), 1, "origin's count");
            assert_eq!(r.allocate_id("scratch").unwrap(), 5);
        })
    }

    /// A submission's document, `id` on `branch` from `worktree`.
    fn submission_doc(id: u64, branch: &str, worktree: &str) -> String {
        format!(
            "{{\"schema\":\"sluice/submission@1\",\"id\":{id},\"branch\":\"{branch}\",\
             \"head\":\"h{id}\",\"from\":{{\"agent\":\"a\",\"worktree\":\"{worktree}\"}},\
             \"submitted\":\"t\",\"after\":[],\"priority\":0,\"attempt\":1,\"state\":\"queued\"}}\n"
        )
    }

    /// Write submission `id` to `branch` through `r`, as a submit does:
    /// under the branch's lock, from the version read.
    fn submit_through(r: &Records, branch: &str, id: u64) -> Written {
        let _g = r.wait_lock(branch).unwrap();
        let at = r.read(branch).unwrap().version;
        let doc = submission_doc(id, branch, &format!("unit/{id}"));
        r.write(
            branch,
            at,
            put(&[(&format!("submissions/{id}.json"), &doc)]),
        )
        .unwrap()
    }

    /// The home document among `files`, as read.
    fn home_of(files: &BTreeMap<String, Vec<u8>>) -> Option<HomeDoc> {
        files
            .get(HOME_FILE)
            .map(|b| serde_json::from_slice(b).unwrap())
    }

    /// The refs `origin` holds under `prefix`.
    fn on_origin(world: &World, prefix: &str) -> Vec<String> {
        LocalRefs::open(world.origin.path())
            .unwrap()
            .refs_under(prefix)
            .unwrap()
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    /// satisfies: `a-queues-home-is-read-from-its-records-and-moves-in-written-steps`:
    /// a policy that names another home does not move the reading: `main`'s
    /// queue open in this host's own files stays read and written there
    /// after a landing brings a policy naming signers and `remote =
    /// "origin"`, by a binding made afresh as by one already bound, until a
    /// move closes it; origin is given no state of it.
    #[test]
    fn a_branchs_home_is_read_from_its_records_not_its_policy() {
        crate::in_kit(|kit, _| {
            use sluice_core::records::{HomeState, HERE};
            let k = key();
            let world = under(
                &kit,
                "records-home-records",
                "[branches.main]\nremote = \"origin\"\n",
            );
            let a = world.clone("a");
            let r = records(&world, &a);
            assert_eq!(submit_through(&r, "main", 1), Written::Written(1));
            let own =
                home_of(&r.read("main").unwrap().files).expect("its first write wrote its home");
            assert_eq!((own.at.as_str(), own.state), (HERE, HomeState::Open));

            let signed = signers_policy(&[("box", &[&k])]);
            pushed_change(&world, &a, "main", &[(".config/sluice.toml", &signed)]);
            for r in [r, records(&world, &a)] {
                r.next_pass();
                assert!(r.route("main").unwrap().is_none(), "this host's own files");
                assert!(matches!(submit_through(&r, "main", 2), Written::Written(_)));
                let read = r.read("main").unwrap();
                assert!(read.files.contains_key("submissions/1.json"));
                assert_eq!(home_of(&read.files), Some(own.clone()));
                // Written again by the next binding: back to one submission.
                let _g = r.wait_lock("main").unwrap();
                let at = r.read("main").unwrap().version;
                let mut c = put(&[]);
                c.remove.insert("submissions/2.json".into());
                r.write("main", at, c).unwrap();
            }
            assert!(
                on_origin(&world, "refs/sluice/state/").is_empty(),
                "origin holds no state of main"
            );
        })
    }

    /// satisfies: `a-queues-home-is-read-from-its-records-and-moves-in-written-steps`:
    /// a host with no records of the branch reads its home from its remote:
    /// host A's queue of `bolt/x` is open on origin, and its policy has
    /// since dropped its signers; host B, holding no records of it, reads
    /// its home from origin's state as its tick fetched it, not from the
    /// policy at its head, and its submission is written there under
    /// origin's next number, origin's home as A wrote it.
    #[test]
    fn a_host_with_no_records_of_a_branch_finds_its_home_on_the_remote() {
        crate::in_kit(|kit, _| {
            let k = key();
            let world = under(
                &kit,
                "records-home-found",
                &signers_policy(&[("box", &[&k])]),
            );
            let a = world.clone("a");
            let signed_x = signers_policy(&[("box", &[&k])])
                .replace("[branches.release]", "[branches.\"bolt/x\"]");
            branch(
                &world,
                &a,
                "bolt/x",
                "main",
                &[(".config/sluice.toml", &signed_x)],
                true,
            );
            let ra = records(&world, &a);
            assert!(
                ra.route("bolt/x").unwrap().is_some(),
                "by its policy, origin"
            );
            let first = ra.allocate_id("bolt/x").unwrap();
            assert_eq!(submit_through(&ra, "bolt/x", first), Written::Written(1));
            let homed = home_of(&ra.read("bolt/x").unwrap().files).expect("written on origin");
            assert_eq!(homed.at, "origin");
            // A landing drops bolt/x's signers; its remote stays named.
            let unsigned = "[branches.\"bolt/x\"]\nremote = \"origin\"\n";
            pushed_change(&world, &a, "bolt/x", &[(".config/sluice.toml", unsigned)]);

            let b = world.clone("b");
            b.set_ref("refs/heads/bolt/x", &at(&b, "refs/remotes/origin/bolt/x"));
            let rb = records(&world, &b);
            let own = LocalFiles::new(&b.git_dir());
            assert!(own.read("bolt/x").unwrap().files.is_empty());
            rb.fetch_work("main").unwrap();
            assert!(
                rb.route("bolt/x").unwrap().is_some(),
                "origin, as its records say"
            );
            let next = rb.allocate_id("bolt/x").unwrap();
            assert_eq!(next, first + 1, "origin's next number");
            assert_eq!(submit_through(&rb, "bolt/x", next), Written::Written(2));
            let on = rb.read("bolt/x").unwrap();
            assert!(on.files.contains_key(&format!("submissions/{next}.json")));
            assert_eq!(home_of(&on.files), Some(homed));
            assert!(own.read("bolt/x").unwrap().files.is_empty());
        })
    }

    /// satisfies: `a-queues-home-is-read-from-its-records-and-moves-in-written-steps`,
    /// `a-branch-that-cannot-be-read-is-refused-alone`: this host's own
    /// files and origin's state of `bolt/x` both hold an open home, origin's
    /// come from this host's own files, so its queue is in two places: a
    /// read, a lock and a write of `bolt/x` are refused naming both homes,
    /// and `main` is read as before.
    #[test]
    fn two_open_homes_refuse_the_branch_naming_both() {
        crate::in_kit(|kit, _| {
            use sluice_core::records::{to_document, CameFrom, HERE};
            let k = key();
            let world = under(
                &kit,
                "records-two-homes",
                &signers_policy(&[("box", &[&k])]),
            );
            let a = world.clone("a");
            let signed_x = signers_policy(&[("box", &[&k])])
                .replace("[branches.release]", "[branches.\"bolt/x\"]");
            branch(
                &world,
                &a,
                "bolt/x",
                "main",
                &[(".config/sluice.toml", &signed_x)],
                true,
            );
            let mut theirs = HomeDoc::open("origin", None);
            theirs.came_from = Some(CameFrom {
                home: HERE.into(),
                host: Some("host-a".into()),
                carried: BTreeMap::new(),
            });
            remote(&world, &a, None)
                .write(
                    "bolt/x",
                    0,
                    put(&[(HOME_FILE, &String::from_utf8(to_document(&theirs)).unwrap())]),
                )
                .unwrap();
            let own = LocalFiles::new(&a.git_dir());
            {
                let _g = own.lock("bolt/x").unwrap().unwrap();
                let doc = String::from_utf8(to_document(&HomeDoc::open(HERE, None))).unwrap();
                own.write("bolt/x", 0, put(&[(HOME_FILE, &doc)])).unwrap();
            }
            let r = records(&world, &a).as_host("host-a");
            r.fetch_work("main").unwrap();
            let said = r.read("bolt/x").unwrap_err().to_string();
            assert!(
                said.contains("this host's own files") && said.contains("origin"),
                "{said}"
            );
            assert!(r.lock("bolt/x").is_err());
            assert!(r.write("bolt/x", 1, put(&[])).is_err());
            assert!(
                r.read("main").is_ok(),
                "every other branch is read as before"
            );
        })
    }

    /// satisfies: `a-queues-home-is-read-from-its-records-and-moves-in-written-steps`:
    /// a branch with no home anywhere has one written by its first write,
    /// on origin naming origin and the revision whose policy chose it
    /// where that policy has `[signers.box]` and `remote = "origin"` for
    /// it, the host's own files left unwritten; and in the host's own
    /// files naming them where the policy names no signers, nothing under
    /// `refs/sluice/` pushed.
    #[test]
    fn the_first_write_writes_the_home_its_policy_chose() {
        crate::in_kit(|kit, _| {
            use sluice_core::records::{HomeState, HERE};
            let k = key();
            let world = under(
                &kit,
                "records-first-home",
                &signers_policy(&[("box", &[&k])]),
            );
            let a = world.clone("a");
            let chose = at(&a, "refs/heads/main");
            let r = records(&world, &a);
            assert_eq!(submit_through(&r, "main", 1), Written::Written(1));
            let on = remote(&world, &a, None).read("main").unwrap();
            assert!(on.files.contains_key("submissions/1.json"));
            let home = home_of(&on.files).expect("origin holds main's home");
            assert_eq!(
                (home.at.as_str(), home.state, home.chosen_at),
                ("origin", HomeState::Open, Some(chose))
            );
            let own = LocalFiles::new(&a.git_dir());
            assert!(
                own.read("main").unwrap().files.is_empty(),
                "the host's own files are not written"
            );

            let local = under(
                &kit,
                "records-first-home-local",
                "[branches.main]\nremote = \"origin\"\n",
            );
            let b = local.clone("b");
            let chose = at(&b, "refs/heads/main");
            let r = records(&local, &b);
            assert_eq!(submit_through(&r, "main", 1), Written::Written(1));
            let read = LocalFiles::new(&b.git_dir()).read("main").unwrap();
            assert!(read.files.contains_key("submissions/1.json"));
            let home = home_of(&read.files).expect("the host's own files hold main's home");
            assert_eq!(
                (home.at.as_str(), home.state, home.chosen_at),
                (HERE, HomeState::Open, Some(chose))
            );
            assert!(
                on_origin(&local, "refs/sluice/").is_empty(),
                "nothing pushed"
            );
            assert_eq!(local.remotes.made("push"), 0);
        })
    }

    /// The key in KMS a CodeBuild pool's sign build signs with, by its ARN.
    const KMS_KEY: &str =
        "arn:aws:kms:us-east-1:111122223333:key/1234abcd-12ab-34cd-56ef-1234567890ab";

    /// `key`'s public half as KMS's `GetPublicKey` answers it and the
    /// policy lists it: the base64 of its DER SubjectPublicKeyInfo.
    fn kms_public(key: &p256::ecdsa::SigningKey) -> String {
        use base64::Engine as _;
        const PREFIX: &[u8] = &[
            0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06,
            0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
        ];
        let point = key.verifying_key().to_encoded_point(false);
        base64::engine::general_purpose::STANDARD.encode([PREFIX, point.as_bytes()].concat())
    }

    /// A kms signer's one key is its key in KMS, so a host signing as one,
    /// with any SSH key, is verified as no signer of the branch's: it is not
    /// accepted, leads nothing and claims nothing
    /// (`no-host-signs-as-a-key-service-signer`).
    #[test]
    fn a_kms_record_is_never_a_hosts() {
        crate::in_kit(|kit, _| {
            let kms_key = p256::ecdsa::SigningKey::random(&mut rand_core::OsRng);
            let policy = format!(
                "[signers.codebuild]\nkms = {{ key = \"{KMS_KEY}\", public = \"{}\" }}\n\
                 \n[branches.main]\nremote = \"origin\"\ntrust = [\"codebuild\"]\n",
                kms_public(&kms_key)
            );
            let world = under(&kit, "records-kms-host", &policy);
            let a = world.clone("a");
            let path = key_file(kit.state(), &key());
            let r = records_signing(
                &world,
                &a,
                Some(crate::instance::Signing {
                    signer: "codebuild".into(),
                    key: path,
                }),
            );
            assert!(!r.verifies_own("main", &at(&a, "refs/heads/main")).unwrap());
        })
    }

    /// The host's own `main`, the default branch, holds a policy this sluice
    /// refuses where the routing reads it, its `remote` no remote's name,
    /// while its records are on origin and this host has read them before.
    /// Every branch is listed all the same; `main` is refused in the
    /// policy's words, alone, and `bolt/a` reads from origin as before.
    #[test]
    fn a_refused_main_hides_no_branch_this_host_has_read() {
        crate::in_kit(|kit, _| {
            let k = key();
            let policy = signers_policy(&[("box", &[&k])])
                .replace("[branches.release]", "[branches.\"bolt/*\"]");
            let world = under(&kit, "records-refused-main", &policy);
            let main = world.on_origin("refs/heads/main").unwrap();
            world.origin.set_ref("refs/heads/bolt/a", &main);
            let a = world.clone("a");
            a.set_ref("refs/heads/bolt/a", &main);
            let theirs = remote(&world, &a, None);
            for branch in ["main", "bolt/a"] {
                theirs
                    .write(branch, 0, put(&[("branch.json", "{}\n")]))
                    .unwrap();
            }
            records(&world, &a).fetch_work("main").unwrap();
            let refused = policy.replacen("remote = \"origin\"", "remote = 1", 1);
            let own = commit_over(&a, &main, &[(".config/sluice.toml", &refused)]);
            a.set_ref("refs/heads/main", &own);

            let r = records(&world, &a);
            assert_eq!(r.branches().unwrap(), ["bolt/a", "main"]);
            let said = format!("{:#}", r.read("main").unwrap_err());
            assert!(
                said.contains("remote must be the name of a git remote"),
                "{said}"
            );
            assert!(r.route("bolt/a").unwrap().is_some(), "on origin");
            assert_eq!(r.read("bolt/a").unwrap().version, 1);
        })
    }

    /// The host's own `main`, moved past the protection, holds a policy
    /// sluice refuses whole, a `[[checkout.cache]]` table, while origin's
    /// `main` names `[signers.box]`. The host still reads `main`'s records
    /// from origin, and its own runs, signing as box, count by the key
    /// origin's policy names.
    #[test]
    fn a_host_whose_own_main_is_refused_counts_the_remotes_signers() {
        crate::in_kit(|kit, _| {
            let kbox = key();
            let policy = signers_policy(&[("box", &[&kbox])]);
            let world = under(&kit, "records-own-main-refused", &policy);
            let a = world.clone("a");
            let theirs = at(&a, "refs/remotes/origin/main");
            let cache = format!(
                "{policy}\n[[checkout.cache]]\nkey = [\"Cargo.lock\"]\npaths = [\"target\"]\n"
            );
            let own = commit_over(&a, &theirs, &[(".config/sluice.toml", &cache)]);
            a.set_ref("refs/heads/main", &own);
            sign(&world, &a, "box", &kbox, &[passed_on("a:test", "main")]);
            let path = key_file(kit.state(), &kbox);
            let r = records_signing(
                &world,
                &a,
                Some(crate::instance::Signing {
                    signer: "box".into(),
                    key: path,
                }),
            );
            assert!(r.route("main").unwrap().is_some(), "on origin");
            assert_eq!(submit_through(&r, "main", 1), Written::Written(1));
            assert!(r.verifies_own("main", &theirs).unwrap());
            assert_eq!(signed(&r, "main"), ["a:test"]);
        })
    }

    /// `repo`'s branches and records, as a binding gives them to a round,
    /// reaching `origin` through the world's way, signing as `signing`
    /// where it names a signer and the file of its key.
    fn bound(
        world: &World,
        repo: &ScratchRepo,
        signing: Option<crate::instance::Signing>,
    ) -> (Branches, Records) {
        let policy = Arc::new(crate::retry::Policy::command().recording());
        let branches = Branches::open_as(repo.path(), None, policy, world.programs())
            .unwrap()
            .through(world.remotes.clone());
        let records = Records::new(&repo.git_dir(), branches.again(), signing);
        (branches, records)
    }

    /// The CodeBuild pool's signed record of `claim`'s run of
    /// `combination`: `a:test` passed on `linux-x64`, signed under
    /// [`KMS_KEY`] by `key`, as the pool's sign build signs it.
    fn pool_record(key: &p256::ecdsa::SigningKey, claim: &str, combination: &Rev) -> Vec<u8> {
        use crate::signing::statement::{Claims, Run, RunResult, Statement};
        use p256::ecdsa::signature::hazmat::PrehashSigner as _;
        let statement = Statement::of(Run {
            results: vec![RunResult {
                check: "a:test".into(),
                key: "a:test-key".into(),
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
            combination: combination.clone(),
            claim: Some(claim.into()),
            at: "2026-12-18T07:04:57Z".into(),
            held: None,
            pushed: None,
        });
        let envelope = crate::signing::kms::envelope_of(&statement, KMS_KEY, |digest| {
            let sig: p256::ecdsa::Signature = key.sign_prehash(digest).unwrap();
            Ok(sig.to_der().as_bytes().to_vec())
        })
        .unwrap();
        serde_json::to_vec(&envelope).unwrap()
    }

    /// satisfies: `a-landing-reads-its-verdict-again-from-the-signed-runs`,
    /// `sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`:
    /// a round that reads a pool run's end reads the runs of the signer
    /// that signs it as new as that end. `main`'s records are on origin,
    /// its gate trusting the CodeBuild pool's signer, and its lead, host
    /// `a`, puts a combination's run on the pool. In this order: the
    /// pool's sign job adds its signed record of the run's pass, then
    /// writes the run's end; the lead's next write of `main`'s state,
    /// leased on the state it last fetched, is refused; and the lead's
    /// next round reads the run's end. That round counts the signed pass
    /// and lands the work, and records no unsigned pass. On deneb on
    /// 2026-12-18 a pool's pass was on origin 13 seconds before the host
    /// judged it unsigned: its refused write had fetched the state alone.
    #[test]
    fn a_round_judges_a_pool_runs_end_on_its_signers_runs_as_new_as_the_end() {
        use std::time::Duration;

        use sluice_core::line::Line;
        use sluice_core::records::{Event, State as SubState};
        use sluice_core::{Peer, Seams, SignedResult, Sluice, Step, SubmitHead, SubmitRequest};

        crate::in_kit(|kit, _| {
            let pool_key = p256::ecdsa::SigningKey::random(&mut rand_core::OsRng);
            let lead_key = key();
            let policy = format!(
                "[tests]\nrunner = \"fake\"\n\n[checkout]\n\n\
                 [branches.main]\nrequire = [\"#gate\"]\nparallel = 1\nbatch = false\n\
                 flaky = \"fail\"\ntimeout = \"20m\"\ntrust = [\"lead\", \"codebuild\"]\n\
                 remote = \"origin\"\nsystems = [\"linux-x64\"]\n\n\
                 [signers.lead]\nssh = \"lead {}\"\nsystems = []\n\n\
                 [signers.codebuild]\nkms = {{ key = \"{KMS_KEY}\", public = \"{}\" }}\n\
                 systems = [\"linux-x64\"]\n\n\
                 [pools.codebuild]\ncodebuild = {{ region = \"us-east-1\", sign = \"sluice-sign\" }}\n\
                 signer = \"codebuild\"\nrunners = {{ linux-x64 = \"sluice-run-linux-x64\" }}\n\n\
                 [systems]\nlinux-x64 = {{ os = \"linux\", arch = \"x86_64\" }}\n",
                lead_key.public_key().to_openssh().unwrap(),
                kms_public(&pool_key),
            );
            let world = World::new(
                &kit,
                "records-runs-as-new-as-the-end",
                &[(".config/sluice.toml", &policy), ("a/lib", "a1\n")],
            );
            let (a, b) = (world.clone("a"), world.clone("b"));
            let (a_branches, a_records) = bound(
                &world,
                &a,
                Some(crate::instance::Signing {
                    signer: "lead".into(),
                    key: key_file(kit.state(), &lead_key),
                }),
            );
            let (b_branches, b_records) = bound(&world, &b, None);
            // Everything but the branch and its records, which are the
            // real profiles', is the fakes': the pool's jobs above all.
            let f = sluice_fakes::Fakes::new();
            f.world.platform("linux", "x86_64");
            f.world.task("a:test", "a/");
            let lead = || {
                Sluice::new(
                    Seams {
                        branch: &a_branches,
                        state: &a_records,
                        ..f.seams()
                    },
                    &f.clock,
                )
                .as_peer(Peer {
                    name: "a".into(),
                    repository: "this-repository".into(),
                    lease: Duration::from_secs(300),
                    alive: Duration::from_secs(120),
                    signer: Some("lead".into()),
                    systems: None,
                    expire_after: sluice_core::EXPIRE_AFTER,
                })
            };
            let main = at(&a, "refs/heads/main");
            let head = commit_over(&a, &main, &[("a/lib", "a2\n")]);
            f.world.session("unit/a", "agent-a", &head);
            // The head merges onto `main` as its own tree, as `git
            // merge-tree` writes it.
            let tree = gix::open(a.path())
                .unwrap()
                .find_commit(gix::ObjectId::from_hex(head.as_str().as_bytes()).unwrap())
                .unwrap()
                .tree_id()
                .unwrap()
                .to_string();
            let git_dir = a.git_dir().display().to_string();
            kit.scripted().script(
                "git",
                &[
                    "--git-dir",
                    &git_dir,
                    "merge-tree",
                    "--write-tree",
                    "-z",
                    "--name-only",
                    "--no-messages",
                    main.as_str(),
                    head.as_str(),
                ],
                weir_resident::kit::Answer::code(0).stdout(format!("{tree}\0")),
            );
            let id = lead()
                .submit(&SubmitRequest {
                    head: SubmitHead::Worktree("unit/a".into()),
                    branch: "main".into(),
                    after: Vec::new(),
                    priority: 0,
                    subject: None,
                    trace: None,
                    drive: None,
                })
                .unwrap()
                .unwrap()
                .id;
            for _ in 0..4 {
                if !f.world.launches().is_empty() {
                    break;
                }
                lead().step("main").unwrap();
            }
            let launched = f.world.launches();
            assert_eq!(launched.len(), 1, "the run is the pool's: {launched:?}");
            let (claim, combination) = (launched[0].claim.clone(), launched[0].combination.clone());

            // The pool's sign job: it asks origin, adds its record of the
            // run's pass among its signer's runs, then writes the run's end.
            let job = Sluice::new(
                Seams {
                    branch: &b_branches,
                    state: &b_records,
                    ..f.seams()
                },
                &f.clock,
            );
            b_records.fetch_work("main").unwrap();
            job.seams()
                .state
                .add_signed(
                    "main",
                    "codebuild",
                    &format!("{combination}/linux-x64/record.json"),
                    &pool_record(&pool_key, &claim, &combination),
                )
                .unwrap();
            let passed = SignedResult {
                check: "a:test".into(),
                outcome: Outcome::Pass,
                replayed: false,
            };
            assert!(job
                .end_claimed(
                    "main",
                    &claim,
                    &[passed],
                    &[],
                    None,
                    "nothing signed",
                    sluice_core::Unsigned::Uncounted
                )
                .unwrap());
            f.world.move_job(
                &claim,
                sluice_seams::Job::Ended {
                    recorded: true,
                    why: None,
                },
            );

            // Half a lease on, the lead keeps its lead with a write leased
            // on the state it last fetched, which the remote refuses.
            f.world.advance(chrono::Duration::seconds(200));
            assert_eq!(lead().round("main").unwrap().step, Step::Contended);

            // The next round reads the run's end, and the runs beside it.
            let mut landed = false;
            for _ in 0..4 {
                lead().round("main").unwrap();
                if lead().state(id).unwrap().map(|s| s.state) == Some(SubState::Landed) {
                    landed = true;
                    break;
                }
            }
            let log = Line::read_log(&a_records.read("main").unwrap()).unwrap();
            let unsigned: Vec<&Event> = log
                .iter()
                .map(|l| &l.event)
                .filter(|e| matches!(e, Event::Unsigned { .. }))
                .collect();
            assert!(unsigned.is_empty(), "no unsigned pass: {unsigned:?}");
            assert!(landed, "the signed pass lands #{id}");
            assert_ne!(world.on_origin("refs/heads/main"), Some(main));
        })
    }
}
