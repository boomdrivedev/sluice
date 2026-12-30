//! The git the pull request driver reads and writes: a remote's address, the
//! default branch and the branches the host holds, the messages of a head's
//! commits, and on a remote, the head of a pull request fetched into the
//! host's own refs and a session's branch pushed. [`GitRefs`] reads the
//! repository with gix, starting no process, and reaches its remotes as
//! [`PushedRefs`] does, under the one retry policy
//! (`every-call-to-a-remote-runs-under-one-retry-policy`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use sluice_seams::Rev;

use crate::identity::Identity;
use crate::profiles::local_refs::LocalRefs;
use crate::profiles::pushed_refs::PushedRefs;
use crate::retry;

/// The repository as the pull request driver reads and writes it.
pub trait RequestRefs: Send + Sync {
    /// The address of `remote`.
    fn remote_url(&self, remote: &str) -> Result<String>;
    /// The branch the repository's `HEAD` names, `None` where it names
    /// none.
    fn default_branch(&self) -> Result<Option<String>>;
    /// The branches the host holds.
    fn branch_names(&self) -> Result<Vec<String>>;
    /// The commit messages of `tip..head`, oldest first.
    fn messages(&self, tip: &Rev, head: &Rev) -> Result<Vec<String>>;
    /// Whether the host's own `branch` stood at `rev` once, as the branch's
    /// reflog says; not where the host keeps none of it.
    fn held_by_branch(&self, branch: &str, rev: &Rev) -> Result<bool>;
    /// `remote` as the driver reaches it; refused where the repository has
    /// no remote of that name.
    fn remote(&self, remote: &str) -> Result<Box<dyn ForgeRefs + '_>>;
}

/// One remote as the pull request driver reaches it.
pub trait ForgeRefs {
    /// The remote's name.
    fn name(&self) -> &str;
    /// The host's own ref `name`, `None` where it has none.
    fn read_ref(&self, name: &str) -> Result<Option<Rev>>;
    /// The remote's ref `src` fetched into the host's ref `dst`, `None`
    /// where the remote has no such ref.
    fn fetch_ref(&self, src: &str, dst: &str) -> Result<Option<Rev>>;
    /// The commit `rev` fetched by its id into the host's ref `dst`,
    /// whichever of the remote's refs holds it, `None` where the remote
    /// serves no such commit.
    fn fetch_commit(&self, rev: &Rev, dst: &str) -> Result<Option<Rev>>;
    /// `rev` pushed to the remote's `branch`, where that holds `lease`, an
    /// empty one the branch's absence; whatever it held where there is none.
    fn push_branch(&self, rev: &Rev, branch: &str, lease: Option<&Rev>) -> Result<()>;
}

impl ForgeRefs for PushedRefs {
    fn name(&self) -> &str {
        self.remote()
    }

    fn read_ref(&self, name: &str) -> Result<Option<Rev>> {
        PushedRefs::read_ref(self, name)
    }

    fn fetch_ref(&self, src: &str, dst: &str) -> Result<Option<Rev>> {
        PushedRefs::fetch_ref(self, src, dst)
    }

    fn fetch_commit(&self, rev: &Rev, dst: &str) -> Result<Option<Rev>> {
        PushedRefs::fetch_commit(self, rev, dst)
    }

    fn push_branch(&self, rev: &Rev, branch: &str, lease: Option<&Rev>) -> Result<()> {
        PushedRefs::push_branch(self, rev, branch, lease)
    }
}

/// The repository whose git directory is `dir`, read with no process
/// and reaching its remotes as `identity` where it has one, each call
/// under `retry`.
pub struct GitRefs {
    dir: PathBuf,
    identity: Option<(Arc<dyn Identity>, PathBuf)>,
    retry: Arc<retry::Policy>,
    /// The repository, as gix reads it, once opened.
    local: std::sync::OnceLock<LocalRefs>,
    /// The child call its git runs through.
    programs: crate::programs::Programs,
    /// The user's own directory, which holds back the reads of a remote
    /// host that refused a fetch, where the binding names it.
    user: Option<crate::profiles::fetches::UserDir>,
}

