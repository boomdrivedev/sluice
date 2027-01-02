//! The branch seam as an instance binds it: each branch to the profile
//! its policy chooses, `pushed refs` for a branch that names a `remote`
//! and `local refs` for any other. Calls that name no branch go to
//! local refs, since every object is on this host.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, bail, Context, Result};
use sluice_core::policy::{Policy, POLICY_PATH};
use sluice_core::settings::{past_the_queue, Kept};
use sluice_seams::{
    Branch, Formed, Holder, HostCopy, Landed, LandingCommit, Merges, Moved, Named, Over, Rev,
    Spelling, Taken,
};

use super::fetches::UserDir;
use super::local_refs::LocalRefs;
use super::pushed_refs::{Git, PushedRefs, Transport};
use crate::identity::Identity;
use crate::retry;
use crate::Locked as _;
use crate::{Pusher, Pushers};

pub struct Branches {
    local: LocalRefs,
    dir: PathBuf,
    identity: Option<(Arc<dyn Identity>, PathBuf)>,
    /// The retry policy every call to a remote runs under.
    retry: Arc<retry::Policy>,
    /// The way to every remote: git, or a unit test's fake.
    transport: Arc<dyn Transport>,
    /// The child call each git of its remotes' profiles runs through.
    programs: crate::programs::Programs,
    /// The user's own directory, which holds back the reads of a remote
    /// host that refused a fetch, where the binding names it.
    user: Option<UserDir>,
    pushed: Mutex<BTreeMap<String, Arc<PushedRefs>>>,
    /// Each policy the routing read, by the revision it was read at: as
    /// far as guarding needs, or the words it was refused with; and the
    /// revisions this pass used, the rest dropped at the next.
    guarded: Mutex<BTreeMap<Rev, std::result::Result<Option<Policy>, String>>>,
    used: Mutex<std::collections::BTreeSet<Rev>>,
}

impl Branches {
    /// The repository holding `path`, a worktree or a git directory, its
    /// remotes reached under a command's retry policy, its git run through
    /// `programs`.
    pub fn open(path: &Path, programs: crate::programs::Programs) -> Result<Self> {
        Branches::open_as(path, None, Arc::new(retry::Policy::command()), programs)
    }

    /// As [`Branches::open`], each remote reached as `identity` where it
    /// has one on the remote's forge, each call under `retry`; the
    /// `PathBuf` is the `sluice` executable git runs as its credential
    /// helper, and each git runs through `programs`.
    pub fn open_as(
        path: &Path,
        identity: Option<(Arc<dyn Identity>, PathBuf)>,
        retry: Arc<retry::Policy>,
        programs: crate::programs::Programs,
    ) -> Result<Self> {
        let local = LocalRefs::open(path)?.running(programs.clone());
        Ok(Branches {
            dir: local.git_dir().to_path_buf(),
            local,
            identity,
            retry,
            transport: Arc::new(Git(programs.clone())),
            programs,
            user: None,
            pushed: Mutex::default(),
            guarded: Mutex::default(),
            used: Mutex::default(),
        })
    }

    /// Another binding of the same repository, as [`Branches::open_as`]
    /// binds it with the same identity, retry policy and programs, over the
    /// object store this one opened: its remotes' profiles and its reads of
    /// policies are its own.
    pub fn again(&self) -> Self {
        Branches {
            local: self.local.again(),
            dir: self.dir.clone(),
            identity: self.identity.clone(),
            retry: self.retry.clone(),
            transport: self.transport.clone(),
            programs: self.programs.clone(),
            user: self.user.clone(),
            pushed: Mutex::default(),
            guarded: Mutex::default(),
            used: Mutex::default(),
        }
    }

    /// The same binding, each remote's reads held while its remote host is
    /// held in `user`, the user's own directory
    /// ([`PushedRefs::sharing`]).
    pub fn sharing(self, user: Option<UserDir>) -> Self {
        Branches { user, ..self }
    }

    /// The same binding, reaching every remote through `transport`.
    #[cfg(test)]
    pub(crate) fn through(self, transport: Arc<dyn Transport>) -> Self {
        Branches { transport, ..self }
    }

    /// Start a pass, a tick or a wait's read: the policies the last
    /// did not use are forgotten.
    pub fn next_pass(&self) {
        let used = std::mem::take(&mut *self.used.locked());
        self.guarded.locked().retain(|rev, _| used.contains(rev));
    }

