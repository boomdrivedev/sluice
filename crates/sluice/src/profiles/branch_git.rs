//! What the state of a branch needs of Git beside its store
//! ([`sluice_store::Git`]): the remote that its policy names, the refs under
//! `refs/sluice/` by which another computer gets a head or a combination, and
//! the signatures of its results, each verified with the keys that the
//! branch's own policy lists and with no other
//! (`a-run-counts-only-through-a-signer-the-gate-trusts`).
//!
//! A head and a combination are pushed and removed once each: the copy of
//! the remote's refs under `refs/sluice-fetched/<remote>/` says which of
//! them the remote has.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, bail, Context, Result};
use sluice_core::policy::{KmsKey, Policy, KMS, POLICY_PATH};
use sluice_core::records::{parse_lines, ResultLine};
use sluice_seams::connected::Signs;
use sluice_seams::{Branch as _, ReadRefused, Rev, Setting, SignedRun};

use super::branches::Branches;
use super::github::{keyless, Repo};
use super::pushed_refs::{remote_url, Pushed, PushedRefs};
use crate::instance;
use crate::signing::address::Address;
use crate::signing::runs::{self, Reader, SignerKey};
use crate::signing::ssh;
use crate::Locked as _;

/// A branch's signers and the keys its runs are verified with.
type Signers = Arc<BTreeMap<String, SignerKey>>;

/// A statement already read, by the SHA-256 of what was signed and of its
/// signatures, the signer, the digest of the key and the repository's address,
/// which two branches on two remotes do not share.
type Verified = BTreeMap<(String, String, String, Option<String>), Option<Vec<ResultLine>>>;

/// The Git side of the branches of one clone.
pub struct BranchGit {
    branches: Branches,
    common: PathBuf,
    signing: Option<instance::Signing>,
    /// Whether it is bound for branch protection, which verifies and
    /// signs no run.
    guarding: bool,
    /// Whether it is bound for a read, which asks no remote.
    reading: AtomicBool,
    /// Each branch's signers and their keys, as its own policy names
    /// them, with the revision they were read at, or none where no
    /// revision was there to read; read again only once the branch's
    /// revision moves.
    lists: Mutex<BTreeMap<String, (Option<Rev>, Signers)>>,
    /// How many times a branch's policy was read whole for its signers.
    lists_read: AtomicU64,
    /// The key this computer signs with, once read.
    own_key: Mutex<Option<ssh_key::PrivateKey>>,
    /// Statements already read, so that each is verified once with one key,
    /// and one verified with a branch's key is never taken as verified with
    /// another's.
    verified: Mutex<Verified>,
    /// The address of the repository at each remote, as this pass read it.
    addresses: Mutex<BTreeMap<String, Option<Address>>>,
    /// The branches whose remote refused another binding's last ask, with
    /// the refusal: what a reading made before this one says of them.
    seeded: Mutex<BTreeMap<String, ReadRefused>>,
}

impl BranchGit {
    /// The clone whose common folder is `common`, its refs and policies
    /// read through `branches`, its results signed as `signing` says.
    pub fn new(common: &Path, branches: Branches, signing: Option<instance::Signing>) -> BranchGit {
        BranchGit {
            branches,
            common: common.to_path_buf(),
            signing,
            guarding: false,
            reading: AtomicBool::new(false),
            lists: Mutex::default(),
            lists_read: AtomicU64::new(0),
            own_key: Mutex::default(),
            verified: Mutex::default(),
            addresses: Mutex::default(),
            seeded: Mutex::default(),
        }
    }

    /// The same clone, for branch protection alone: it reads no key and
    /// fetches nothing.
    pub fn guarding(self) -> BranchGit {
        BranchGit {
            guarding: true,
            ..self
        }
    }

