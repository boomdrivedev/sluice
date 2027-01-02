//! The branch seam's `local refs` profile: one host's repository. gix reads
//! refs and objects, writes commits, moves a branch from its expected
//! revision and answers ancestry and merge bases by git's own walk; the git
//! command forms candidates, so a conflict is exactly what `git merge` would
//! report (`sluice-forms-a-combination-with-gits-own-merge`), and walks the
//! line a landing is on.
//!
//! Every commit is written by a fixed name, never read from git's
//! configuration: a combination as [`Author::sluice`] at the time 0, so one
//! combination forms one commit on every host
//! (`a-candidate-is-its-head-merged-onto-its-revision`), and a landing as
//! [`Author::sluice`] here, or as the author its caller gives through
//! [`LocalRefs::commit_as`], the one its remote is pushed as.

use crate::Locked as _;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::sync::Mutex;

use anyhow::{anyhow, bail, Context, Result};
use gix::refs::file::transaction::prepare::ReferenceOutOfDate;
use gix::refs::transaction::{Change, LogChange, PreviousValue, RefEdit, RefLog};
use gix::refs::Target;
use gix::ObjectId;
use sluice_seams::{
    Branch, ContestingCommit, Formed, Holder, HostCopy, Landed, LandingCommit, Merges, Moved,
    Named, Over, Rev, Spelling, Taken,
};

use crate::descriptors::failed;
use crate::identity::Author;

pub struct LocalRefs {
    /// The repository, shared by each thread that reads it through a
    /// handle of its own.
    shared: gix::ThreadSafeRepository,
    git_dir: PathBuf,
    /// The repository as its configuration was when `<common>/config` had
    /// the length and modification time kept with it: gix reads the
    /// configuration once, when it opens a repository, so a remote added
    /// since is seen by opening it again.
    config: Mutex<(Option<Stamp>, gix::Repository)>,
    /// The child call its git runs through, for what gix has no
    /// equivalent of, where what opened it gave one: a profile's, which
    /// forms a candidate and reads a landing.
    programs: Option<crate::programs::Programs>,
}

/// A file's length and modification time, `None` when it can't be read.
type Stamp = (u64, std::time::SystemTime);

fn stamp(path: &Path) -> Option<Stamp> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// The repository as its metrics name it, `sluice.repository`
/// (`metrics-grow-with-branches-not-submissions`): the last two names of the
/// path of an `origin` whose URL names a host,
/// `scheme://[user@]host[:port]/…` or `[user@]host:…`, a trailing `/` and
/// `.git` dropped; else the repository's folder's name, the folder holding
/// `common` where that is `.git`, else `common`'s own name with `.git`
/// dropped. Nothing else of the URL is kept, a credential least of all; no
/// forge is named, as Flume names a place's repository.
pub fn repository_named(origin: Option<&str>, common: &Path) -> String {
    origin
        .and_then(hosted_path)
        .and_then(|path| {
            let path = path.trim_end_matches('/');
            let path = path.strip_suffix(".git").unwrap_or(path);
            let mut names = path.rsplit('/').filter(|n| !n.is_empty());
            let name = names.next()?;
            let owner = names.next()?;
            Some(format!("{owner}/{name}"))
        })
        .unwrap_or_else(|| folder_named(common))
}

/// The path of a URL that names a host, `None` for a path, `file://` or
/// anything else that names none.
fn hosted_path(url: &str) -> Option<&str> {
    if let Some((scheme, rest)) = url.split_once("://") {
        if scheme.eq_ignore_ascii_case("file") {
            return None;
        }
        let (host, path) = rest.split_once('/')?;
        return (!host.is_empty()).then_some(path);
    }
    // git's scp form: a colon before any slash names a host.
    let (host, path) = url.split_once(':')?;
    (!host.is_empty() && !host.contains('/')).then_some(path)
}