    /// The repository's git directory.
    pub fn git_dir(&self) -> &Path {
        &self.dir
    }

    /// The repository's common git directory.
    pub fn common_dir(&self) -> Result<PathBuf> {
        self.local.common_dir()
    }

    /// The repository's remotes, read with no process.
    pub fn remotes(&self) -> Result<Vec<String>> {
        self.local.remotes()
    }

    /// The repository's default branch, read with no process.
    pub fn default_branch(&self) -> Result<Option<String>> {
        self.local.default_branch()
    }

    /// The repository, as gix reads its refs and objects.
    pub fn local(&self) -> &LocalRefs {
        &self.local
    }

    /// The remote `branch` is on: the one the policy at any revision of
    /// it this host holds names, its own ref or a remote's tracking ref
    /// as last fetched, with no fetch made to decide it
    /// (`the-remote-of-a-branch-is-read-from-every-revision-the-host-holds`).
    /// Each revision's policy is read only as far as the deciding
    /// needs, the remote it names for `branch` and whether it names
    /// signers, so a revision refused elsewhere in its policy decides
    /// as any other does. A revision that lags, holds no policy or
    /// names no remote decides nothing against one that names a remote,
    /// and two naming different remotes are refused. The gate, and the
    /// rest of the policy, are read whole from the revision the profile
    /// reads (`a-branchs-gate-is-read-from-its-current-revision`).
    pub fn remote(&self, branch: &str) -> Result<Option<String>> {
        Ok(self.routing(branch, branch)?.remote)
    }

    /// The remote `branch` would be made on from `from`: the one the policy
    /// at any revision of `from` this host holds names for `branch`, each
    /// read as [`Branches::remote`] reads it, only as far as the deciding
    /// needs, with no fetch.
    pub fn remote_if_made_from(&self, branch: &str, from: &str) -> Result<Option<String>> {
        Ok(self.routing(branch, from)?.remote)
    }

    /// The policy `branch` is routed by, and the revision it was read
    /// at: the first revision this host holds whose policy names the
    /// remote [`Branches::remote`] reads, or, when none names one, the
    /// first holding a policy, with no fetch. The policy is read only as
    /// far as the deciding needs, the remote each pattern names and
    /// whether signers are named, every other table and field left at
    /// its defaults.
    pub fn policy_of(&self, branch: &str) -> Result<Option<(Rev, Policy)>> {
        Ok(self.routing(branch, branch)?.at)
    }

    /// The policy at each revision of `branch` that this host holds, or why
    /// it cannot be read, as far as [`Branches::policy_of`] reads one.
    pub fn policies_of(&self, branch: &str) -> Result<Vec<Result<Policy>>> {
        let mut read: Vec<Rev> = Vec::new();
        let mut out = Vec::new();
        for (name, rev) in self.revisions(branch)? {
            if !read.contains(&rev) {
                out.extend(self.policy_at(&name, &rev).transpose());
                read.push(rev);
            }
        }
        Ok(out)
    }

    /// A file of a revision's tree.
    pub fn file_at(&self, rev: &Rev, path: &str) -> Result<Option<Vec<u8>>> {
        self.local.read_file(rev, path)
    }

    /// The pushed refs profile of `remote`, a remote of the repository, as
    /// this binding reaches it: opened once, and shared by each branch
    /// routed to it and each ask of it, so every ask of the remote goes
    /// through its one fetcher. Refused where the repository has no remote
    /// of that name.
    pub fn on_remote(&self, remote: &str) -> Result<Arc<PushedRefs>> {
        if let Some(p) = self.pushed.locked().get(remote) {
            return Ok(p.clone());
        }
        let p = Arc::new(
            PushedRefs::over(
                self.local.again(),
                remote,
                self.identity.clone(),
                self.retry.clone(),
                self.transport.clone(),
            )?
            .sharing(self.user.clone()),
        );
        self.pushed.locked().insert(remote.into(), p.clone());
        Ok(p)
    }

    /// The refusal an act's ask of one of the repository's remotes now
    /// gets with no call, while the wait after it stands or a hold of the
    /// remote's host does ([`PushedRefs::holds_back`]); none where an ask
    /// of each now reaches
    /// it, or joins a call under way.
    pub fn holds_back(&self) -> Option<sluice_seams::ReadRefused> {
        self.local
            .remotes()
            .ok()?
            .iter()
            .find_map(|r| self.on_remote(r).ok()?.holds_back())
    }