impl GitRefs {
    pub fn new(
        dir: &Path,
        identity: Option<(Arc<dyn Identity>, PathBuf)>,
        retry: Arc<retry::Policy>,
        programs: crate::programs::Programs,
    ) -> GitRefs {
        GitRefs {
            dir: dir.to_path_buf(),
            identity,
            retry,
            local: std::sync::OnceLock::new(),
            programs,
            user: None,
        }
    }

    /// The same, each remote's reads held while its remote host is held in
    /// `user`, the user's own directory.
    pub fn sharing(self, user: Option<crate::profiles::fetches::UserDir>) -> GitRefs {
        GitRefs { user, ..self }
    }

    /// The same, over `local`, the repository its binding opened, so the
    /// binding opens its object store once.
    pub fn over(self, local: LocalRefs) -> GitRefs {
        let _ = self.local.set(local);
        self
    }

    /// The repository, opened at its first reading.
    fn local(&self) -> Result<&LocalRefs> {
        if let Some(l) = self.local.get() {
            return Ok(l);
        }
        let l = LocalRefs::open(&self.dir)?;
        Ok(self.local.get_or_init(|| l))
    }
}

impl RequestRefs for GitRefs {
    fn remote_url(&self, remote: &str) -> Result<String> {
        self.local()?.remote_url(remote)
    }

    fn default_branch(&self) -> Result<Option<String>> {
        self.local()?.default_branch()
    }

    fn branch_names(&self) -> Result<Vec<String>> {
        self.local()?.branch_names()
    }

    /// As `git log --reverse --format=%B tip..head` gives them, each
    /// trimmed, read with gix with no git.
    fn messages(&self, tip: &Rev, head: &Rev) -> Result<Vec<String>> {
        use gix::bstr::ByteSlice as _;
        let repo = self.local()?.repository().to_thread_local();
        let id = |rev: &Rev| {
            gix::ObjectId::from_hex(rev.as_str().as_bytes())
                .with_context(|| format!("{rev} is not an object id"))
        };
        let walk = repo
            .rev_walk([id(head)?])
            .with_hidden([id(tip)?])
            .sorting(gix::revision::walk::Sorting::ByCommitTime(
                Default::default(),
            ))
            .all()
            .with_context(|| format!("walking {tip}..{head}"))?;
        let mut messages = Vec::new();
        for info in walk {
            let info = info.with_context(|| format!("walking {tip}..{head}"))?;
            let commit = info.object().context("reading a commit")?;
            let message = commit.message_raw().context("reading a commit's message")?;
            let message = message.to_str_lossy().trim().to_string();
            if !message.is_empty() {
                messages.push(message);
            }
        }
        messages.reverse();
        Ok(messages)
    }

    fn held_by_branch(&self, branch: &str, rev: &Rev) -> Result<bool> {
        let repo = self.local()?.repository().to_thread_local();
        let id = gix::ObjectId::from_hex(rev.as_str().as_bytes())
            .with_context(|| format!("{rev} is not an object id"))?;
        let name = format!("refs/heads/{branch}");
        let reading = || format!("reading the reflog of {branch}");
        let Some(reference) = repo.try_find_reference(&name).with_context(reading)? else {
            return Ok(false);
        };
        let mut log = reference.log_iter();
        let Some(lines) = log.all().with_context(reading)? else {
            return Ok(false);
        };
        for line in lines {
            let line = line.with_context(reading)?;
            if line.new_oid() == id || line.previous_oid() == id {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn remote(&self, remote: &str) -> Result<Box<dyn ForgeRefs + '_>> {
        Ok(Box::new(
            PushedRefs::over(
                self.local()?.again().running(self.programs.clone()),
                remote,
                self.identity.clone(),
                self.retry.clone(),
                Arc::new(crate::profiles::pushed_refs::Git(self.programs.clone())),
            )?
            .sharing(self.user.clone()),
        ))
    }
}