/// The repository's folder's name from its common directory.
fn folder_named(common: &Path) -> String {
    let name = |p: &Path| {
        p.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let own = name(common);
    if own == ".git" {
        return common.parent().map(name).unwrap_or_default();
    }
    own.strip_suffix(".git").map(str::to_string).unwrap_or(own)
}

impl LocalRefs {
    /// The repository holding `path`, a worktree or a git directory.
    pub fn open(path: &Path) -> Result<Self> {
        let repo = gix::open(path).map_err(|e| {
            failed(
                format!("opening the repository at {}: {e}", path.display()),
                e,
            )
        })?;
        let git_dir = repo.git_dir().to_path_buf();
        // Taken after the opening, so a configuration that moved between
        // the two is read again at the next asking.
        let at = stamp(&repo.common_dir().join("config"));
        let config = Mutex::new((at, repo.clone()));
        Ok(LocalRefs {
            shared: repo.into_sync(),
            git_dir,
            config,
            programs: None,
        })
    }

    /// The same repository, opened once: another handle on its refs and
    /// its object store, its configuration as this one last read it, its
    /// git run as this one's. The profiles of one binding share one
    /// opening, so a pass opens the repository's object store once.
    pub fn again(&self) -> Self {
        LocalRefs {
            shared: self.shared.clone(),
            git_dir: self.git_dir.clone(),
            config: Mutex::new(self.config.locked().clone()),
            programs: self.programs.clone(),
        }
    }

    /// The repository as gix holds it, shared with this handle: the same
    /// object store.
    pub fn repository(&self) -> gix::ThreadSafeRepository {
        self.shared.clone()
    }

    /// The same repository, its git run through `programs`, as a profile
    /// that forms a candidate or reads a landing holds it.
    pub fn running(self, programs: crate::programs::Programs) -> Self {
        LocalRefs {
            programs: Some(programs),
            ..self
        }
    }

    /// The repository, through a handle of this thread's own.
    fn repo(&self) -> gix::Repository {
        self.shared.to_thread_local()
    }

    /// The repository with its configuration as `<common>/config` holds it
    /// now, opened again only when that file's length or modification time
    /// moved since it was last read.
    fn configured(&self) -> Result<gix::Repository> {
        let now = stamp(&self.repo().common_dir().join("config"));
        if self.config.locked().0 != now {
            let repo = gix::open(&self.git_dir).map_err(|e| {
                failed(
                    format!("opening the repository at {}: {e}", self.git_dir.display()),
                    e,
                )
            })?;
            *self.config.locked() = (now, repo);
        }
        Ok(self.config.locked().1.clone())
    }

    /// The names of the repository's remotes, as `git remote` lists them,
    /// read with no process.
    pub fn remotes(&self) -> Result<Vec<String>> {
        Ok(self
            .configured()?
            .remote_names()
            .into_iter()
            .map(|n| n.to_string())
            .collect())
    }

    /// The fetch address of the remote `remote` as configured, before any
    /// `insteadOf`: the forge it names is the one an identity is for. Read
    /// with no process.
    pub fn remote_url(&self, remote: &str) -> Result<String> {
        match self.configured_url(remote)? {
            Some(url) => Ok(url),
            None => bail!("the remote {remote:?} has no url"),
        }
    }

    /// The fetch address of `remote` as configured, `None` where it has
    /// none or is no remote.
    fn configured_url(&self, remote: &str) -> Result<Option<String>> {
        let repo = self.configured()?;
        let url = repo
            .try_find_remote_without_url_rewrite(remote)
            .transpose()
            .map_err(|e| failed(format!("reading the remote {remote:?}: {e}"), e))?
            .and_then(|r| r.url(gix::remote::Direction::Fetch).map(|u| u.to_bstring()));
        Ok(url.map(|u| u.to_string()))
    }

    /// The repository as its metrics name it, by the URL of `origin` as
    /// configured and its common directory, [`repository_named`]; read with
    /// no process and no fetch.
    pub fn repository_name(&self) -> Result<String> {
        self.repository_name_at(&self.common_dir()?)
    }

    /// As [`LocalRefs::repository_name`], its common directory called
    /// `common`: where one was renamed, the path that it is known at.
    pub fn repository_name_at(&self, common: &Path) -> Result<String> {
        let origin = self.configured_url("origin")?;
        Ok(repository_named(origin.as_deref(), common))
    }

    /// The repository's default branch: the branch its common directory's
    /// HEAD names, a bare repository's or the main checkout's, as `git
    /// symbolic-ref --short -q HEAD` names it there. `None` when HEAD names
    /// no branch. Read with no process.
    pub fn default_branch(&self) -> Result<Option<String>> {
        let repo = self.repo();
        let head = repo
            .try_find_reference("main-worktree/HEAD")
            .map_err(|e| failed(format!("reading the repository's HEAD: {e}"), e))?;
        Ok(head.and_then(|h| match h.target() {
            gix::refs::TargetRef::Symbolic(name) => Some(name.shorten().to_string()),
            gix::refs::TargetRef::Object(_) => None,
        }))
    }

    /// The repository's branches, `refs/heads/*`, by name, read with no
    /// process.
    pub fn branch_names(&self) -> Result<Vec<String>> {
        let repo = self.repo();
        let refs = repo
            .references()
            .map_err(|e| anyhow!("reading the branches: {e}"))?;
        let mut names = Vec::new();
        for r in refs
            .local_branches()
            .map_err(|e| anyhow!("reading the branches: {e}"))?
        {
            let r = r.map_err(|e| anyhow!("reading the branches: {e}"))?;
            if let Some(name) = r.name().as_bstr().to_string().strip_prefix("refs/heads/") {
                names.push(name.to_string());
            }
        }
        Ok(names)
    }

    /// The names under `prefix`, such as `refs/heads/`, that this host keeps
    /// a ref by, each as it is written: a loose ref's by its file and folders,
    /// and a packed one's by its line. A ref that holds no revision is named
    /// too, since a write of it is a write of its name.
    fn named_under(&self, prefix: &str) -> Result<std::collections::BTreeSet<String>> {
        let common = self.repo().common_dir().to_path_buf();
        let mut names = std::collections::BTreeSet::new();
        // git's own lock files among them, whose names no ref may have.
        let mut keep = |name: &str| {
            if gix::refs::FullName::try_from(format!("{prefix}{name}")).is_ok() {
                names.insert(name.to_string());
            }
        };
        let gone = |e: &std::io::Error| e.kind() == std::io::ErrorKind::NotFound;
        let mut folders = vec![(common.join(prefix), String::new())];
        while let Some((folder, within)) = folders.pop() {
            let entries = match std::fs::read_dir(&folder) {
                Ok(entries) => entries,
                Err(e) if gone(&e) => continue,
                Err(e) => return Err(e).with_context(|| format!("reading {}", folder.display())),
            };
            for entry in entries {
                let entry = entry.with_context(|| format!("reading {}", folder.display()))?;
                let Ok(name) = entry.file_name().into_string() else {
                    continue;
                };
                let name = format!("{within}{name}");
                match entry.file_type() {
                    Ok(kind) if kind.is_dir() => folders.push((entry.path(), format!("{name}/"))),
                    Ok(_) => keep(&name),
                    Err(e) if gone(&e) => {}
                    Err(e) => return Err(e).with_context(|| format!("reading {name}")),
                }
            }
        }
        let packed = match std::fs::read(common.join("packed-refs")) {
            Ok(packed) => packed,
            Err(e) if gone(&e) => Vec::new(),
            Err(e) => return Err(e).context("reading packed-refs"),
        };
        for line in packed.split(|b| *b == b'\n') {
            let line = std::str::from_utf8(line).unwrap_or_default();
            let name = line.split_once(' ').map(|(_, name)| name.trim_end());
            if let Some(name) = name.and_then(|n| n.strip_prefix(prefix)) {
                keep(name);
            }
        }
        Ok(names)
    }

    /// The name that `branch` is kept by under one of `prefixes`, where it is
    /// kept by none as it is written ([`Branch::spelled`]).
    pub(super) fn spelled_under(
        &self,
        branch: &str,
        prefixes: &[String],
    ) -> Result<Option<String>> {
        let spelling = self.spelling()?;
        if !spelling.joins() {
            return Ok(None);
        }
        let mut found = None;
        for prefix in prefixes {
            let names = self.named_under(prefix)?;
            if names.contains(branch) {
                return Ok(None);
            }
            found = found.or_else(|| names.into_iter().find(|n| spelling.same(n, branch)));
        }
        Ok(found)
    }

    /// The tips of every branch the host holds, its own and each remote's
    /// tracking branch as last fetched, each once, read with no process.
    pub fn tips(&self) -> Result<Vec<Rev>> {
        let repo = self.repo();
        let refs = repo
            .references()
            .map_err(|e| anyhow!("reading the branches: {e}"))?;
        let mut tips: Vec<Rev> = Vec::new();
        let listed = refs
            .local_branches()
            .and_then(|l| Ok(l.chain(refs.remote_branches()?)))
            .map_err(|e| anyhow!("reading the branches: {e}"))?;
        for r in listed {
            let mut r = r.map_err(|e| anyhow!("reading the branches: {e}"))?;
            // A ref that names nothing, as git's listing passes it by.
            let Ok(id) = r.peel_to_id() else { continue };
            let tip = Rev::new(id.to_string());
            if !tips.contains(&tip) {
                tips.push(tip);
            }
        }
        Ok(tips)
    }

    /// The repository's common git directory, the same from every
    /// worktree, canonicalized.
    pub fn common_dir(&self) -> Result<PathBuf> {
        std::fs::canonicalize(self.repo().common_dir())
            .context("canonicalizing the common git directory")
    }

    /// The git directory of the worktree it was opened from.
    pub fn git_dir(&self) -> &Path {
        &self.git_dir
    }

    /// The revision a full ref name points at, or `None` when it does not
    /// exist.
    pub fn read_ref(&self, name: &str) -> Result<Option<Rev>> {
        let repo = self.repo();
        let found = repo
            .try_find_reference(name)
            .map_err(|e| failed(format!("reading {name}: {e}"), e))?;
        let Some(mut r) = found else { return Ok(None) };
        let id = r
            .peel_to_id()
            .map_err(|e| failed(format!("peeling {name}: {e}"), e))?;
        Ok(Some(Rev::new(id.to_string())))
    }

    /// Every ref under `prefix`, such as
    /// `refs/sluice-fetched/origin/state/`, by the rest of its name, with
    /// the revision it names; read with no process.
    pub fn refs_under(&self, prefix: &str) -> Result<Vec<(String, Rev)>> {
        let repo = self.repo();
        let refs = repo
            .references()
            .map_err(|e| failed(format!("reading {prefix}: {e}"), e))?;
        let mut out = Vec::new();
        for r in refs
            .prefixed(prefix)
            .map_err(|e| failed(format!("reading {prefix}: {e}"), e))?
        {
            let mut r = r.map_err(|e| failed(format!("reading {prefix}: {e}"), e))?;
            let name = r.name().as_bstr().to_string();
            let Some(rest) = name.strip_prefix(prefix) else {
                continue;
            };
            let id = r
                .peel_to_id()
                .map_err(|e| failed(format!("peeling {name}: {e}"), e))?;
            out.push((rest.to_string(), Rev::new(id.to_string())));
        }
        Ok(out)
    }

    /// Every file of `commit`'s tree, by path, with its blob and its bytes,
    /// read with no process: what `git ls-tree -r` lists and `git cat-file
    /// --batch` reads of it.
    pub fn tree_files(&self, commit: &str) -> Result<BTreeMap<String, (String, Vec<u8>)>> {
        let id = ObjectId::from_hex(commit.as_bytes())
            .map_err(|e| anyhow!("{commit} is not an object id: {e}"))?;
        let repo = self.repo();
        let tree = repo
            .find_object(id)
            .map_err(|e| anyhow!("reading {commit}: {e}"))?
            .peel_to_tree()
            .map_err(|e| anyhow!("{commit} has no tree: {e}"))?;
        let mut files = BTreeMap::new();
        self.files_of(&tree, "", &mut files)?;
        Ok(files)
    }

    /// Every file of a commit's tree, by path, with its blob's id, no blob
    /// read: what an index that reads only blobs it has not seen lists.
    pub fn tree_entries(&self, commit: &str) -> Result<Vec<(String, String)>> {
        let id = ObjectId::from_hex(commit.as_bytes())
            .map_err(|e| anyhow!("{commit} is not an object id: {e}"))?;
        let repo = self.repo();
        let tree = repo
            .find_object(id)
            .map_err(|e| anyhow!("reading {commit}: {e}"))?
            .peel_to_tree()
            .map_err(|e| anyhow!("{commit} has no tree: {e}"))?;
        let mut entries = Vec::new();
        self.entries_of(&tree, "", &mut entries)?;
        Ok(entries)
    }

    fn entries_of(
        &self,
        tree: &gix::Tree<'_>,
        under: &str,
        entries: &mut Vec<(String, String)>,
    ) -> Result<()> {
        let decoded = tree
            .decode()
            .map_err(|e| anyhow!("reading the tree {}: {e}", tree.id))?;
        for e in &decoded.entries {
            let path = format!("{under}{}", e.filename);
            if e.mode.is_tree() {
                // The tree's own repository, the caller's handle.
                let object = tree
                    .repo
                    .find_object(e.oid)
                    .map_err(|err| anyhow!("reading {path}: {err}"))?;
                self.entries_of(&object.into_tree(), &format!("{path}/"), entries)?;
            } else if e.mode.is_blob_or_symlink() {
                entries.push((path, e.oid.to_string()));
            }
        }
        Ok(())
    }

    /// The blob `oid`'s bytes, read with no process.
    pub fn blob(&self, oid: &str) -> Result<Vec<u8>> {
        let id = ObjectId::from_hex(oid.as_bytes())
            .map_err(|e| anyhow!("{oid} is not an object id: {e}"))?;
        Ok(self
            .repo()
            .find_object(id)
            .map_err(|e| anyhow!("reading {oid}: {e}"))?
            .data
            .clone())
    }

    fn files_of(
        &self,
        tree: &gix::Tree<'_>,
        under: &str,
        files: &mut BTreeMap<String, (String, Vec<u8>)>,
    ) -> Result<()> {
        let decoded = tree
            .decode()
            .map_err(|e| anyhow!("reading the tree {}: {e}", tree.id))?;
        for e in &decoded.entries {
            let path = format!("{under}{}", e.filename);
            // The tree's own repository, the caller's handle.
            let object = tree
                .repo
                .find_object(e.oid)
                .map_err(|err| anyhow!("reading {path}: {err}"))?;
            if e.mode.is_tree() {
                self.files_of(&object.into_tree(), &format!("{path}/"), files)?;
            } else if e.mode.is_blob_or_symlink() {
                files.insert(path, (e.oid.to_string(), object.data.clone()));
            }
        }
        Ok(())
    }

    /// Set `branch`, the host's copy of a branch kept on a remote, to `to`
    /// from exactly `expected`, or from its absence when `expected` is
    /// `None`; a copy found elsewhere is reported, never forced
    /// (`a-remote-branchs-host-ref-is-a-copy-sluice-levels-and-never-reads`).
    pub fn level_copy(&self, branch: &str, expected: Option<&Rev>, to: &Rev) -> Result<Moved> {
        let previous = match expected {
            Some(rev) => PreviousValue::MustExistAndMatch(Target::Object(self.id(rev)?)),
            None => PreviousValue::MustNotExist,
        };
        let message = format!("sluice: level {branch} to its landing");
        match self.edit_as(branch, previous, to, &message) {
            Ok(Moved::Moved) => Ok(Moved::Moved),
            // A copy found elsewhere is reported with what it holds, however
            // the refusal came; one still at `expected` failed for a reason
            // of its own, git's lock among them.
            other => match self.held(branch)? {
                found if found.as_ref() != expected => Ok(Moved::Elsewhere(found)),
                _ => other,
            },
        }
    }

    /// Move `branch` to `to` from `expected`; a branch found elsewhere is
    /// reported, never retried blind
    /// (`a-branch-moves-only-from-the-revision-it-expects`).
    fn edit(&self, branch: &str, expected: PreviousValue, to: &Rev) -> Result<Moved> {
        self.edit_as(branch, expected, to, &format!("sluice: land on {branch}"))
    }

    /// As [`LocalRefs::edit`], with `message` in the reflog.
    fn edit_as(
        &self,
        branch: &str,
        expected: PreviousValue,
        to: &Rev,
        message: &str,
    ) -> Result<Moved> {
        let new = self.id(to)?;
        let change = Change::Update {
            log: LogChange {
                mode: RefLog::AndReference,
                force_create_reflog: false,
                message: message.into(),
            },
            expected,
            new: Target::Object(new),
        };
        self.transact(&full_name(branch), change)
    }

    /// Set the ref `name` to `to`, whatever it holds: a copy of a remote's
    /// ref sluice just pushed, so the next read finds it with no fetch.
    pub fn write_ref(&self, name: &str, to: &Rev) -> Result<()> {
        let change = Change::Update {
            log: LogChange {
                mode: RefLog::AndReference,
                force_create_reflog: false,
                message: "sluice: pushed".into(),
            },
            expected: PreviousValue::Any,
            new: Target::Object(self.id(to)?),
        };
        match self.transact(name, change)? {
            Moved::Moved => Ok(()),
            Moved::Elsewhere(_) => bail!("{name} could not be written"),
            Moved::Refused(words) => bail!("{name} could not be written: {words}"),
        }
    }

    /// The branch `refs/remotes/<remote>/HEAD` names, as `git remote
    /// set-head` set it; `None` where it is unset. Read with no process.
    pub fn default_branch_of(&self, remote: &str) -> Result<Option<String>> {
        let name = format!("refs/remotes/{remote}/HEAD");
        let repo = self.repo();
        let head = repo
            .try_find_reference(name.as_str())
            .map_err(|e| failed(format!("reading {name}: {e}"), e))?;
        let prefix = format!("refs/remotes/{remote}/");
        Ok(head.and_then(|h| match h.target() {
            gix::refs::TargetRef::Symbolic(to) => to
                .as_bstr()
                .to_string()
                .strip_prefix(&prefix)
                .map(str::to_string),
            gix::refs::TargetRef::Object(_) => None,
        }))
    }

    /// Whether the ref `name` is there, a symbolic ref whose target is
    /// not among them, read with no process.
    pub fn has_ref(&self, name: &str) -> Result<bool> {
        Ok(self
            .repo()
            .try_find_reference(name)
            .map_err(|e| failed(format!("reading {name}: {e}"), e))?
            .is_some())
    }

    /// Point the symbolic ref `name` at the ref `to`, as `git remote
    /// set-head` points `refs/remotes/<remote>/HEAD`, with no process.
    pub fn write_symbolic(&self, name: &str, to: &str) -> Result<()> {
        let change = Change::Update {
            log: LogChange {
                mode: RefLog::AndReference,
                force_create_reflog: false,
                message: "sluice: the remote's HEAD".into(),
            },
            expected: PreviousValue::Any,
            new: Target::Symbolic(
                to.try_into()
                    .map_err(|e| anyhow!("{to} is not a ref name: {e}"))?,
            ),
        };
        match self.transact(name, change)? {
            Moved::Moved => Ok(()),
            Moved::Elsewhere(_) => bail!("{name} could not be written"),
            Moved::Refused(words) => bail!("{name} could not be written: {words}"),
        }
    }

    /// Remove the ref `name`, whatever it holds: a pushed branch's local
    /// copies once the remote's is gone. Removing one that is absent does
    /// nothing.
    pub fn delete_ref(&self, name: &str) -> Result<()> {
        if self.read_ref(name)?.is_none() {
            return Ok(());
        }
        let change = Change::Delete {
            expected: PreviousValue::Any,
            log: RefLog::AndReference,
        };
        match self.transact(name, change)? {
            Moved::Moved => Ok(()),
            Moved::Elsewhere(_) => bail!("{name} could not be removed"),
            Moved::Refused(words) => bail!("{name} could not be removed: {words}"),
        }
    }

    /// One ref edit, as sluice; a ref found other than `change` expects is
    /// reported, never retried blind.
    fn transact(&self, name: &str, change: Change) -> Result<Moved> {
        self.transact_together(name, vec![edit_of(name, change)?])
    }

    /// `edits` made in one transaction, all or none, `branch` the ref that a
    /// failure names.
    fn transact_together(&self, branch: &str, edits: Vec<RefEdit>) -> Result<Moved> {
        let who = signature(
            &Author::sluice(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .context("the clock is before 1970")?
                .as_secs() as i64,
        );
        let mut buf = gix::date::parse::TimeBuf::default();
        match self
            .repo()
            .edit_references_as(edits, Some(who.to_ref(&mut buf)))
        {
            Ok(_) => Ok(Moved::Moved),
            Err(e) => {
                if let Some(out) = e.downcast_any_ref::<ReferenceOutOfDate>() {
                    let actual = match &out.actual {
                        Target::Object(id) => Some(Rev::new(id.to_string())),
                        Target::Symbolic(_) => None,
                    };
                    Ok(Moved::Elsewhere(actual))
                } else if e.classify().is_not_found() {
                    Ok(Moved::Elsewhere(None))
                } else if e
                    .downcast_any_ref::<std::io::Error>()
                    .is_some_and(|io| io.kind() == std::io::ErrorKind::AlreadyExists)
                {
                    Err(anyhow!("git holds the lock on {branch}: {e}"))
                } else {
                    Err(anyhow!("moving {branch}: {e}"))
                }
            }
        }
    }

    fn id(&self, rev: &Rev) -> Result<ObjectId> {
        let id = ObjectId::from_hex(rev.as_str().as_bytes())
            .map_err(|e| failed(format!("{rev} is not an object id: {e}"), e))?;
        self.repo()
            .find_object(id)
            .map_err(|e| failed(format!("no object {rev}: {e}"), e))?;
        Ok(id)
    }

    /// What `revision` names ([`Branch::named`]), a tag read by `tag` and a
    /// branch's name by `branch`. A name git takes for no ref is neither.
    pub(crate) fn named_by(
        &self,
        revision: &str,
        tag: &dyn Fn(&str) -> Result<Option<Rev>>,
        branch: &dyn Fn(&str) -> Result<bool>,
    ) -> Result<Named> {
        let whole = |rev: Rev| {
            Ok(match self.is_commit(&rev)? {
                true => Named::Commit(rev),
                false => Named::Nothing,
            })
        };
        if revision.len() == gix::hash::Kind::Sha1.len_in_hex() && is_hex(revision) {
            return whole(Rev::new(revision.to_ascii_lowercase()));
        }
        let is_ref = |name: String| gix::refs::FullName::try_from(name).is_ok();
        if let Some(name) = revision.strip_prefix("refs/heads/") {
            return Ok(match is_ref(revision.into()) && branch(name)? {
                true => Named::Branch,
                false => Named::Nothing,
            });
        }
        let name = revision.strip_prefix("refs/tags/").unwrap_or(revision);
        if is_ref(format!("refs/tags/{name}")) {
            if let Some(at) = tag(name)? {
                return whole(at);
            }
            if name == revision && branch(name)? {
                return Ok(Named::Branch);
            }
        }
        match name == revision && is_hex(revision) {
            true => self.begins_with(&revision.to_ascii_lowercase()),
            false => Ok(Named::Nothing),
        }
    }

    /// Whether this host holds `rev` as a commit.
    fn is_commit(&self, rev: &Rev) -> Result<bool> {
        let id = ObjectId::from_hex(rev.as_str().as_bytes())
            .map_err(|e| anyhow!("{rev} is not an object id: {e}"))?;
        let repo = self.repo();
        let found = repo
            .try_find_object(id)
            .map_err(|e| anyhow!("reading {rev}: {e}"))?;
        Ok(found.is_some_and(|o| o.kind == gix::object::Kind::Commit))
    }

    /// The one commit that begins with `short`, as git reads a shortened
    /// commit: an object of another kind that does is passed over.
    fn begins_with(&self, short: &str) -> Result<Named> {
        let Ok(prefix) = gix::hash::Prefix::from_hex(short) else {
            return Ok(Named::Nothing);
        };
        let mut held = std::collections::HashSet::new();
        self.repo()
            .objects
            .lookup_prefix(prefix, Some(&mut held))
            .map_err(|e| anyhow!("reading {short}: {e}"))?;
        let mut commits = Vec::new();
        for id in held {
            let rev = Rev::new(id.to_string());
            if self.is_commit(&rev)? {
                commits.push(rev);
            }
        }
        Ok(match commits.len() {
            0 => Named::Nothing,
            1 => Named::Commit(commits.remove(0)),
            _ => Named::NotUnique,
        })
    }

    /// The landing `commit` written as `author`, its author and its
    /// committer, at the time now: the one the branch's remote is pushed as.
    pub fn commit_as(&self, commit: &LandingCommit, author: &Author) -> Result<Rev> {
        let tested = self.id(&commit.tree_of)?;
        let tree = self
            .repo()
            .find_commit(tested)
            .map_err(|e| anyhow!("{} is not a commit: {e}", commit.tree_of))?
            .tree_id()
            .map_err(|e| anyhow!("{e}"))?
            .detach();
        let parents = [self.id(&commit.parent)?, self.id(&commit.head)?];
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .context("the clock is before 1970")?
            .as_secs() as i64;
        self.write_commit(tree, parents, &commit.message, author, now)
    }

    /// The candidate of `base` and `top` whose tree is `tree`. Its name and
    /// time are fixed, whatever the remote is pushed as, so one combination
    /// forms one commit wherever and whenever it is formed
    /// (`a-candidate-is-its-head-merged-onto-its-revision`).
    /// `head` merged onto `onto` by `git merge-tree --write-tree`: its
    /// tree, which no ref names, or the paths in conflict.
    fn merge_tree(&self, onto: &Rev, head: &Rev) -> Result<Merged> {
        let (base, top) = (self.id(onto)?, self.id(head)?);
        let out = self.git(&[
            "merge-tree",
            "--write-tree",
            "-z",
            "--name-only",
            "--no-messages",
            &base.to_string(),
            &top.to_string(),
        ])?;
        merged(&out.stdout, out.status.code()).ok_or_else(|| {
            anyhow!(
                "git merge-tree {onto} {head} exited {:?}: {}",
                out.status.code(),
                String::from_utf8_lossy(&out.stderr).trim()
            )
        })
    }

    /// The tree of the commit `rev`.
    fn tree_of(&self, rev: &Rev) -> Result<ObjectId> {
        let id = self.id(rev)?;
        let repo = self.repo();
        let tree = repo
            .find_object(id)
            .map_err(|e| anyhow!("reading {rev}: {e}"))?
            .peel_to_tree()
            .map_err(|e| anyhow!("{rev} has no tree: {e}"))?;
        Ok(tree.id)
    }

    fn candidate(&self, tree: ObjectId, base: ObjectId, top: ObjectId) -> Result<Rev> {
        self.write_commit(
            tree,
            [base, top],
            "sluice candidate\n",
            &Author::sluice(),
            0,
        )
    }

    /// The best common ancestor of `a` and `b`, `None` where they share no
    /// commit: what `git merge-base` answers, by git's own walk, read with
    /// no process.
    fn base(&self, a: ObjectId, b: ObjectId) -> Result<Option<ObjectId>> {
        self.repo()
            .merge_base(a, b)
            .map(|found| found.map(gix::Id::detach))
            .map_err(|e| anyhow!("the merge base of {a} and {b}: {e}"))
    }

    fn write_commit<const N: usize>(
        &self,
        tree: ObjectId,
        parents: [ObjectId; N],
        message: &str,
        author: &Author,
        seconds: i64,
    ) -> Result<Rev> {
        let who = signature(author, seconds);
        let commit = gix::objs::Commit {
            tree,
            parents: parents.into_iter().collect(),
            author: who.clone(),
            committer: who,
            encoding: None,
            message: message.into(),
            extra_headers: vec![],
        };
        let id = self
            .repo()
            .write_object(&commit)
            .map_err(|e| anyhow!("writing a commit: {e}"))?
            .detach();
        Ok(Rev::new(id.to_string()))
    }

    /// A commit with no parent whose tree holds `file` alone, of `bytes`,
    /// written with no process as sluice at the epoch, so the same bytes are
    /// one commit wherever and whenever they are written.
    pub fn root_commit(&self, file: &str, bytes: &[u8], message: &str) -> Result<Rev> {
        let repo = self.repo();
        let blob = repo
            .write_blob(bytes)
            .map_err(|e| anyhow!("writing a blob: {e}"))?
            .detach();
        let mut tree = repo
            .edit_tree(ObjectId::empty_tree(gix::hash::Kind::Sha1))
            .map_err(|e| anyhow!("making a tree: {e}"))?;
        tree.upsert(file, gix::objs::tree::EntryKind::Blob, blob)
            .map_err(|e| anyhow!("putting {file} in a tree: {e}"))?;
        let tree = tree
            .write()
            .map_err(|e| anyhow!("writing a tree: {e}"))?
            .detach();
        self.write_commit(tree, [], message, &Author::sluice(), 0)
    }

    /// The git command, for what gix has no equivalent of. Its identity,
    /// [`Author::sluice`], since no command it runs writes a commit, and
    /// its configuration are pinned, nothing it inherits from a hook or a
    /// session points it elsewhere, and it reads nothing from stdin. It has
    /// [`sluice_seams::MERGE_WITHIN`], since its branch waits for it.
    fn git(&self, args: &[&str]) -> Result<Output> {
        let sluice = Author::sluice();
        let programs = self.programs.as_ref().ok_or_else(|| {
            anyhow!(
                "the repository at {} was opened with no child call to run git {} through",
                self.git_dir.display(),
                args.join(" ")
            )
        })?;
        let mut command = programs.git();
        command
            .arg("--git-dir")
            .arg(&self.git_dir)
            .args(args)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_OBJECT_DIRECTORY")
            .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", &sluice.name)
            .env("GIT_AUTHOR_EMAIL", &sluice.email)
            .env("GIT_COMMITTER_NAME", &sluice.name)
            .env("GIT_COMMITTER_EMAIL", &sluice.email)
            .stdin(Stdio::null());
        programs
            .output_within("git", command, sluice_seams::MERGE_WITHIN)
            .with_context(|| format!("running git {}", args.join(" ")))
    }
}

/// `author` at `seconds` since the epoch, in UTC.
fn signature(author: &Author, seconds: i64) -> gix::actor::Signature {
    gix::actor::Signature {
        name: author.name.as_str().into(),
        email: author.email.as_str().into(),
        time: gix::date::Time { seconds, offset: 0 },
    }
}

/// The edit that makes `change` of the ref `name` itself.
fn edit_of(name: &str, change: Change) -> Result<RefEdit> {
    Ok(RefEdit {
        change,
        name: name
            .to_string()
            .try_into()
            .map_err(|e| anyhow!("{name} is not a ref name: {e}"))?,
        deref: false,
    })
}

fn full_name(branch: &str) -> String {
    format!("refs/heads/{branch}")
}

/// How the file system that keeps the refs of the common git directory
/// `common` joins their names, found by asking it for a folder that is there by
/// its name in other letters. git's `core.ignorecase` says the same of most
/// repositories, but whoever runs git can set it for one command. macOS joins
/// the forms of a letter on each of its own file systems, and one that joins
/// large letters with small ones joins the forms too. A repository that keeps
/// its refs in git's reftable has no file for each, so each name is exact: it
/// has a file at `refs/heads`, where the others have a folder.
fn spelling_of(common: &Path) -> Result<Spelling> {
    use std::os::unix::fs::MetadataExt as _;
    if common.join("refs/heads").is_file() {
        return Ok(Spelling::Exact);
    }
    let what = |path: PathBuf| match std::fs::symlink_metadata(&path) {
        Ok(m) => Ok(Some((m.dev(), m.ino()))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    };
    for (name, other) in [("refs", "REFS"), ("refs/heads", "refs/HEADS")] {
        let there = what(common.join(name))?;
        if there.is_some() && there == what(common.join(other))? {
            return Ok(Spelling::Letters);
        }
    }
    Ok(match cfg!(target_os = "macos") {
        true => Spelling::Forms,
        false => Spelling::Exact,
    })
}

fn is_object_id(field: &[u8]) -> bool {
    matches!(field.len(), 40 | 64) && field.iter().all(u8::is_ascii_hexdigit)
}

/// What `git merge-tree --write-tree -z --name-only --no-messages` said.
#[derive(Debug, PartialEq, Eq)]
enum Merged {
    /// Exit 0: the merge's tree.
    Clean(ObjectId),
    /// Exit 1: every path in conflict, each once, in git's order.
    Conflict(Vec<String>),
}

/// `git merge-tree`'s output `stdout` and exit `code` read: its tree, or
/// the paths in conflict; `None` for anything else, an exit of its own or
/// an output that does not begin with a tree, which is an error and never
/// a conflict.
fn merged(stdout: &[u8], code: Option<i32>) -> Option<Merged> {
    let mut fields = stdout.split(|b| *b == 0);
    let first = fields.next().unwrap_or_default();
    if !is_object_id(first) {
        return None;
    }
    match code {
        Some(0) => ObjectId::from_hex(first).ok().map(Merged::Clean),
        Some(1) => {
            let mut paths: Vec<String> = Vec::new();
            for f in fields.take_while(|f| !f.is_empty()) {
                let p = String::from_utf8_lossy(f).into_owned();
                if !paths.contains(&p) {
                    paths.push(p);
                }
            }
            Some(Merged::Conflict(paths))
        }
        _ => None,
    }
}

/// Whether `text` is hexadecimal digits alone.
fn is_hex(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_hexdigit())
}

impl LocalRefs {
    /// The tip of each branch of `remote` as last fetched. Its `HEAD` names
    /// one of them, or one that is gone, so it is left out.
    pub fn tips_of(&self, remote: &str) -> Result<Vec<Rev>> {
        let prefix = format!("refs/remotes/{remote}/");
        let repo = self.repo();
        let refs = repo
            .references()
            .map_err(|e| anyhow!("reading {prefix}: {e}"))?;
        let refs = refs
            .prefixed(prefix.as_str())
            .map_err(|e| anyhow!("reading {prefix}: {e}"))?;
        let mut tips = Vec::new();
        for r in refs {
            let r = r.map_err(|e| anyhow!("reading {prefix}: {e}"))?;
            if let gix::refs::TargetRef::Object(id) = r.target() {
                tips.push(Rev::new(id.to_string()));
            }
        }
        Ok(tips)
    }

    /// The highest number of a submission that a landing on the first-parent
    /// line of one of `tips` names in its trailers, none where none does. The
    /// whole of each line is read, and what they share is read once.
    pub fn highest_submission(&self, tips: &[&Rev]) -> Result<Option<i64>> {
        let repo = self.repo();
        let ids = tips.iter().map(|tip| self.id(tip));
        let walk = repo
            .rev_walk(ids.collect::<Result<Vec<_>>>()?)
            .first_parent_only()
            .all()
            .map_err(|e| anyhow!("the commits of {tips:?}: {e}"))?;
        let mut highest = None;
        for commit in walk {
            let id = commit
                .map_err(|e| anyhow!("the commits of {tips:?}: {e}"))?
                .id;
            let commit = repo
                .find_commit(id)
                .map_err(|e| anyhow!("reading the commit {id}: {e}"))?;
            let message = commit.message_raw_sloppy().to_string();
            highest = highest.max(submission_in(&message));
        }
        Ok(highest)
    }
}

/// The number that a landing's `message` names in its last paragraph.
fn submission_in(message: &str) -> Option<i64> {
    let (_, trailers) = message.trim_end().rsplit_once("\n\n")?;
    let numbers = trailers
        .lines()
        .filter_map(|line| line.strip_prefix("Sluice-Submission: "));
    numbers.filter_map(|n| n.trim().parse().ok()).max()
}

impl Branch for LocalRefs {
    /// The host's ref is the branch here: nothing to fetch, read as
    /// [`LocalRefs::held`] reads it.
    fn fetch(&self, branch: &str) -> Result<Option<Rev>> {
        self.held(branch)
    }

    /// The host's ref of the branch.
    fn held(&self, branch: &str) -> Result<Option<Rev>> {
        self.read_ref(&full_name(branch))
    }

    /// An object lookup; a revision that names no object id is none the
    /// host holds.
    fn holds(&self, rev: &Rev) -> Result<bool> {
        Ok(ObjectId::from_hex(rev.as_str().as_bytes()).is_ok_and(|id| self.repo().has_object(id)))
    }

    /// The host's own tags and branches: no remote holds the branch.
    fn named(&self, _: &str, revision: &str) -> Result<Named> {
        self.named_by(
            revision,
            &|tag| self.read_ref(&format!("refs/tags/{tag}")),
            &|branch| Ok(self.held(branch)?.is_some()),
        )
    }

    /// The host's own refs are the branch's, and [`Branch::named`] reads
    /// them alone.
    fn named_here(&self, branch: &str, revision: &str) -> Result<Named> {
        self.named(branch, revision)
    }

    fn shortened(&self, short: &str) -> Result<Named> {
        self.begins_with(&short.to_ascii_lowercase())
    }

    /// The host's ref is the branch here: it has no copy apart from it.
    fn copy(&self, _branch: &str) -> Result<HostCopy> {
        Ok(HostCopy::Itself)
    }

    fn level(&self, branch: &str, _expected: Option<&Rev>, _to: &Rev) -> Result<Moved> {
        bail!("{branch} is kept in this host's own refs, which have no copy of it to level")
    }

    fn read_file(&self, rev: &Rev, path: &str) -> Result<Option<Vec<u8>>> {
        let id = self.id(rev)?;
        let repo = self.repo();
        let tree = repo
            .find_object(id)
            .map_err(|e| failed(format!("{e}"), e))?
            .peel_to_tree()
            .map_err(|e| failed(format!("{rev} has no tree: {e}"), e))?;
        let Some(entry) = tree
            .lookup_entry_by_path(path)
            .map_err(|e| failed(format!("looking up {path} in {rev}: {e}"), e))?
        else {
            return Ok(None);
        };
        let object = entry
            .object()
            .map_err(|e| failed(format!("reading {path} in {rev}: {e}"), e))?;
        Ok(Some(object.data.clone()))
    }

    fn form(&self, onto: &Rev, head: &Rev) -> Result<Formed> {
        let (base, top) = (self.id(onto)?, self.id(head)?);
        match self.merge_tree(onto, head)? {
            Merged::Clean(tree) => Ok(Formed::Revision(self.candidate(tree, base, top)?)),
            Merged::Conflict(paths) => Ok(Formed::Conflict { paths }),
        }
    }

    /// `git merge-tree --write-tree` as [`Branch::form`] runs it, and no
    /// commit written: the tree it writes no ref names. The merge changes
    /// nothing where that tree is `onto`'s own.
    fn merges(&self, onto: &Rev, head: &Rev) -> Result<Merges> {
        Ok(match self.merge_tree(onto, head)? {
            Merged::Clean(tree) => Merges::Clean {
                changes: tree != self.tree_of(onto)?,
            },
            Merged::Conflict(paths) => Merges::Conflict { paths },
        })
    }

    /// `git log --format=%H%x00%s <onto> ^<head> -- <paths>`, run as
    /// [`Branch::merges`] runs git, its paths read literally: git's own
    /// history simplification passes over a landing that only brought a
    /// contested change in, and names the commit that made it.
    fn contesting(
        &self,
        onto: &Rev,
        head: &Rev,
        paths: &[String],
        most: usize,
    ) -> Result<(Vec<ContestingCommit>, usize)> {
        if paths.is_empty() {
            return Ok((Vec::new(), 0));
        }
        let (onto_id, head_id) = (self.id(onto)?.to_string(), self.id(head)?.to_string());
        let lacked = format!("^{head_id}");
        let mut args = vec![
            "--literal-pathspecs",
            "log",
            "--format=%H%x00%s",
            onto_id.as_str(),
            lacked.as_str(),
            "--",
        ];
        args.extend(paths.iter().map(String::as_str));
        let out = self.git(&args)?;
        if !out.status.success() {
            bail!(
                "git log {onto} ^{head} exited {:?}: {}",
                out.status.code(),
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        let listed = String::from_utf8_lossy(&out.stdout);
        let mut commits = Vec::new();
        let mut more = 0;
        for line in listed.lines().filter(|l| !l.is_empty()) {
            if commits.len() == most {
                more += 1;
                continue;
            }
            let (revision, subject) = line.split_once('\0').unwrap_or((line, ""));
            commits.push(ContestingCommit {
                revision: Rev::new(revision.to_string()),
                subject: subject.to_string(),
            });
        }
        Ok((commits, more))
    }

    /// The landing written as [`Author::sluice`]: a branch in the host's
    /// own refs is pushed as no identity.
    fn commit(&self, _: &str, commit: &LandingCommit) -> Result<Rev> {
        self.commit_as(commit, &Author::sluice())
    }

    fn contains(&self, tip: &Rev, rev: &Rev) -> Result<bool> {
        let tip = self.id(tip)?;
        // A commit this host does not have, as another host's landing the
        // remote has since lost, is in no revision read here.
        let rev = ObjectId::from_hex(rev.as_str().as_bytes())
            .map_err(|e| anyhow!("{rev} is not an object id: {e}"))?;
        let commit = {
            let repo = self.repo();
            let found = repo
                .try_find_object(rev)
                .map_err(|e| anyhow!("reading {rev}: {e}"))?;
            found.is_some_and(|o| o.kind == gix::object::Kind::Commit)
        };
        if !commit {
            return Ok(false);
        }
        // `rev` is in `tip`'s history exactly where it is their best common
        // ancestor, as `git merge-base --is-ancestor` answers it.
        Ok(self.base(rev, tip)? == Some(rev))
    }

    fn message(&self, rev: &Rev) -> Result<String> {
        let id = self.id(rev)?;
        let failed = |e: &dyn std::fmt::Display| anyhow!("reading the message of {rev}: {e}");
        let repo = self.repo();
        let commit = repo.find_commit(id).map_err(|e| failed(&e))?;
        let message = commit.message_raw().map_err(|e| failed(&e))?;
        Ok(message.to_string())
    }

    fn lacked(&self, onto: &Rev, head: &Rev) -> Result<Vec<Rev>> {
        let (onto_id, head_id) = (self.id(onto)?, self.id(head)?);
        let failed = |e: &dyn std::fmt::Display| anyhow!("the commits of {head} {onto} lacks: {e}");
        let repo = self.repo();
        let walk = repo
            .rev_walk([head_id])
            .with_hidden([onto_id])
            .all()
            .map_err(|e| failed(&e))?;
        walk.map(|c| Ok(Rev::new(c.map_err(|e| failed(&e))?.id.to_string())))
            .collect()
    }

    /// As `git merge-base` answers it, read with no process: `None` where
    /// the two share no commit.
    fn merge_base(&self, a: &Rev, b: &Rev) -> Result<Option<Rev>> {
        let (a, b) = (self.id(a)?, self.id(b)?);
        Ok(self.base(a, b)?.map(|id| Rev::new(id.to_string())))
    }

    /// The two trees of the folder alone are compared, with no git; a file
    /// that moved is its two paths.
    fn changed_in(&self, from: &Rev, to: &Rev, folder: &str) -> Result<Vec<String>> {
        let failed = |e: &dyn std::fmt::Display| {
            anyhow!("the files of {folder} that differ between {from} and {to}: {e}")
        };
        let repo = self.repo();
        let tree = |rev: &Rev| -> Result<gix::Tree<'_>> {
            let object = repo.find_object(self.id(rev)?).map_err(|e| failed(&e))?;
            let tree = object.peel_to_tree().map_err(|e| failed(&e))?;
            let entry = tree.lookup_entry_by_path(folder).map_err(|e| failed(&e))?;
            Ok(match entry.filter(|e| e.mode().is_tree()) {
                Some(entry) => entry.object().map_err(|e| failed(&e))?.into_tree(),
                None => repo.empty_tree(),
            })
        };
        let (old, new) = (tree(from)?, tree(to)?);
        let mut options = gix::diff::Options::default();
        options.track_path().track_rewrites(None);
        let changes = repo
            .diff_tree_to_tree(&old, &new, options)
            .map_err(|e| failed(&e))?;
        let mut files: Vec<String> = changes
            .iter()
            .filter(|c| !c.entry_mode().is_tree())
            .map(|c| format!("{folder}/{}", c.location()))
            .collect();
        files.sort();
        Ok(files)
    }

    /// No forge judges a move of the host's own refs.
    fn may_write_workflows(&self, _: &str) -> Result<Option<bool>> {
        Ok(Some(true))
    }

    /// The oldest commit of `tip`'s first-parent line that descends from
    /// `rev`, as the last of `git rev-list --first-parent --ancestry-path
    /// rev..tip` names it, found by a first-parent walk with gix that stops
    /// at `rev` or at the first commit that does not descend from it: the
    /// commit that landed it, or, where its first parent is `rev`, the
    /// commit after `rev` on the line, which then landed itself.
    fn landed_by(&self, tip: &Rev, rev: &Rev) -> Result<Option<Rev>> {
        if !self.contains(tip, rev)? {
            return Ok(None);
        }
        let (top, of) = (self.id(tip)?, self.id(rev)?);
        let repo = self.repo();
        let first_parent = |id: ObjectId| -> Result<Option<ObjectId>> {
            let commit = repo
                .find_commit(id)
                .map_err(|e| anyhow!("reading the commit {id}: {e}"))?;
            let first = commit.parent_ids().next().map(gix::Id::detach);
            Ok(first)
        };
        // The descendants of `rev` on the line are its newest commits, so
        // the walk ends at the first that is none.
        let mut oldest = None;
        let mut at = Some(top);
        while let Some(id) = at {
            if id == of || self.base(of, id)? != Some(of) {
                break;
            }
            oldest = Some(id);
            at = first_parent(id)?;
        }
        let Some(oldest) = oldest else {
            return Ok(Some(rev.clone()));
        };
        if first_parent(oldest)? == Some(of) {
            return Ok(Some(rev.clone()));
        }
        Ok(Some(Rev::new(oldest.to_string())))
    }

    fn remote(&self, _: &str) -> Result<Option<String>> {
        Ok(None)
    }

    /// A branch in the host's own refs has no lead ref: no other host can
    /// move it.
    fn lead(&self, _: &str) -> Result<Option<Holder>> {
        Ok(None)
    }

    fn take_lead(&self, _: &str, _: &Holder, _: Over<'_>) -> Result<Taken> {
        Ok(Taken::Named)
    }

    fn move_to(&self, branch: &str, _: &Holder, expected: &Rev, to: &Rev) -> Result<Landed> {
        let from = self.id(expected)?;
        let expected = PreviousValue::MustExistAndMatch(Target::Object(from));
        self.edit(branch, expected, to).map(Landed::from)
    }

    fn make(&self, branch: &str, at: &Rev) -> Result<Moved> {
        match self.edit(branch, PreviousValue::MustNotExist, at) {
            Ok(Moved::Moved) => Ok(Moved::Moved),
            // A branch present is reported with what it holds, however the
            // refusal came.
            other => match self.held(branch)? {
                Some(found) => Ok(Moved::Elsewhere(Some(found))),
                None => other,
            },
        }
    }

    fn remove(&self, branch: &str, _: &Holder, expected: &Rev) -> Result<Landed> {
        let from = self.id(expected)?;
        let change = Change::Delete {
            expected: PreviousValue::MustExistAndMatch(Target::Object(from)),
            log: RefLog::AndReference,
        };
        match self.transact(&full_name(branch), change) {
            Ok(Moved::Moved) => Ok(Landed::Moved),
            other => match self.held(branch)? {
                found if found.as_ref() != Some(expected) => Ok(Landed::Elsewhere(found)),
                _ => other.map(Landed::from),
            },
        }
    }

    fn spelling(&self) -> Result<Spelling> {
        spelling_of(self.repo().common_dir())
    }

    fn names(&self) -> Result<Vec<String>> {
        Ok(self.named_under("refs/heads/")?.into_iter().collect())
    }

    fn spelled(&self, branch: &str) -> Result<Option<String>> {
        self.spelled_under(branch, &["refs/heads/".to_string()])
    }

    fn set_aside(&self, branch: &str, to: &str, _: &Holder, expected: &Rev) -> Result<Landed> {
        let at = Target::Object(self.id(expected)?);
        let made = Change::Update {
            log: LogChange {
                mode: RefLog::AndReference,
                force_create_reflog: false,
                message: format!("sluice: move {branch} aside").into(),
            },
            expected: PreviousValue::MustNotExist,
            new: at.clone(),
        };
        let gone = Change::Delete {
            expected: PreviousValue::MustExistAndMatch(at),
            log: RefLog::AndReference,
        };
        let old = full_name(branch);
        let edits = vec![edit_of(&full_name(to), made)?, edit_of(&old, gone)?];
        match self.transact_together(&old, edits) {
            Ok(Moved::Moved) => Ok(Landed::Moved),
            other => match self.held(branch)? {
                found if found.as_ref() != Some(expected) => Ok(Landed::Elsewhere(found)),
                _ => match other {
                    Err(e) => Err(e),
                    Ok(_) => bail!("{to} is there already, so {branch} stays where it was"),
                },
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::scratch_repo::ScratchRepo;
    use sluice_seams::{HostCopy, Merges};

    /// Who moves a branch, which one in the host's own refs reads nothing of.
    fn by() -> Holder {
        Holder {
            client: "client-host".into(),
            host: "host".into(),
            take: 1,
        }
    }

    /// A repository whose `main` is a root commit, with `bolt/x` one
    /// commit on from it: the repository, `main` and `bolt/x`.
    fn two_branches(state: &Path, name: &str) -> (ScratchRepo, Rev, Rev) {
        let repo = ScratchRepo::new(state, name);
        let main = repo.commit(&[], &[("README", "scratch\n")]);
        let x = repo.commit(&[&main], &[("README", "scratch\n"), ("a", "1\n")]);
        repo.set_ref("refs/heads/main", &main);
        repo.set_ref("refs/heads/bolt/x", &x);
        (repo, main, x)
    }

    /// A branch moves aside whole: its new name is at its commit and its old
    /// one is free. One found elsewhere stays, and no new name is made.
    #[test]
    fn a_branch_moves_aside_whole_or_not_at_all() {
        crate::in_kit(|kit, _| {
            let (repo, main, x) = two_branches(kit.state(), "aside");
            let r = LocalRefs::open(repo.path()).unwrap();
            let stale = r.set_aside("bolt/x", "ended/bolt/x", &by(), &main);
            assert_eq!(stale.unwrap(), Landed::Elsewhere(Some(x.clone())));
            assert_eq!(r.held("ended/bolt/x").unwrap(), None);
            let moved = r.set_aside("bolt/x", "ended/bolt/x", &by(), &x);
            assert_eq!(moved.unwrap(), Landed::Moved);
            assert_eq!(r.held("bolt/x").unwrap(), None);
            assert_eq!(r.held("ended/bolt/x").unwrap(), Some(x));
        })
    }

    /// The branches are named as they are kept, loose, packed or both, one
    /// that holds no revision and one deep in folders among them, and never
    /// git's lock files. Whether one there is `branch` in another spelling is
    /// what the file system says, and none is where the name itself is there.
    #[test]
    fn a_branch_is_found_in_another_spelling_as_the_file_system_joins_them() {
        crate::in_kit(|kit, _| {
            let (repo, main, x) = two_branches(kit.state(), "spelled");
            let at = |name: &str| repo.git_dir().join("refs/heads").join(name);
            std::fs::write(at("broken"), "nothing\n").unwrap();
            std::fs::write(at("main.lock"), "").unwrap();
            std::fs::write(
                repo.git_dir().join("packed-refs"),
                format!(
                    "# pack-refs with: peeled fully-peeled sorted \n{main} refs/heads/a/b/c\n\
                     {x} refs/heads/bolt/x\n{main} refs/tags/v1\n^{x}\n"
                ),
            )
            .unwrap();
            let r = LocalRefs::open(repo.path()).unwrap();
            assert_eq!(r.names().unwrap(), ["a/b/c", "bolt/x", "broken", "main"]);
            let joined = at("MAIN").exists();
            assert_eq!(r.spelling().unwrap() == Spelling::Letters, joined);
            let there = |name: &str| joined.then(|| name.to_string());
            assert_eq!(r.spelled("Main").unwrap(), there("main"));
            assert_eq!(r.spelled("A/b/C").unwrap(), there("a/b/c"));
            assert_eq!(r.spelled("main").unwrap(), None);
            assert_eq!(r.spelled("other").unwrap(), None);
        })
    }

    /// A branch in `packed-refs` alone is read from the file of its name in
    /// other letters, once there is one, exactly where names are joined: so a
    /// write of that file is a move of the branch.
    #[test]
    fn a_packed_branch_is_read_from_a_file_of_its_name_in_other_letters() {
        crate::in_kit(|kit, _| {
            let (repo, main, x) = two_branches(kit.state(), "packed-letters");
            let packed = format!("{main} refs/heads/main\n");
            std::fs::write(repo.git_dir().join("packed-refs"), packed).unwrap();
            std::fs::remove_file(repo.git_dir().join("refs/heads/main")).unwrap();
            let r = LocalRefs::open(repo.path()).unwrap();
            assert_eq!(r.held("main").unwrap(), Some(main.clone()));
            repo.set_ref("refs/heads/Main", &x);
            let read = match r.spelling().unwrap() {
                Spelling::Letters => x,
                Spelling::Forms | Spelling::Exact => main,
            };
            assert_eq!(r.held("main").unwrap(), Some(read));
        })
    }

    /// Where the refs are in git's reftable, each name is exact on every disk:
    /// `refs/heads` is a file there, and nothing is listed of it.
    #[test]
    fn a_repository_whose_refs_are_no_files_joins_no_names() {
        crate::in_kit(|kit, _| {
            let (repo, _, _) = two_branches(kit.state(), "reftable");
            let r = LocalRefs::open(repo.path()).unwrap();
            let heads = repo.git_dir().join("refs/heads");
            std::fs::remove_dir_all(&heads).unwrap();
            std::fs::write(&heads, "this repository uses the reftable format\n").unwrap();
            assert_eq!(r.spelling().unwrap(), Spelling::Exact);
            assert_eq!(r.spelled("Main").unwrap(), None);
        })
    }

    /// An existing, a missing and a packed branch are read.
    #[test]
    fn read_existing_missing_and_packed() {
        crate::in_kit(|kit, _| {
            let (repo, _, x) = two_branches(kit.state(), "read");
            let r = LocalRefs::open(repo.path()).unwrap();
            assert_eq!(r.held("bolt/x").unwrap(), Some(x.clone()));
            assert_eq!(r.held("bolt/none").unwrap(), None);
            std::fs::remove_file(repo.git_dir().join("refs/heads/bolt/x")).unwrap();
            std::fs::write(
                repo.git_dir().join("packed-refs"),
                format!("# pack-refs with: peeled fully-peeled sorted \n{x} refs/heads/bolt/x\n"),
            )
            .unwrap();
            assert_eq!(
                LocalRefs::open(repo.path())
                    .unwrap()
                    .held("bolt/x")
                    .unwrap(),
                Some(x)
            );
        })
    }

    /// A repository is named by the `origin` it configures, its owner and
    /// name and nothing else of the URL, read with no fetch; with no origin,
    /// by its folder.
    #[test]
    fn a_repository_is_named_by_the_origin_it_configures() {
        crate::in_kit(|kit, _| {
            let repo = ScratchRepo::new(kit.state(), "app");
            let folder = repo
                .path()
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .to_string();
            assert_eq!(
                LocalRefs::open(repo.path())
                    .unwrap()
                    .repository_name()
                    .unwrap(),
                folder
            );
            repo.config(
                "[remote \"origin\"]\n\turl = https://user:token@git.example/acme/app.git\n",
            );
            assert_eq!(
                LocalRefs::open(repo.path())
                    .unwrap()
                    .repository_name()
                    .unwrap(),
                "acme/app"
            );
            assert!(!repo.git_dir().join("FETCH_HEAD").exists());
        })
    }

    /// A branch in this host's refs is its own copy, and a levelling of it
    /// is refused, moving nothing.
    #[test]
    fn a_branch_in_this_hosts_refs_has_no_copy_apart() {
        crate::in_kit(|kit, _| {
            let (repo, main, x) = two_branches(kit.state(), "itself");
            let r = LocalRefs::open(repo.path()).unwrap();
            assert_eq!(r.copy("bolt/x").unwrap(), HostCopy::Itself);
            assert!(r.level("bolt/x", Some(&x), &main).is_err());
            assert_eq!(r.held("bolt/x").unwrap(), Some(x));
        })
    }

    /// A branch moves from the expected revision, with sluice's reflog line;
    /// one from a stale revision is found elsewhere, reported, and left
    /// where it is; a lock git holds is an error, tried again by a later
    /// step; a deleted branch is reported
    /// (`a-branch-moves-only-from-the-revision-it-expects`).
    #[test]
    fn move_to_from_expected_only() {
        crate::in_kit(|kit, _| {
            let (repo, _, old) = two_branches(kit.state(), "move");
            let new = repo.commit(&[&old], &[("b", "2\n")]);
            let r = LocalRefs::open(repo.path()).unwrap();
            assert_eq!(
                r.move_to("bolt/x", &by(), &old, &new).unwrap(),
                Landed::Moved
            );
            assert_eq!(r.held("bolt/x").unwrap(), Some(new.clone()));
            let log =
                std::fs::read_to_string(repo.git_dir().join("logs/refs/heads/bolt/x")).unwrap();
            assert!(log.contains("sluice: land on bolt/x"), "{log}");
            assert_eq!(
                r.move_to("bolt/x", &by(), &old, &old).unwrap(),
                Landed::Elsewhere(Some(new.clone()))
            );
            assert_eq!(r.held("bolt/x").unwrap(), Some(new.clone()));
            let lock = repo.git_dir().join("refs/heads/bolt/x.lock");
            std::fs::write(&lock, "").unwrap();
            assert!(r.move_to("bolt/x", &by(), &new, &old).is_err());
            std::fs::remove_file(&lock).unwrap();
            std::fs::remove_file(repo.git_dir().join("refs/heads/bolt/x")).unwrap();
            assert_eq!(
                r.move_to("bolt/x", &by(), &new, &old).unwrap(),
                Landed::Elsewhere(None)
            );
            assert_eq!(r.held("bolt/x").unwrap(), None);
        })
    }

    /// Two moves from one expected revision at once; exactly one succeeds
    /// (`a-branch-moves-only-from-the-revision-it-expects`).
    #[test]
    fn two_moves_from_one_revision_one_wins() {
        crate::in_kit(|kit, _| {
            let (repo, _, old) = two_branches(kit.state(), "race");
            let a = repo.commit(&[&old], &[("b", "2\n")]);
            let b = repo.commit(&[&old], &[("c", "3\n")]);
            let start = std::sync::Arc::new(std::sync::Barrier::new(2));
            let moves: Vec<_> = [a, b]
                .into_iter()
                .map(|to| {
                    let (dir, old, start) = (repo.path().to_path_buf(), old.clone(), start.clone());
                    std::thread::spawn(move || {
                        let r = LocalRefs::open(&dir).unwrap();
                        start.wait();
                        r.move_to("bolt/x", &by(), &old, &to)
                    })
                })
                .collect();
            let results: Vec<_> = moves.into_iter().map(|h| h.join().unwrap()).collect();
            let moved = results
                .iter()
                .filter(|r| matches!(r, Ok(Landed::Moved)))
                .count();
            assert_eq!(moved, 1, "{results:?}");
        })
    }

    /// As gix runs no hooks, a refusing reference-transaction hook, as the
    /// branch protection installs one, does not stop sluice's own move.
    #[test]
    fn a_refusing_hook_does_not_stop_move_to() {
        crate::in_kit(|kit, _| {
            let (repo, _, old) = two_branches(kit.state(), "hook");
            let new = repo.commit(&[&old], &[("b", "2\n")]);
            let hooks = repo.git_dir().join("hooks");
            std::fs::create_dir_all(&hooks).unwrap();
            let hook = hooks.join("reference-transaction");
            std::fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
            let r = LocalRefs::open(repo.path()).unwrap();
            assert_eq!(
                r.move_to("bolt/x", &by(), &old, &new).unwrap(),
                Landed::Moved
            );
        })
    }

    /// A file is read from the branch's revision, never from a worktree
    /// holding another version of it
    /// (`a-branchs-gate-is-read-from-its-current-revision`).
    #[test]
    fn read_file_reads_the_revision_not_the_worktree() {
        crate::in_kit(|kit, _| {
            let repo = ScratchRepo::new(kit.state(), "policy");
            let on_branch = repo.commit(&[], &[(".config/sluice.toml", "on the branch\n")]);
            repo.set_ref("refs/heads/bolt/x", &on_branch);
            std::fs::create_dir_all(repo.path().join(".config")).unwrap();
            std::fs::write(repo.path().join(".config/sluice.toml"), "in the worktree\n").unwrap();
            let r = LocalRefs::open(repo.path()).unwrap();
            assert_eq!(
                r.read_file(&on_branch, ".config/sluice.toml")
                    .unwrap()
                    .as_deref(),
                Some(&b"on the branch\n"[..])
            );
            assert_eq!(r.read_file(&on_branch, ".config/none.toml").unwrap(), None);
        })
    }

    /// Each file of the folder that was added, changed or removed, and none
    /// beside it; a tree without the folder has none.
    #[test]
    fn changed_in_names_the_files_of_the_folder_that_differ() {
        crate::in_kit(|kit, _| {
            let repo = ScratchRepo::new(kit.state(), "changed-in");
            let bare = repo.commit(&[], &[("a", "1")]);
            let old = [
                ("a", "1"),
                (".github/workflows/kept.yml", "1"),
                (".github/workflows/gone.yml", "1"),
                (".github/workflows/ci.yml", "1"),
            ];
            let new = [
                ("a", "2"),
                (".github/dependabot.yml", "1"),
                (".github/workflows/kept.yml", "1"),
                (".github/workflows/ci.yml", "2"),
                (".github/workflows/made.yml", "1"),
            ];
            let (old, new) = (repo.commit(&[], &old), repo.commit(&[], &new));
            let r = LocalRefs::open(repo.path()).unwrap();
            let changed = |from, to| r.changed_in(from, to, sluice_seams::WORKFLOWS).unwrap();
            assert_eq!(
                changed(&old, &new),
                ["ci.yml", "gone.yml", "made.yml"].map(|f| format!(".github/workflows/{f}"))
            );
            assert_eq!(changed(&bare, &old).len(), 3);
            assert!(changed(&new, &new).is_empty());
        })
    }

    /// A landing found under a branch moved again since is in its history; a
    /// revision this host lacks, or one that is no commit, is in nothing
    /// read here.
    #[test]
    fn contains_answers_ancestry() {
        crate::in_kit(|kit, _| {
            let (repo, main, a) = two_branches(kit.state(), "contains");
            let b = repo.commit(&[&a], &[("b", "2\n")]);
            let other = repo.commit(&[&main], &[("c", "3\n")]);
            let r = LocalRefs::open(repo.path()).unwrap();
            assert!(r.contains(&b, &a).unwrap());
            assert!(r.contains(&b, &b).unwrap());
            assert!(!r.contains(&a, &b).unwrap());
            assert!(!r.contains(&b, &other).unwrap());
            // A merge holds what either of its parents holds.
            let merge = repo.commit(&[&other, &b], &[("m", "4\n")]);
            assert!(r.contains(&merge, &a).unwrap());
            assert!(!r.contains(&other, &a).unwrap());
            let unknown = Rev::new("0123456789abcdef0123456789abcdef01234567");
            assert!(!r.contains(&a, &unknown).unwrap());
            let blob = Rev::new(repo.repo.write_blob(b"1\n").unwrap().detach().to_string());
            assert!(!r.contains(&a, &blob).unwrap());
        })
    }

    /// A worktree's own changes are read from where its head left the
    /// branch: the revision two lines share, and nothing for two roots.
    #[test]
    fn a_merge_base_is_where_two_revisions_part() {
        crate::in_kit(|kit, _| {
            let (repo, root, a) = two_branches(kit.state(), "merge-base");
            let b = repo.commit(&[&root], &[("b", "2\n")]);
            let c = repo.commit(&[&a], &[("c", "3\n")]);
            let other = repo.commit(&[], &[("other", "4\n")]);
            let r = LocalRefs::open(repo.path()).unwrap();
            assert_eq!(r.merge_base(&a, &b).unwrap(), Some(root.clone()));
            assert_eq!(r.merge_base(&c, &b).unwrap(), Some(root));
            assert_eq!(r.merge_base(&c, &a).unwrap(), Some(a.clone()));
            assert_eq!(r.merge_base(&a, &other).unwrap(), None);
        })
    }

    /// The default branch, read with no process, is the branch the common
    /// directory's HEAD names, and none while that HEAD is detached; the
    /// branches are every branch, packed or loose.
    #[test]
    fn the_default_branch_and_the_branches_are_read_as_git_names_them() {
        crate::in_kit(|kit, _| {
            let (repo, main, x) = two_branches(kit.state(), "named");
            repo.set_ref("refs/heads/unit/y", &x);
            let r = LocalRefs::open(repo.path()).unwrap();
            std::fs::write(repo.git_dir().join("HEAD"), format!("{main}\n")).unwrap();
            assert_eq!(r.default_branch().unwrap(), None);
            std::fs::write(repo.git_dir().join("HEAD"), "ref: refs/heads/main\n").unwrap();
            assert_eq!(r.default_branch().unwrap().as_deref(), Some("main"));
            std::fs::remove_file(repo.git_dir().join("refs/heads/unit/y")).unwrap();
            std::fs::write(
                repo.git_dir().join("packed-refs"),
                format!("# pack-refs with: peeled fully-peeled sorted \n{x} refs/heads/unit/y\n"),
            )
            .unwrap();
            let mut read = r.branch_names().unwrap();
            read.sort();
            assert_eq!(read, ["bolt/x", "main", "unit/y"]);
        })
    }

    /// The remotes and a remote's fetch address are read with no process, as
    /// `git remote` and `git config --get remote.<name>.url` answer them, in
    /// order of name and with an `insteadOf` left unapplied; a remote the
    /// repository lacks has no address.
    #[test]
    fn the_remotes_and_their_addresses_read_as_git_answers_them() {
        crate::in_kit(|kit, _| {
            let repo = crate::scratch_repo::ScratchRepo::new(kit.state(), "remotes-read");
            repo.config(
                "[remote \"origin\"]\n\turl = /srv/origin.git\n\
                 [remote \"web\"]\n\turl = https://github.com/acme/widgets\n\
                 [remote \"forge\"]\n\turl = git@github.com:acme/widgets.git\n\
                 [url \"https://github.com/\"]\n\tinsteadOf = git@github.com:\n",
            );
            let local = LocalRefs::open(repo.path()).unwrap();
            assert_eq!(local.remotes().unwrap(), ["forge", "origin", "web"]);
            assert_eq!(
                local.remote_url("forge").unwrap(),
                "git@github.com:acme/widgets.git"
            );
            assert_eq!(
                local.remote_url("web").unwrap(),
                "https://github.com/acme/widgets"
            );
            assert_eq!(
                crate::profiles::pushed_refs::remote_url(repo.path(), "origin").unwrap(),
                "/srv/origin.git"
            );
            assert!(local.remote_url("nowhere").is_err());
        })
    }

    #[test]
    fn a_repository_is_named_by_its_origin_else_its_folder() {
        let common = Path::new("/src/app/.git");
        let named = [
            repository_named(Some("https://user:token@github.com/acme/app.git"), common),
            repository_named(Some("git@github.com:acme/app.git"), common),
            repository_named(Some("ssh://git@git.example:2222/acme/app/"), common),
            repository_named(None, common),
            repository_named(Some("/srv/git/app.git"), Path::new("/srv/q/app.git")),
        ];
        assert_eq!(named, ["acme/app", "acme/app", "acme/app", "app", "app"]);
        for name in &named {
            for part in ["user", "token", "github", "git.example"] {
                assert!(!name.contains(part), "{name} holds {part}");
            }
        }
    }

    /// `rev` as an object id.
    fn oid(rev: &Rev) -> ObjectId {
        ObjectId::from_hex(rev.as_str().as_bytes()).unwrap()
    }

    /// `git merge-tree`'s answer is its tree on exit 0, and on exit 1 each
    /// path in conflict once, in git's order, up to the empty field; an exit
    /// of its own, or an answer that begins with no tree, is an error and
    /// never a conflict.
    #[test]
    fn git_merge_trees_answer_is_a_tree_or_its_conflicts() {
        let tree = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
        let id = ObjectId::from_hex(tree.as_bytes()).unwrap();
        assert_eq!(
            merged(format!("{tree}\0").as_bytes(), Some(0)),
            Some(Merged::Clean(id))
        );
        let renamed = format!("{tree}\0old.txt\0new.txt\0old.txt\0other-name.txt\0\0");
        assert_eq!(
            merged(renamed.as_bytes(), Some(1)),
            Some(Merged::Conflict(vec![
                "old.txt".into(),
                "new.txt".into(),
                "other-name.txt".into()
            ]))
        );
        assert_eq!(
            merged(b"fatal: refusing to merge unrelated histories\n", Some(128)),
            None
        );
        assert_eq!(merged(format!("{tree}\0").as_bytes(), Some(128)), None);
        assert_eq!(merged(b"usage: git merge-tree\0a.txt\0", Some(1)), None);
        assert_eq!(merged(format!("{tree}\0").as_bytes(), None), None);
    }

    /// A candidate is one commit of both revisions over the merge's tree,
    /// written by sluice at the epoch, whatever identity the remote is
    /// pushed as, so one combination forms one commit whenever and by
    /// whichever binding it is formed
    /// (`a-candidate-is-its-head-merged-onto-its-revision`).
    #[test]
    fn a_candidate_is_one_commit_of_both_by_sluice_at_the_epoch() {
        crate::in_kit(|kit, _| {
            let (repo, main, x) = two_branches(kit.state(), "candidate");
            let head = repo.commit(&[&main], &[("README", "scratch\n"), ("b", "2\n")]);
            let tree = repo
                .repo
                .find_commit(oid(&head))
                .unwrap()
                .tree_id()
                .unwrap()
                .detach();
            let r = LocalRefs::open(repo.path()).unwrap();
            let c = r.candidate(tree, oid(&x), oid(&head)).unwrap();
            assert_eq!(r.candidate(tree, oid(&x), oid(&head)).unwrap(), c);
            // Another binding, whose landings are written as another author.
            let other = LocalRefs::open(repo.path()).unwrap();
            let author = Author {
                name: "a fake".into(),
                email: "fake@identity.invalid".into(),
            };
            let landing = LandingCommit {
                tree_of: head.clone(),
                parent: x.clone(),
                head: head.clone(),
                message: "Land #1\n".into(),
            };
            other.commit_as(&landing, &author).unwrap();
            assert_eq!(other.candidate(tree, oid(&x), oid(&head)).unwrap(), c);
            let commit = repo.repo.find_commit(oid(&c)).unwrap();
            let parents: Vec<ObjectId> = commit.parent_ids().map(gix::Id::detach).collect();
            assert_eq!(parents, [oid(&x), oid(&head)]);
            assert_eq!(commit.tree_id().unwrap().detach(), tree);
            for who in [commit.author().unwrap(), commit.committer().unwrap()] {
                assert_eq!(
                    (who.name.to_string(), who.email.to_string()),
                    ("sluice".to_string(), "sluice@localhost".to_string())
                );
                assert_eq!(who.time, "0 +0000");
            }
            assert_eq!(commit.message_raw().unwrap(), "sluice candidate\n");
        })
    }

    /// A landing of `head` on `onto` in `r`, whose message ends with the
    /// paragraph `trailers`.
    fn landing(r: &LocalRefs, onto: &Rev, head: &Rev, trailers: &str) -> Rev {
        let commit = LandingCommit {
            tree_of: head.clone(),
            parent: onto.clone(),
            head: head.clone(),
            message: format!("chore(land): a unit\n\n{trailers}"),
        };
        r.commit_as(&commit, &Author::sluice()).unwrap()
    }

    /// The highest submission of a branch is the highest that any landing on
    /// its line names, the newest or not, whatever commits that name none lie
    /// between them; a line whose commits name none has none, and a revision
    /// that this host lacks is an error.
    #[test]
    fn the_highest_submission_is_of_every_landing_on_the_line() {
        crate::in_kit(|kit, _| {
            let (repo, main, x) = two_branches(kit.state(), "highest");
            let r = LocalRefs::open(repo.path()).unwrap();
            assert_eq!(r.highest_submission(&[&main]).unwrap(), None);
            assert_eq!(r.highest_submission(&[&x]).unwrap(), None);
            let seven = landing(&r, &main, &x, "Sluice-Submission: 7\n");
            assert_eq!(r.highest_submission(&[&seven]).unwrap(), Some(7));
            let twelve = landing(&r, &seven, &x, "Sluice-Submission: 12\n");
            let plain = repo.commit(&[&twelve], &[("a", "2\n")]);
            let nine = landing(&r, &plain, &x, "Sluice-Submission: 9\n");
            let top = repo.commit(&[&nine], &[("a", "3\n")]);
            assert_eq!(r.highest_submission(&[&top]).unwrap(), Some(12));
            let missing = Rev::new("0123456789abcdef0123456789abcdef01234567");
            assert!(r.highest_submission(&[&missing]).is_err());
        })
    }

    /// A landing on another branch, which a landing brings in by its second
    /// parent, is none of this branch's: its number does not count.
    #[test]
    fn a_landing_on_a_merged_branch_names_no_submission_of_this_one() {
        crate::in_kit(|kit, _| {
            let (repo, main, x) = two_branches(kit.state(), "highest-merged");
            let r = LocalRefs::open(repo.path()).unwrap();
            let bolt = landing(&r, &x, &main, "Sluice-Submission: 90\n");
            assert_eq!(r.highest_submission(&[&bolt]).unwrap(), Some(90));
            let three = landing(&r, &main, &bolt, "Sluice-Submission: 3\n");
            assert_eq!(r.highest_submission(&[&three]).unwrap(), Some(3));
            let unnamed = landing(&r, &main, &bolt, "Reviewed-By: a person\n");
            assert_eq!(r.highest_submission(&[&unnamed]).unwrap(), None);
        })
    }

    /// A message's number is the highest of its trailers, which are its last
    /// paragraph alone; a message of one paragraph, a line that only holds
    /// the trailer's words and a value that is no number name none.
    #[test]
    fn a_landings_number_is_read_from_its_trailers_alone() {
        let several = "chore(land): a train\n\nSluice-Submission: 4\n\
                       Sluice-Submission: 11\nSluice-Submission: 5\n\
                       Sluice-Judged-At: 0123456\n";
        assert_eq!(submission_in(several), Some(11));
        assert_eq!(
            submission_in("Land\n\nSluice-Submission: 8\n\nSluice-Submission: 2\n\n"),
            Some(2)
        );
        for none in [
            "",
            "Land #7",
            "Sluice-Submission: 7",
            "Land\n\nSluice-Submission: 7\n\nSluice-From: agent (unit/u)\n",
            "Land\n\nNames Sluice-Submission: 7\n",
            "Land\n\nSluice-Submission: seven\n",
        ] {
            assert_eq!(submission_in(none), None, "{none:?}");
        }
    }

    /// A revision this host lacks is an error before anything is merged,
    /// never a conflict.
    #[test]
    fn a_revision_this_host_lacks_forms_nothing() {
        crate::in_kit(|kit, _| {
            let (repo, main, _) = two_branches(kit.state(), "form-missing");
            let r = LocalRefs::open(repo.path()).unwrap();
            let missing = Rev::new("0123456789abcdef0123456789abcdef01234567");
            assert!(r.form(&main, &missing).is_err());
            assert!(r.form(&missing, &main).is_err());
        })
    }

    /// A landing is one commit of the branch's revision and the head, over
    /// the tested candidate's tree, with its message whole; written by
    /// sluice, or as the author its caller gives, its author and its
    /// committer both (`a-landing-commit-holds-the-tested-tree`).
    #[test]
    fn a_landing_is_written_over_the_tested_tree_as_its_author() {
        crate::in_kit(|kit, _| {
            let (repo, main, onto) = two_branches(kit.state(), "landing");
            let head = repo.commit(&[&main], &[("README", "scratch\n"), ("b", "2\n")]);
            let tested = repo.commit(
                &[&onto, &head],
                &[("README", "scratch\n"), ("a", "1\n"), ("b", "2\n")],
            );
            let r = LocalRefs::open(repo.path()).unwrap();
            let landing = LandingCommit {
                tree_of: tested.clone(),
                parent: onto.clone(),
                head: head.clone(),
                message: "Land #12: unit/u\n\nSluice-Submission: 12\nSluice-From: agent (unit/u)\n"
                    .into(),
            };
            let author = Author {
                name: "a fake".into(),
                email: "fake@identity.invalid".into(),
            };
            let tree = |rev: &Rev| {
                repo.repo
                    .find_commit(oid(rev))
                    .unwrap()
                    .tree_id()
                    .unwrap()
                    .detach()
            };
            for (landed, by) in [
                (r.commit("bolt/x", &landing).unwrap(), Author::sluice()),
                (r.commit_as(&landing, &author).unwrap(), author.clone()),
            ] {
                let commit = repo.repo.find_commit(oid(&landed)).unwrap();
                let parents: Vec<ObjectId> = commit.parent_ids().map(gix::Id::detach).collect();
                assert_eq!(parents, [oid(&onto), oid(&head)], "{}", by.name);
                assert_eq!(tree(&landed), tree(&tested), "{}", by.name);
                for who in [commit.author().unwrap(), commit.committer().unwrap()] {
                    assert_eq!(
                        (who.name.to_string(), who.email.to_string()),
                        (by.name.clone(), by.email.clone())
                    );
                }
                assert_eq!(commit.message_raw().unwrap(), landing.message.as_str());
            }
        })
    }

    /// The files `git worktree add` writes for a worktree of the
    /// repository whose common directory is `common`, named `id`, at the
    /// folder `at`, its HEAD holding `head`.
    fn linked(common: &Path, id: &str, at: &Path, head: &str) {
        let admin = common.join("worktrees").join(id);
        std::fs::create_dir_all(&admin).unwrap();
        std::fs::create_dir_all(at).unwrap();
        std::fs::write(admin.join("HEAD"), format!("{head}\n")).unwrap();
        std::fs::write(admin.join("commondir"), "../..\n").unwrap();
        std::fs::write(
            admin.join("gitdir"),
            format!("{}\n", at.join(".git").display()),
        )
        .unwrap();
        std::fs::write(at.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
    }

    /// The common directory is the same, canonicalized, from the main
    /// worktree and from a linked one.
    #[test]
    fn the_common_dir_is_one_from_every_worktree() {
        crate::in_kit(|kit, _| {
            let (repo, _, x) = two_branches(kit.state(), "common");
            let at = repo.path().join("linked");
            linked(&repo.git_dir(), "linked", &at, x.as_str());
            let from_main = LocalRefs::open(repo.path()).unwrap().common_dir().unwrap();
            let from_linked = LocalRefs::open(&at).unwrap().common_dir().unwrap();
            assert_eq!(from_main, from_linked);
            assert_eq!(from_main, std::fs::canonicalize(repo.git_dir()).unwrap());
        })
    }

    /// In a bare repository with worktrees, the default branch is the bare
    /// repository's HEAD from every worktree, whatever each has checked out,
    /// and the branches are the repository's.
    #[test]
    fn a_bare_repositorys_default_branch_is_its_own_heads() {
        crate::in_kit(|kit, _| {
            let scratch = ScratchRepo::new(kit.state(), "bare-heads");
            let bare = scratch.path().join("bare.git");
            let held = gix::init_bare(&bare).unwrap();
            let tree = held
                .write_object(gix::objs::Tree::empty())
                .unwrap()
                .detach();
            let who = signature(&Author::sluice(), 0);
            let root = gix::objs::Commit {
                tree,
                parents: Default::default(),
                author: who.clone(),
                committer: who,
                encoding: None,
                message: "root".into(),
                extra_headers: vec![],
            };
            let root = held.write_object(&root).unwrap().detach().to_string();
            for branch in ["main", "bolt/x"] {
                let path = bare.join("refs/heads").join(branch);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, format!("{root}\n")).unwrap();
            }
            std::fs::write(bare.join("HEAD"), "ref: refs/heads/main\n").unwrap();
            let wt = scratch.path().join("bolt");
            linked(&bare, "bolt", &wt, "ref: refs/heads/bolt/x");
            let r = LocalRefs::open(&wt).unwrap();
            assert_eq!(r.default_branch().unwrap().as_deref(), Some("main"));
            let mut read = r.branch_names().unwrap();
            read.sort();
            assert_eq!(read, ["bolt/x", "main"]);
        })
    }

    /// Every loose object of `repo`.
    fn objects(repo: &ScratchRepo) -> Vec<std::path::PathBuf> {
        let mut all = Vec::new();
        for dir in std::fs::read_dir(repo.git_dir().join("objects"))
            .unwrap()
            .flatten()
        {
            if dir.file_name().len() == 2 {
                all.extend(
                    std::fs::read_dir(dir.path())
                        .unwrap()
                        .flatten()
                        .map(|e| e.path()),
                );
            }
        }
        all.sort();
        all
    }

    /// `contesting` runs `git log` over the repository's own commits as
    /// `merges` runs git, its paths read literally: of three commits on
    /// `main` past the head, two that change `src/lib.rs` and one that
    /// changes only `README.md`, git lists the two, newest first, and at
    /// most one the newer is named and the other counted. The child call
    /// is scripted as git answers it, as a unit test starts no process; the
    /// end-to-end set's `a_subscription_is_sent_each_places_new_finding`
    /// runs it.
    #[test]
    fn contesting_names_the_commits_that_change_the_paths() {
        crate::in_kit(|kit, _| {
            let repo = ScratchRepo::new(kit.state(), "contesting");
            fn files<'a>(lib: &'a str, readme: &'a str) -> [(&'a str, &'a str); 2] {
                [("src/lib.rs", lib), ("README.md", readme)]
            }
            let root = repo.commit(&[], &files("1\n", "a\n"));
            let head = repo.commit(&[&root], &files("2\n", "a\n"));
            let first = repo.commit(&[&root], &files("3\n", "a\n"));
            let readme = repo.commit(&[&first], &files("3\n", "b\n"));
            let second = repo.commit(&[&readme], &files("4\n", "b\n"));
            repo.set_ref("refs/heads/main", &second);
            let r = LocalRefs::open(repo.path())
                .unwrap()
                .running(crate::kit_programs(&kit));
            let git_dir = repo.git_dir().display().to_string();
            let lacked = format!("^{head}");
            kit.scripted().script(
                "git",
                &[
                    "--git-dir",
                    &git_dir,
                    "--literal-pathspecs",
                    "log",
                    "--format=%H%x00%s",
                    second.as_str(),
                    &lacked,
                    "--",
                    "src/lib.rs",
                ],
                weir_resident::kit::Answer::code(0)
                    .stdout(format!("{second}\0scratch\n{first}\0scratch\n")),
            );
            let paths = ["src/lib.rs".to_string()];
            assert_eq!(
                r.contesting(&second, &head, &paths, 1).unwrap(),
                (
                    vec![sluice_seams::ContestingCommit {
                        revision: second.clone(),
                        subject: "scratch".into(),
                    }],
                    1
                )
            );
            assert_eq!(
                r.contesting(&second, &head, &[], 1).unwrap(),
                (Vec::new(), 0),
                "no path, no call"
            );
        })
    }

    /// `lacked` lists the commits of a head's history that a revision's
    /// lacks, as `git rev-list <head> ^<onto>` does, across a merge whose
    /// second parent the revision holds.
    #[test]
    fn lacked_lists_the_commits_the_revision_does_not_hold() {
        crate::in_kit(|kit, _| {
            let repo = ScratchRepo::new(kit.state(), "lacked");
            let root = repo.commit(&[], &[("a", "1")]);
            let own = repo.commit(&[&root], &[("a", "1"), ("x", "1")]);
            let moved = repo.commit(&[&root], &[("a", "2")]);
            let both = [("a", "2"), ("x", "1")];
            let landed = repo.commit(&[&moved, &own], &both);
            let take = repo.commit(&[&own, &moved], &both);
            repo.set_ref("refs/heads/main", &landed);
            let r = LocalRefs::open(repo.path()).unwrap();
            assert_eq!(
                r.lacked(&landed, &take).unwrap(),
                std::slice::from_ref(&take)
            );
            assert_eq!(r.lacked(&landed, &own).unwrap(), []);
            let mut lacked = r.lacked(&moved, &take).unwrap();
            lacked.sort();
            let mut both = vec![own, take];
            both.sort();
            assert_eq!(lacked, both);
        })
    }

    /// `a-call-that-can-wait-never-holds-a-queue@86cf773b3995`: a merge that
    /// hangs is ended after five minutes, and fails with git's own command,
    /// so its branch goes on.
    #[test]
    fn a_merge_that_hangs_is_ended_at_its_limit() {
        use weir_resident::children::{Call, Ended, Halt, Run, Stopped};
        /// A git that never ends: its limit ends it.
        struct Hangs(Mutex<Vec<std::time::Duration>>);
        impl Run for Hangs {
            fn output(&self, call: Call, _: &Halt) -> std::io::Result<Ended> {
                self.0.lock().unwrap().push(call.limit());
                Ok(Ended {
                    status: None,
                    stopped: Some(Stopped::AtLimit),
                    stdout: Vec::new(),
                    stderr: Vec::new(),
                    stdout_cut: false,
                    stderr_cut: false,
                })
            }
        }
        crate::in_kit(|kit, _| {
            let (repo, main, x) = two_branches(kit.state(), "hangs");
            let hangs = std::sync::Arc::new(Hangs(Mutex::default()));
            let r = LocalRefs::open(repo.path())
                .unwrap()
                .running(crate::programs::Programs::new(
                    hangs.clone(),
                    None,
                    crate::runs::fake::Unscripted::given(),
                ));
            let said = format!("{:#}", r.form(&main, &x).unwrap_err());
            assert!(
                said.contains("merge-tree") && said.contains("AtLimit"),
                "{said}"
            );
            let five = std::time::Duration::from_secs(300);
            assert_eq!(*hangs.0.lock().unwrap(), [five]);
        })
    }

    /// conflict-check's "The check merges the head onto the branch as
    /// fetched and changes nothing else": `merges` gives the paths `git
    /// merge-tree --write-tree` contests, as `form` runs it, or that the
    /// head merges; it writes no commit and moves no ref, where `form` of
    /// the same merge writes its combination. The fake gives the same from
    /// its own trees, and counts no form.
    #[test]
    fn a_merge_check_gives_the_paths_and_writes_no_commit() {
        crate::in_kit(|kit, _| {
            let (repo, main, x) = two_branches(kit.state(), "merges");
            let scripted = kit.scripted();
            let r = LocalRefs::open(repo.path())
                .unwrap()
                .running(crate::kit_programs(&kit));
            let git_dir = repo.git_dir().display().to_string();
            let empty = "4b825dc642cb6eb9a060e54bf8d69288fbad2493";
            let merge_tree = |onto: &Rev, head: &Rev, answer| {
                scripted.script(
                    "git",
                    &[
                        "--git-dir",
                        &git_dir,
                        "merge-tree",
                        "--write-tree",
                        "-z",
                        "--name-only",
                        "--no-messages",
                        onto.as_str(),
                        head.as_str(),
                    ],
                    answer,
                )
            };
            use weir_resident::kit::Answer;
            merge_tree(
                &main,
                &x,
                Answer::code(1).stdout(format!("{empty}\0src/lib.rs\0src/lib.rs\0\0")),
            );
            let own = r.tree_of(&x).unwrap();
            merge_tree(&x, &main, Answer::code(0).stdout(format!("{empty}\0")));
            merge_tree(&x, &x, Answer::code(0).stdout(format!("{own}\0")));
            let refs = || r.refs_under("refs/").unwrap();
            let (before, written) = (refs(), objects(&repo));
            assert_eq!(
                r.merges(&main, &x).unwrap(),
                Merges::Conflict {
                    paths: vec!["src/lib.rs".into()]
                }
            );
            assert_eq!(
                r.merges(&x, &main).unwrap(),
                Merges::Clean { changes: true }
            );
            assert_eq!(
                r.merges(&x, &x).unwrap(),
                Merges::Clean { changes: false },
                "the merge's tree is the one merged onto"
            );
            assert_eq!((refs(), objects(&repo)), (before.clone(), written.clone()));
            assert!(matches!(r.form(&x, &main).unwrap(), Formed::Revision(_)));
            assert_eq!(
                objects(&repo).len(),
                written.len() + 1,
                "form's combination"
            );

            let f = sluice_fakes::Fakes::new();
            let tip = f.world.init("main", &[("src/lib.rs", "1")]);
            let ours = f.world.work(&tip, &[("src/lib.rs", Some("2"))]);
            let theirs = f.world.work(&tip, &[("src/lib.rs", Some("3"))]);
            let apart = f.world.work(&tip, &[("other", Some("1"))]);
            let forms = f.world.forms();
            assert_eq!(
                f.branch.merges(&ours, &theirs).unwrap(),
                Merges::Conflict {
                    paths: vec!["src/lib.rs".into()]
                }
            );
            assert_eq!(
                f.branch.merges(&ours, &apart).unwrap(),
                Merges::Clean { changes: true }
            );
            assert_eq!(
                f.branch.merges(&ours, &tip).unwrap(),
                Merges::Clean { changes: false }
            );
            assert_eq!(f.world.forms(), forms, "no form counted");
        })
    }
}