    /// The revisions of `branch` this host holds, each with its ref as the
    /// user knows it: its own ref first, then each remote's tracking ref
    /// of it as last fetched, remotes in the order git lists them. Nothing
    /// is fetched.
    fn revisions(&self, branch: &str) -> Result<Vec<(String, Rev)>> {
        let mut out = Vec::new();
        if let Some(rev) = self.local.held(branch)? {
            out.push((branch.to_string(), rev));
        }
        for r in self.local.remotes()? {
            if let Some(rev) = self.local.read_ref(&format!("refs/remotes/{r}/{branch}"))? {
                out.push((format!("{r}/{branch}"), rev));
            }
        }
        Ok(out)
    }

    /// Where `branch` is, read off the revisions of `from` this host
    /// holds, as [`routing`] decides it from their policies.
    fn routing(&self, branch: &str, from: &str) -> Result<Routing> {
        routing(branch, from, self.revisions(from)?, |name, rev| {
            self.policy_at(name, rev)
        })
    }

    /// The remote the policy at `rev` names for `branch`, read as the
    /// routing reads it.
    pub(super) fn named(&self, branch: &str, rev: &Rev) -> Result<Option<String>> {
        let Some(policy) = self.policy_at(branch, rev)? else {
            return Ok(None);
        };
        policy.remote_of(branch)
    }

    /// The policy at `rev`, read from the ref the user knows as `name`,
    /// only as far as deciding where a branch is needs: the remote each
    /// `[branches]` pattern names and whether `[signers]` names a signer,
    /// [`Policy::guarding`], every other table and field passed over,
    /// whatever this binding is for. Only a `remote` or a `[signers]` it
    /// can't read refuses, naming `name` and `rev`.
    ///
    /// Read from git once per revision while it is kept, a refusal in
    /// the same words; a read that failed is made again.
    fn policy_at(&self, name: &str, rev: &Rev) -> Result<Option<Policy>> {
        self.used.locked().insert(rev.clone());
        let kept = self.guarded.locked().get(rev).cloned();
        let decided = match kept {
            Some(d) => d,
            None => {
                let decided = guarded(self.local.read_file(rev, POLICY_PATH)?.as_deref());
                self.guarded.locked().insert(rev.clone(), decided.clone());
                decided
            }
        };
        read_as(name, rev, decided)
    }

    /// The profile for `branch`: its remote's, or `None` for local refs.
    fn route(&self, branch: &str) -> Result<Option<Arc<PushedRefs>>> {
        let Some(remote) = self.remote(branch)? else {
            return Ok(None);
        };
        self.on_remote(&remote)
            .with_context(|| format!("{branch}'s remote"))
            .map(Some)
    }
}

/// What the revisions of a branch the host holds say of where it is: the
/// remote they name, if any, and the revision and policy it is routed by.
struct Routing {
    remote: Option<String>,
    at: Option<(Rev, Policy)>,
}

/// The policy a file holds, `None` for none, read only as far as deciding
/// where a branch is needs ([`Policy::guarding`]); or the words it was
/// refused with.
fn guarded(file: Option<&[u8]>) -> std::result::Result<Option<Policy>, String> {
    match file {
        None => Ok(None),
        Some(bytes) => std::str::from_utf8(bytes)
            .map_err(anyhow::Error::from)
            .and_then(Policy::guarding)
            .map(Some)
            .map_err(|e| format!("{e:#}")),
    }
}

/// `decided`, the policy at `rev` of the ref the user knows as `name`,
/// a refusal naming both.
fn read_as(
    name: &str,
    rev: &Rev,
    decided: std::result::Result<Option<Policy>, String>,
) -> Result<Option<Policy>> {
    decided.map_err(|words| anyhow!(words).context(format!("{name}'s policy at {rev}")))
}