    /// Bound for a read from now on: it counts signed results from the copy of
    /// a remote as it is, and asks the remote nothing for them
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@c45a9078d6ce`,
    /// item 9). Any other binding, and a signature by this one, has a whole
    /// fetch of the remote first after each start of the process.
    pub fn reads(&self) {
        self.reading.store(true, Ordering::Relaxed);
    }

    /// Start a pass: the policies the last did not use are forgotten, and
    /// where git's settings reach each remote is read again.
    pub fn next_pass(&self) {
        self.addresses.locked().clear();
        self.branches.next_pass();
    }

    /// Reads each branch of `stale` as last fetched, with the refusal, where
    /// its own remote says nothing of it.
    pub fn seed(&self, stale: BTreeMap<String, ReadRefused>) {
        *self.seeded.locked() = stale;
    }

    /// Those of `branches` that are read as last fetched, with the refusal
    /// of the last ask of their remote.
    pub fn stale_of(&self, branches: &[String]) -> BTreeMap<String, ReadRefused> {
        let stale = |b: &String| Some((b.clone(), sluice_store::Git::stale(self, b)?));
        branches.iter().filter_map(stale).collect()
    }

    /// The refs of the remote that `branch` is on.
    fn pushed(&self, branch: &str) -> Result<Arc<PushedRefs>> {
        let remote = self.branches.remote(branch)?;
        let remote = remote.ok_or_else(|| anyhow!("{branch} is on no remote"))?;
        self.branches.on_remote(&remote)
    }

    /// The signers `branch`'s runs are verified with, and their keys: those
    /// its own policy names, read whole at its revision on its remote as the
    /// last ask fetched it, never another branch's. Where the remote holds
    /// no revision of it, it has no signer: the clone's own copy is never
    /// read for one. A branch on no remote reads them at the revision its
    /// routing read.
    ///
    /// Read again only once that revision moves, never while it stands. A
    /// policy refused there fails, naming the branch, the remote and the
    /// revision.
    fn signers_of(&self, branch: &str) -> Result<Signers> {
        if self.guarding {
            return Ok(Signers::default());
        }
        let remote = self.branches.remote(branch)?;
        let rev = match &remote {
            Some(remote) => self.branches.on_remote(remote)?.held(branch)?,
            None => self
                .branches
                .policy_of(branch)?
                .filter(|(_, policy)| !policy.signers.is_empty())
                .map(|(at, _)| at),
        };
        self.signers_at(branch, remote.as_deref(), rev)
    }

    /// `branch`'s signers as its policy at `rev` names them, none where
    /// there is no revision: the list kept for the branch while `rev` is
    /// the revision it was read at, otherwise read whole there and kept in
    /// its place.
    fn signers_at(&self, branch: &str, remote: Option<&str>, rev: Option<Rev>) -> Result<Signers> {
        if let Some((at, list)) = self.lists.locked().get(branch) {
            if *at == rev {
                return Ok(list.clone());
            }
        }
        let list = match &rev {
            Some(at) => Arc::new(self.read_signers(branch, remote, at)?),
            None => Signers::default(),
        };
        self.lists
            .locked()
            .insert(branch.into(), (rev, list.clone()));
        Ok(list)
    }

    /// The keys of the signers that the policy at `rev`, read whole, names
    /// for `branch`'s runs, on `remote` where it is on one.
    fn read_signers(
        &self,
        branch: &str,
        remote: Option<&str>,
        rev: &Rev,
    ) -> Result<BTreeMap<String, SignerKey>> {
        let Some(bytes) = self.branches.file_at(rev, POLICY_PATH)? else {
            return Ok(BTreeMap::new());
        };
        self.lists_read.fetch_add(1, Ordering::SeqCst);
        let policy = Policy::read(&bytes).with_context(|| match remote {
            Some(remote) => format!("{branch}'s policy on {remote} at {rev}"),
            None => format!("{branch}'s policy at {rev}"),
        })?;
        let mut signers = BTreeMap::new();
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
                ("github", table) => SignerKey::Keyless(self.keyless(table, remote)?),
                (KMS, _) => {
                    let key = KmsKey::of(&s.identity)?;
                    SignerKey::kms(&key.text, &key.public)
                        .with_context(|| format!("[signers.{name}] public"))?
                }
                _ => SignerKey::Keyless(None),
            };
            signers.insert(name.clone(), key);
        }
        Ok(signers)
    }

    /// The keyless identity a `github` signer's table names, `workflow` at
    /// `ref`, in the repository on GitHub the branch's `remote` is; `None`
    /// where either names none. Where the remote's host is a name of the SSH
    /// settings, the repository is the one that ssh says.
    fn keyless(&self, table: &Setting, remote: Option<&str>) -> Result<Option<keyless::Identity>> {
        let Setting::Tables(t) = table else {
            return Ok(None);
        };
        let text = |key: &str| match t.first()?.get(key)? {
            Setting::Text(v) => Some(v.clone()),
            _ => None,
        };
        let Some(workflow) = text("workflow") else {
            return Ok(None);
        };
        let git_ref = text("ref").unwrap_or_else(|| "refs/heads/main".into());
        let remote = remote.unwrap_or("origin");
        let Ok(url) = remote_url(&self.common, remote) else {
            return Ok(None);
        };
        let repo = match Repo::from_url(&url) {
            Some(repo) => Some(repo),
            None => {
                let address = self.address_at(remote, false)?;
                address.and_then(|address| Repo::from_url(address.as_str()))
            }
        };
        Ok(repo
            .map(|repo| keyless::Identity::workflow(&repo.owner, &repo.name, &workflow, &git_ref)))
    }

    /// The address of the repository that `branch` is in, by its remote:
    /// `None` where it is on none, or on one that gives no address. Refused
    /// where git reaches another repository than the remote's address names.
    /// `first` has a whole fetch of the remote come first
    /// ([`PushedRefs::fetched_here`]).
    fn address(&self, branch: &str, first: bool) -> Result<Option<Address>> {
        let Some(remote) = self.branches.remote(branch)? else {
            return Ok(None);
        };
        self.address_at(&remote, first)
            .with_context(|| format!("the repository of {branch}"))
    }

    /// The address of the repository at `remote`, read once in a pass
    /// ([`PushedRefs::repository`]).
    pub fn address_on(&self, remote: &str) -> Result<Option<Address>> {
        self.address_at(remote, self.counts_for_an_act())
    }

    fn counts_for_an_act(&self) -> bool {
        !self.reading.load(Ordering::Relaxed)
    }

    fn address_at(&self, remote: &str, first: bool) -> Result<Option<Address>> {
        let pushed = self.branches.on_remote(remote)?;
        pushed.fetched_here(first)?;
        if let Some(address) = self.addresses.locked().get(remote) {
            return Ok(address.clone());
        }
        let address = pushed.repository()?;
        self.addresses
            .locked()
            .insert(remote.into(), address.clone());
        Ok(address)
    }

    /// What this computer signs its results as, and the key; none where it
    /// signs nothing.
    fn key(&self) -> Result<Option<(&str, ssh_key::PrivateKey)>> {
        let Some(signing) = self.signing.as_ref().filter(|_| !self.guarding) else {
            return Ok(None);
        };
        let mut kept = self.own_key.locked();
        let key = match &*kept {
            Some(key) => key.clone(),
            None => {
                let read = ssh::private_key(&signing.key)?;
                kept.insert(read).clone()
            }
        };
        Ok(Some((&signing.signer, key)))
    }

    /// The results of `run` as `signer` listed as `key` signed it; none, and
    /// why in the log, where it does not verify or is of another repository
    /// than the reader's.
    fn verified_once(
        &self,
        branch: &str,
        reader: Reader<'_>,
        run: &SignedRun,
        key: &SignerKey,
    ) -> Result<Option<Vec<ResultLine>>> {
        let signed = serde_json::to_vec(&(
            &run.payload_type,
            &run.payload,
            &run.signatures,
            &run.material,
        ))?;
        let of = (
            crate::signing::sha256_hex(&signed),
            run.signer.clone(),
            key.digest().to_string(),
            reader.repository.map(Address::to_string),
        );
        if let Some(read) = self.verified.locked().get(&of) {
            return Ok(read.clone());
        }
        let read = match runs::verify(&run.signer, key, reader, run) {
            Ok(lines) => Some(lines),
            Err(why) => {
                tracing::warn!(
                    branch,
                    signer = run.signer,
                    "a signed run is left out: {why:#}"
                );
                None
            }
        };
        self.verified.locked().insert(of, read.clone());
        Ok(read)
    }
}

/// Where a remote's ref `name` is fetched to here.
fn fetched(pushed: &PushedRefs, name: &str) -> String {
    let rest = name.strip_prefix("refs/sluice/").unwrap_or(name);
    format!("refs/sluice-fetched/{}/{rest}", pushed.remote())
}

fn head_ref(head: &Rev) -> String {
    format!("refs/sluice/heads/{head}")
}

/// The ref of the combination `id` of `branch`, refused where the branch's
/// name is not one that a ref can hold.
fn combination_ref(branch: &str, id: &str) -> Result<String> {
    let name = format!("refs/sluice/combinations/{branch}/{id}");
    gix::validate::reference::name(name.as_str().into())
        .map_err(|e| anyhow!("{name} is no name of a ref: {e}"))?;
    Ok(name)
}

/// Pushes `rev` to `name` on the remote, and reads it here as fetched.
fn publish(pushed: &PushedRefs, spec: &str, name: &str, rev: &Rev) -> Result<()> {
    pushed
        .push(None, spec, name, Some(rev.as_str()))?
        .made(name, pushed.remote(), name, rev)?;
    pushed.local().write_ref(&fetched(pushed, name), rev)
}

/// Removes `name` from the remote where the copy of the remote's refs holds
/// it, by this computer's push or its last ask, and the copy's ref after; a
/// ref the copy lacks costs no call, and one that the remote no longer holds
/// is removed.
fn unpublish(pushed: &PushedRefs, name: &str) -> Result<()> {
    let copy = fetched(pushed, name);
    if pushed.read_ref(&copy)?.is_none() {
        return Ok(());
    }
    let answer = pushed.push(None, &format!(":{name}"), name, None)?;
    let gone = match &answer {
        Pushed::Refused(out) => {
            let said = [&out.stdout[..], &out.stderr[..]].concat();
            String::from_utf8_lossy(&said).contains("does not exist")
        }
        _ => false,
    };
    if let Some(why) = answer.why().filter(|_| !gone) {
        bail!("removing {name} from {} failed: {why}", pushed.remote());
    }
    pushed.local().delete_ref(&copy)
}

impl sluice_store::Git for BranchGit {
    fn remote(&self, branch: &str) -> Result<Option<String>> {
        self.branches.remote(branch)
    }

    fn remote_at(&self, branch: &str, at: &Rev) -> Result<Option<String>> {
        self.branches.named(branch, at)
    }

    /// Pushed only where the copy of the remote's refs lacks the head.
    fn publish_head(&self, branch: &str, head: &Rev) -> Result<bool> {
        let pushed = self.pushed(branch)?;
        let name = head_ref(head);
        if pushed.read_ref(&fetched(&pushed, &name))?.is_some() {
            return Ok(false);
        }
        publish(&pushed, &format!("{head}:{name}"), &name, head)?;
        Ok(true)
    }

    fn unpublish_head(&self, branch: &str, head: &Rev) -> Result<()> {
        unpublish(&*self.pushed(branch)?, &head_ref(head))
    }

    /// Pushed only where the copy of the remote's refs lacks the
    /// combination at `rev`.
    fn publish_candidate(&self, branch: &str, id: &str, rev: &Rev) -> Result<bool> {
        let name = combination_ref(branch, id)?;
        let pushed = self.pushed(branch)?;
        if pushed.read_ref(&fetched(&pushed, &name))?.as_ref() == Some(rev) {
            return Ok(false);
        }
        publish(&pushed, &format!("+{rev}:{name}"), &name, rev)?;
        Ok(true)
    }

    fn unpublish_candidate(&self, branch: &str, id: &str) -> Result<()> {
        let name = combination_ref(branch, id)?;
        unpublish(&*self.pushed(branch)?, &name)
    }

    /// An act's ask of the remote, which brings every submitted head and
    /// every combination open to claims.
    fn fetch_work(&self, branch: &str) -> Result<()> {
        self.pushed(branch)?.ask()
    }

    /// Into the ref that an ask fills, so the two agree; a combination that
    /// the remote no longer holds fetches nothing.
    fn fetch_candidate(&self, branch: &str, id: &str) -> Result<()> {
        let name = combination_ref(branch, id)?;
        let pushed = self.pushed(branch)?;
        pushed.fetch_ref(&name, &fetched(&pushed, &name))?;
        Ok(())
    }

    fn stale(&self, branch: &str) -> Option<ReadRefused> {
        // A branch on no remote, or whose policy cannot be read, has no ask.
        let own = self.pushed(branch).ok().and_then(|p| p.refusal());
        own.or_else(|| self.seeded.locked().get(branch).cloned())
    }

    fn tip(&self, branch: &str) -> Result<Option<Rev>> {
        match self.branches.remote(branch)? {
            Some(remote) => self.branches.on_remote(&remote)?.held(branch),
            None => self.branches.local().held(branch),
        }
    }

    fn contains(&self, tip: &Rev, rev: &Rev) -> Result<bool> {
        self.branches.local().contains(tip, rev)
    }

    fn highest_landing(&self, branch: &str) -> Result<Option<i64>> {
        let local = self.branches.local();
        let mut tips: Vec<Rev> = local.held(branch)?.into_iter().collect();
        if let Some(remote) = self.branches.remote(branch)? {
            tips.extend(local.tips_of(&remote)?);
        }
        local.highest_submission(&tips.iter().collect::<Vec<_>>())
    }

    fn counts_signed(&self, branch: &str) -> Result<bool> {
        if self.branches.remote(branch)?.is_none() {
            return Ok(false);
        }
        let policy = self.branches.policy_of(branch)?;
        Ok(policy.is_some_and(|(_, policy)| !policy.signers.is_empty()))
    }

    fn sign(&self, branch: &str, lines: &[u8]) -> Result<Vec<SignedRun>> {
        let lines: Vec<ResultLine> = parse_lines(lines)?;
        match self.key()? {
            _ if lines.is_empty() => Ok(Vec::new()),
            Some((signer, key)) => {
                runs::sign(signer, self.address(branch, true)?.as_ref(), lines, &key)
            }
            None => bail!(
                "{branch} counts signed results, and this host's settings have no [signing]: name \
                 its signer and key there"
            ),
        }
    }

    fn verified(&self, branch: &str, runs: &[SignedRun]) -> Result<Vec<Vec<ResultLine>>> {
        if self.signers_of(branch)?.is_empty() {
            return Ok(vec![Vec::new(); runs.len()]);
        }
        // Read with no run too: a branch whose results this computer can
        // neither sign nor count is refused before a check of it runs.
        let repository = self.address(branch, self.counts_for_an_act())?;
        // After it, since a fetch that came first can bring another policy.
        let signers = self.signers_of(branch)?;
        let own_key = match &repository {
            Some(_) => None,
            None => self.key()?.map(|(_, k)| runs::fingerprint(k.public_key())),
        };
        let reader = Reader {
            repository: repository.as_ref(),
            own_key: own_key.as_deref(),
        };
        let mut each = Vec::new();
        for run in runs {
            let lines = match signers.get(&run.signer) {
                Some(key) => self.verified_once(branch, reader, run, key)?,
                None => None,
            };
            each.push(lines.unwrap_or_default());
        }
        Ok(each)
    }

    /// As a run's signature names the key.
    fn key_fingerprint(&self) -> Option<String> {
        let (_, key) = self.key().ok()??;
        Some(runs::fingerprint(key.public_key()))
    }

    /// The comment, which can name a person or a computer, is left out.
    fn key_public(&self) -> Option<String> {
        let (_, key) = self.key().ok()??;
        let mut public = key.public_key().clone();
        public.set_comment("");
        Some(public.to_openssh().ok()?.trim_end().to_string())
    }

    /// Whether `branch`'s policy at `at`, read whole, lists the key of `who`
    /// for its signer; read with no fetch, at the revision the round read. A
    /// binding for branch protection reads no key, so it lists none.
    fn lists(&self, branch: &str, at: &Rev, who: &Signs) -> Result<bool> {
        if self.guarding {
            return Ok(false);
        }
        let remote = self.branches.remote(branch)?;
        let signers = self.signers_at(branch, remote.as_deref(), Some(at.clone()))?;
        let listed = signers.get(&who.signer);
        Ok(listed
            .zip(who.key.as_ref())
            .is_some_and(|(listed, key)| listed.lists(key)))
    }
}

#[cfg(test)]
mod tests;