/// Where `branch` is, read off `revisions`, the revisions of `from` this
/// host holds, each with its ref as the user knows it, its own first
/// (`the-remote-of-a-branch-is-read-from-every-revision-the-host-holds`):
/// the remote any of their policies names for `branch`, with the first
/// revision naming it and its policy, or, when none names one, the first
/// revision holding a policy. `policy_at` reads each revision's policy
/// only as far as the deciding needs, the remote named for `branch` and
/// whether signers are named, so a revision this sluice refuses
/// elsewhere in its policy votes as every other does. A revision that
/// holds no policy or names no remote decides nothing; two naming
/// different remotes are refused, naming both, since nothing the host
/// holds says which is right.
fn routing(
    branch: &str,
    from: &str,
    revisions: Vec<(String, Rev)>,
    mut policy_at: impl FnMut(&str, &Rev) -> Result<Option<Policy>>,
) -> Result<Routing> {
    let mut named: Option<(String, String, Rev, Policy)> = None;
    let mut first: Option<(Rev, Policy)> = None;
    let mut read: Vec<Rev> = Vec::new();
    for (name, rev) in revisions {
        if read.contains(&rev) {
            continue;
        }
        read.push(rev.clone());
        let policy = policy_at(&name, &rev).map_err(|e| {
            // The computer's shortage, and nothing to mend in the file.
            if crate::descriptors::shortage(&e).is_some() {
                return e;
            }
            // No queue reads such a file, so its mend lands past the queue.
            let remote = name.strip_suffix(from).and_then(|r| r.strip_suffix('/'));
            let kept = remote.map_or(Kept::Unknown, Kept::On);
            anyhow!(
                "{}\n{}",
                format!("{e:#}").trim_end(),
                past_the_queue(from, kept)
            )
        })?;
        let Some(policy) = policy else {
            continue;
        };
        // The remote, whatever else of the policy is refused.
        let remote = policy.remote_of(branch)?;
        match (remote, &named) {
            (Some(remote), None) => named = Some((remote, name, rev, policy)),
            (Some(remote), Some((was, by, at, _))) if remote != *was => {
                let (what, which) = match branch == from {
                    true => (format!("{branch}'s policy names"), "is on"),
                    false => (
                        format!("{from}'s policy names, for {branch},"),
                        "would be made on",
                    ),
                };
                bail!(
                    "{what} two remotes: {was} on {by} ({}), {remote} on {name} ({}); \
                     sluice cannot tell which remote {branch} {which}",
                    at.short(),
                    rev.short()
                );
            }
            (Some(_), Some(_)) => {}
            (None, _) if first.is_none() => first = Some((rev, policy)),
            (None, _) => {}
        }
    }
    Ok(match named {
        Some((remote, _, rev, policy)) => Routing {
            remote: Some(remote),
            at: Some((rev, policy)),
        },
        None => Routing {
            remote: None,
            at: first,
        },
    })
}

impl Pushers for Branches {
    fn pusher(&self, branch: &str) -> Result<Option<Pusher>> {
        let Some(p) = self.route(branch)? else {
            return Ok(None);
        };
        Ok(Some(Pusher {
            remote: p.remote().into(),
            identity: p.identity()?,
        }))
    }
}

impl Branch for Branches {
    fn remote(&self, branch: &str) -> Result<Option<String>> {
        Branches::remote(self, branch)
    }

    fn fetch(&self, branch: &str) -> Result<Option<Rev>> {
        match self.route(branch)? {
            Some(p) => p.fetch(branch),
            None => self.local.fetch(branch),
        }
    }

    /// The remote the branch is on asked, for an act; a branch in the
    /// host's own refs needs no asking.
    fn ask(&self, branch: &str) -> Result<()> {
        match self.route(branch)? {
            Some(p) => p.ask(),
            None => Ok(()),
        }
    }

    /// The remote the branch is on asked, where its copy is `age` or
    /// older; a branch in the host's own refs needs no asking.
    fn ask_older(&self, branch: &str, age: std::time::Duration) -> Result<()> {
        match self.route(branch)? {
            Some(p) => p.ask_older(age),
            None => Ok(()),
        }
    }

    /// Each of the repository's remotes asked through its one fetcher, one
    /// after another, needing no revision of a branch to route by. One that
    /// refuses keeps no other from being asked, and the first refusal is the
    /// answer.
    fn ask_every_remote(&self) -> Result<()> {
        let mut answer = Ok(());
        for remote in self.remotes()? {
            let asked = self.on_remote(&remote).and_then(|pushed| pushed.ask());
            answer = answer.and(asked);
        }
        answer
    }

    fn held(&self, branch: &str) -> Result<Option<Rev>> {
        match self.route(branch)? {
            Some(p) => p.held(branch),
            None => self.local.held(branch),
        }
    }

    fn holds(&self, rev: &Rev) -> Result<bool> {
        self.local.holds(rev)
    }

    /// A tag is the branch's remote's, or the host's own where the branch
    /// is in the host's refs.
    fn named(&self, branch: &str, revision: &str) -> Result<Named> {
        match self.route(branch)? {
            Some(p) => p.named(branch, revision),
            None => self.local.named(branch, revision),
        }
    }

    /// The host's own tag, wherever the branch is.
    fn named_here(&self, branch: &str, revision: &str) -> Result<Named> {
        match self.route(branch)? {
            Some(p) => p.named_here(branch, revision),
            None => self.local.named_here(branch, revision),
        }
    }

    fn shortened(&self, short: &str) -> Result<Named> {
        self.local.shortened(short)
    }

    fn copy(&self, branch: &str) -> Result<HostCopy> {
        match self.route(branch)? {
            Some(p) => p.copy(branch),
            None => self.local.copy(branch),
        }
    }

    fn level(&self, branch: &str, expected: Option<&Rev>, to: &Rev) -> Result<Moved> {
        match self.route(branch)? {
            Some(p) => p.level(branch, expected, to),
            None => self.local.level(branch, expected, to),
        }
    }

    fn read_file(&self, rev: &Rev, path: &str) -> Result<Option<Vec<u8>>> {
        self.local.read_file(rev, path)
    }

    fn form(&self, onto: &Rev, head: &Rev) -> Result<Formed> {
        self.local.form(onto, head)
    }

    fn merges(&self, onto: &Rev, head: &Rev) -> Result<Merges> {
        self.local.merges(onto, head)
    }

    fn contesting(
        &self,
        onto: &Rev,
        head: &Rev,
        paths: &[String],
        most: usize,
    ) -> Result<(Vec<sluice_seams::ContestingCommit>, usize)> {
        self.local.contesting(onto, head, paths, most)
    }

    /// A landing is written by the profile its branch is routed to, so one
    /// pushed to a remote names whoever pushes it.
    fn commit(&self, branch: &str, commit: &LandingCommit) -> Result<Rev> {
        match self.route(branch)? {
            Some(p) => p.commit(branch, commit),
            None => self.local.commit(branch, commit),
        }
    }

    fn contains(&self, tip: &Rev, rev: &Rev) -> Result<bool> {
        self.local.contains(tip, rev)
    }

    fn message(&self, rev: &Rev) -> Result<String> {
        self.local.message(rev)
    }

    fn lacked(&self, onto: &Rev, head: &Rev) -> Result<Vec<Rev>> {
        self.local.lacked(onto, head)
    }

    fn merge_base(&self, a: &Rev, b: &Rev) -> Result<Option<Rev>> {
        self.local.merge_base(a, b)
    }

    fn changed_in(&self, from: &Rev, to: &Rev, folder: &str) -> Result<Vec<String>> {
        self.local.changed_in(from, to, folder)
    }

    fn may_write_workflows(&self, branch: &str) -> Result<Option<bool>> {
        match self.route(branch)? {
            Some(p) => p.may_write_workflows(branch),
            None => self.local.may_write_workflows(branch),
        }
    }

    fn landed_by(&self, tip: &Rev, rev: &Rev) -> Result<Option<Rev>> {
        self.local.landed_by(tip, rev)
    }

    fn lead(&self, branch: &str) -> Result<Option<Holder>> {
        match self.route(branch)? {
            Some(p) => p.lead(branch),
            None => self.local.lead(branch),
        }
    }

    fn take_lead(&self, branch: &str, by: &Holder, over: Over<'_>) -> Result<Taken> {
        match self.route(branch)? {
            Some(p) => p.take_lead(branch, by, over),
            None => self.local.take_lead(branch, by, over),
        }
    }

    fn move_to(&self, branch: &str, by: &Holder, expected: &Rev, to: &Rev) -> Result<Landed> {
        match self.route(branch)? {
            Some(p) => p.move_to(branch, by, expected, to),
            None => self.local.move_to(branch, by, expected, to),
        }
    }

    /// A branch not yet made has no revision to read its remote from; the
    /// policy at the revision it is made at names it.
    fn make(&self, branch: &str, at: &Rev) -> Result<Moved> {
        match self.named(branch, at)? {
            Some(remote) => self
                .on_remote(&remote)
                .with_context(|| format!("{branch}'s remote"))?
                .make(branch, at),
            None => self.local.make(branch, at),
        }
    }

    fn remove(&self, branch: &str, by: &Holder, expected: &Rev) -> Result<Landed> {
        match self.route(branch)? {
            Some(p) => p.remove(branch, by, expected),
            None => self.local.remove(branch, by, expected),
        }
    }

    fn revisions_of(&self, name: &str) -> Result<Vec<Rev>> {
        let held = self.revisions(name)?;
        Ok(held.into_iter().map(|(_, rev)| rev).collect())
    }

    fn spelling(&self) -> Result<Spelling> {
        self.local.spelling()
    }

    fn names(&self) -> Result<Vec<String>> {
        self.local.names()
    }

    /// Among the host's own refs and each remote's tracking refs, since a
    /// host may hold a branch by either alone.
    fn spelled(&self, branch: &str) -> Result<Option<String>> {
        let remotes = self.local.remotes()?;
        let tracking = remotes.iter().map(|r| format!("refs/remotes/{r}/"));
        let prefixes: Vec<String> = std::iter::once("refs/heads/".to_string())
            .chain(tracking)
            .collect();
        self.local.spelled_under(branch, &prefixes)
    }

    fn set_aside(&self, branch: &str, to: &str, by: &Holder, expected: &Rev) -> Result<Landed> {
        match self.route(branch)? {
            Some(p) => p.set_aside(branch, to, by, expected),
            None => self.local.set_aside(branch, to, by, expected),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `[[checkout.cache]]` table, which sluice no longer keeps and whose
    /// policy it refuses whole.
    const CACHE: &str = "[[checkout.cache]]\nkey = [\"Cargo.lock\"]\npaths = [\"target\"]\n";

    /// `branch` routed off the revisions of `from` in `held`, each its ref
    /// as the user knows it, its revision, and the policy file it holds.
    fn route(branch: &str, from: &str, held: &[(&str, &str, Option<&str>)]) -> Result<Routing> {
        let revisions = held
            .iter()
            .map(|(name, rev, _)| (name.to_string(), Rev::new(*rev)))
            .collect();
        routing(branch, from, revisions, |name, rev| {
            let file = held
                .iter()
                .find(|(_, r, _)| *r == rev.as_str())
                .and_then(|(_, _, f)| *f);
            read_as(name, rev, guarded(file.map(str::as_bytes)))
        })
    }

    const ORIGIN: &str =
        "[branches.main]\nremote = \"origin\"\n[branches.\"bolt/*\"]\nremote = \"origin\"\n";

    /// A host's own `main` from before the policy file decides nothing, and
    /// origin's copy as last fetched routes `main` to origin, by origin's
    /// revision; a branch made from it is made there. Nothing is fetched to
    /// decide (`the_router_reads_a_copy_from_before_the_policy_as_origins`,
    /// `made_from_and_policy_of_read_a_copy_from_before_the_policy_as_origins`,
    /// `the_router_decides_with_the_remote_out_of_reach`).
    #[test]
    fn a_copy_from_before_the_policy_routes_by_the_remote_copy() {
        let held = [
            ("main", "aaaaaaa0", None),
            ("origin/main", "bbbbbbb0", Some(ORIGIN)),
        ];
        let r = route("main", "main", &held).unwrap();
        assert_eq!(r.remote.as_deref(), Some("origin"));
        assert_eq!(r.at.unwrap().0, Rev::new("bbbbbbb0"));
        let made = route("bolt/x", "main", &held).unwrap();
        assert_eq!(made.remote.as_deref(), Some("origin"));
    }

    /// A host's `main` whose policy names no remote decides nothing against
    /// origin's later copy, which names origin; with no copy naming one,
    /// `main` stays local, routed by the host's own revision
    /// (`the_router_follows_a_later_copy_naming_a_remote`,
    /// `the_router_keeps_a_branch_no_copy_routes_local`).
    #[test]
    fn a_copy_naming_a_remote_routes_and_none_keeps_the_branch_local() {
        let none = "[branches.main]\n";
        let r = route(
            "main",
            "main",
            &[
                ("main", "aaaaaaa0", Some(none)),
                ("origin/main", "bbbbbbb0", Some(ORIGIN)),
            ],
        )
        .unwrap();
        assert_eq!(r.remote.as_deref(), Some("origin"));
        assert_eq!(r.at.unwrap().0, Rev::new("bbbbbbb0"));
        let r = route(
            "main",
            "main",
            &[
                ("main", "aaaaaaa0", Some(none)),
                ("origin/main", "bbbbbbb0", Some(none)),
            ],
        )
        .unwrap();
        assert_eq!(r.remote, None);
        assert_eq!(r.at.unwrap().0, Rev::new("aaaaaaa0"));
    }

    /// Two revisions naming different remotes are refused, naming each
    /// remote and its ref, whatever else one of them is refused for
    /// (`the_router_refuses_two_remotes_named`,
    /// `two_remotes_are_still_refused_when_one_copy_is_refused_elsewhere`).
    #[test]
    fn two_remotes_named_are_refused_naming_each() {
        let upstream = "[branches.main]\nremote = \"upstream\"\n";
        for own in [
            "[branches.main]\nremote = \"origin\"\n".to_string(),
            format!("[branches.main]\nremote = \"origin\"\n{CACHE}"),
        ] {
            let err = route(
                "main",
                "main",
                &[
                    ("main", "aaaaaaa0", Some(&own)),
                    ("upstream/main", "bbbbbbb0", Some(upstream)),
                ],
            )
            .err()
            .map(|e| format!("{e:#}"))
            .expect("refused");
            assert!(err.contains("origin on main (aaaaaaa)"), "{err}");
            assert!(err.contains("upstream on upstream/main (bbbbbbb)"), "{err}");
            assert!(!err.contains("cache"), "{err}");
        }
    }

    /// A revision whose policy sluice refuses elsewhere, for a
    /// `[[checkout.cache]]` table, still names its branch's remote, beside a
    /// clean copy and as the one revision naming it; and the policy it
    /// routes by keeps what the deciding reads, its signers among it
    /// (`a_copy_refused_elsewhere_still_says_where_the_branch_is`,
    /// `the_one_revision_naming_the_remote_is_refused_elsewhere`,
    /// `made_from_and_policy_of_read_a_refused_copy_as_remote_does`).
    #[test]
    fn a_revision_refused_elsewhere_still_routes() {
        let refused = format!("{ORIGIN}{CACHE}");
        assert!(Policy::parse(&refused).is_err());
        for held in [
            vec![
                ("bolt/x", "aaaaaaa0", Some(refused.as_str())),
                ("origin/bolt/x", "bbbbbbb0", Some(ORIGIN)),
            ],
            vec![("bolt/x", "aaaaaaa0", Some(refused.as_str()))],
        ] {
            let r = route("bolt/x", "bolt/x", &held).unwrap();
            assert_eq!(r.remote.as_deref(), Some("origin"));
        }
        let signed = format!("{ORIGIN}[signers.box]\nssh = \"keys/box.pub\"\n{CACHE}");
        let held = [("main", "aaaaaaa0", Some(signed.as_str()))];
        let r = route("main", "main", &held).unwrap();
        assert_eq!(r.remote.as_deref(), Some("origin"));
        let (rev, policy) = r.at.unwrap();
        assert_eq!(rev, Rev::new("aaaaaaa0"));
        assert_eq!(policy.signers.keys().collect::<Vec<_>>(), ["box"]);
        let made = route("bolt/x", "main", &held).unwrap();
        assert_eq!(made.remote.as_deref(), Some("origin"));
    }

    /// A `remote` that is not a remote's name refuses the routing,
    /// naming the copy, its revision and what `remote` must be
    /// (`a_remote_that_cant_be_read_refuses_naming_the_copy`).
    #[test]
    fn a_remote_that_cannot_be_read_refuses_naming_the_copy() {
        let err = route(
            "bolt/x",
            "bolt/x",
            &[(
                "bolt/x",
                "aaaaaaa0",
                Some("[branches.main]\n[branches.\"bolt/*\"]\nremote = 1\n"),
            )],
        )
        .err()
        .map(|e| format!("{e:#}"))
        .expect("refused");
        assert!(err.contains("bolt/x's policy at aaaaaaa"), "{err}");
        assert!(
            err.contains("[branches.\"bolt/*\"] remote must be the name of a git remote"),
            "{err}"
        );
    }

    /// A binding opens its repository's object store once: another
    /// binding of the repository made from it, as the records' is, and
    /// each remote's profile read and write through the store it opened.
    /// On 2026-12-04, each look and each overview read of a repository of
    /// 270 packs on chuck-herdr-alpha opened its store five times.
    #[test]
    fn a_binding_opens_its_repositorys_object_store_once() {
        crate::in_kit(|kit, programs| {
            use crate::profiles::pushed_refs::fake::World;
            let world = World::new(
                &kit,
                "branches-one-store",
                &[(".config/sluice.toml", ORIGIN)],
            );
            let repo = world.clone("host");
            let b = Branches::open_as(
                repo.path(),
                None,
                Arc::new(retry::Policy::command().recording()),
                programs.clone(),
            )
            .unwrap()
            .through(world.remotes.clone());
            let store = |l: &LocalRefs| l.repository().objects;
            let again = b.again();
            let pushed = b.on_remote("origin").unwrap();
            assert!(Arc::ptr_eq(&store(b.local()), &store(again.local())));
            assert!(Arc::ptr_eq(&store(b.local()), &store(pushed.local())));
            assert_eq!(again.remote("main").unwrap().as_deref(), Some("origin"));
        })
    }

    /// A refused ask of a repository's remote holds asks of it back for
    /// the wait after it, as the cloud's asks of its previews read it, and
    /// nothing once the wait passes, though the refusal stands until an
    /// ask is answered.
    #[test]
    fn a_refused_ask_holds_asks_back_for_its_wait() {
        crate::in_kit(|kit, programs| {
            use crate::profiles::pushed_refs::fake::World;
            let world = World::new(
                &kit,
                "branches-held-back",
                &[(".config/sluice.toml", ORIGIN)],
            );
            let repo = world.clone("host");
            let b = Branches::open_as(
                repo.path(),
                None,
                Arc::new(retry::Policy::command().recording()),
                programs.clone(),
            )
            .unwrap()
            .through(world.remotes.clone());
            assert_eq!(b.holds_back(), None, "never asked");
            let away = world.origin.path().with_extension("away");
            std::fs::rename(world.origin.path(), &away).unwrap();
            assert!(b.ask("main").is_err(), "the remote out of reach");
            std::fs::rename(&away, world.origin.path()).unwrap();
            let held = b.holds_back().expect("held back within the wait");
            assert_eq!(held.remote, "origin");
            assert!(held.said.contains("does not appear to be a git repository"));
            super::super::fetches::floor_passes();
            assert_eq!(b.holds_back(), None, "the wait passed");
            assert!(b.on_remote("origin").unwrap().refusal().is_some());
            b.ask("main").unwrap();
            assert_eq!(b.on_remote("origin").unwrap().refusal(), None);
        })
    }

    /// A bolt another host made is on the remote and, here, only as its
    /// tracking ref: it is routed by the policy that ref holds to its
    /// remote, read there, and a landing on it goes to the remote.
    #[test]
    fn a_bolt_only_fetched_here_lands_on_its_remote() {
        crate::in_kit(|kit, programs| {
            use crate::profiles::pushed_refs::fake::{commit_over, World};
            let world = World::new(
                &kit,
                "branches-fetched-bolt",
                &[(".config/sluice.toml", ORIGIN)],
            );
            let main = world.on_origin("refs/heads/main").unwrap();
            world.origin.set_ref("refs/heads/bolt/y", &main);
            let repo = world.clone("host");
            let local = LocalRefs::open(repo.path()).unwrap();
            assert_eq!(local.held("bolt/y").unwrap(), None, "no copy of its own");
            let b = Branches::open_as(
                repo.path(),
                None,
                Arc::new(retry::Policy::command().recording()),
                programs.clone(),
            )
            .unwrap()
            .through(world.remotes.clone());
            assert_eq!(b.remote("bolt/y").unwrap().as_deref(), Some("origin"));
            assert_eq!(b.fetch("bolt/y").unwrap(), Some(main.clone()));
            let head = commit_over(&repo, &main, &[("b.txt", "b\n")]);
            let landing = LandingCommit {
                parent: main.clone(),
                head: head.clone(),
                tree_of: repo.commit(
                    &[&main, &head],
                    &[(".config/sluice.toml", ORIGIN), ("b.txt", "b\n")],
                ),
                message: "land\n".into(),
            };
            let to = b.commit("bolt/y", &landing).unwrap();
            let by = Holder {
                client: "client-host".into(),
                host: "host".into(),
                take: 1,
            };
            let took = b.take_lead("bolt/y", &by, Over::Store(&[])).unwrap();
            assert_eq!(took, Taken::Named);
            assert_eq!(b.lead("bolt/y").unwrap().as_ref(), Some(&by));
            let landed = b.move_to("bolt/y", &by, &main, &to).unwrap();
            assert_eq!(landed, Landed::Moved);
            assert_eq!(world.on_origin("refs/heads/bolt/y"), Some(to));
            assert_eq!(
                local.held("bolt/y").unwrap(),
                None,
                "still no copy of its own"
            );
        })
    }
}
