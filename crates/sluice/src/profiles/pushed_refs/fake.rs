//! A unit test's way to a remote ([`Transport`]): the remote is a
//! repository on the disk at the address the host's configuration names,
//! built in the test's own process with gix, and each call moves refs
//! and objects between it and the host's repository with gix, so no git
//! runs (`logic-is-tested-as-units-and-few-tests-run-the-binary@aaa03cb1719c`).
//! Each call answers as git answers it, its exit, its porcelain lines and
//! its words, as the end-to-end set's contract test of the way checks
//! against real git: a fetch of a ref the remote lacks fetches nothing
//! and says `couldn't find remote ref`; one of a commit by its id brings
//! the commit where the remote holds it, and otherwise fetches nothing
//! and says `not our ref`, as upload-pack does; a push whose lease the remote's
//! ref does not hold is `[rejected] (stale info)`; one the remote's hook
//! declines is `[remote rejected]`, with the hook's words; a push of several
//! refs together moves each or none, and says `atomic` of a ref refused for
//! another's sake; a remote whose
//! address holds no repository `does not appear to be a git repository`.
//! Every fetch refspec is taken as forced, as each of sluice's is. A test
//! may serve a repository at an address of its own, such as
//! `https://github.com/o/a`, and have the remote refuse every read of it
//! with words of its own.
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::process::ExitStatusExt as _;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Output};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Result};
use gix::ObjectId;
use sluice_seams::Rev;

use super::{Call, PushedRefs, Reach, Reached, Transport, Tried};
use crate::profiles::lead_ref::Step;
use crate::profiles::local_refs::LocalRefs;
use crate::profiles::repository_address::{Settings, SshHost, Way};
use crate::scratch_repo::ScratchRepo;
use crate::Locked as _;

/// The fake way to every remote of a test.
#[derive(Default)]
pub(crate) struct Remotes {
    /// Each call made, its command line after `git` as git would run it.
    calls: Mutex<Vec<Vec<String>>>,
    /// The refs a remote's hook declines, by the remote's path, with what
    /// the hook says.
    declines: Mutex<BTreeMap<(PathBuf, String), String>>,
    /// The repository served at each address a test names.
    served: Mutex<BTreeMap<String, PathBuf>>,
    /// The words the remote at each address a test names refuses every
    /// read with.
    refusing: Mutex<BTreeMap<String, String>>,
    /// The address each call reached, beside its command line.
    reached: Mutex<Vec<String>>,
    /// What ssh says of each host that a test names: the host and port, or
    /// that it cannot say.
    hosts: Mutex<BTreeMap<String, Option<(String, u16)>>>,
    /// The next push of one ref gets no answer, and whether the remote took
    /// it.
    unanswered: Mutex<Option<bool>>,
}

/// git's settings of the repository at `git_dir`, read with gix, so no git
/// runs: the end-to-end set checks the real way against git.
pub(crate) fn settings(git_dir: &Path) -> Result<Settings> {
    let repo = gix::open(git_dir).map_err(|e| anyhow!("opening {}: {e}", git_dir.display()))?;
    let config = repo.config_snapshot();
    let mut settings = Settings::default();
    for section in config.plumbing().sections() {
        let header = section.header();
        let path = section.meta().path.as_ref();
        let from = path.map_or(String::new(), |path| format!("file:{}", path.display()));
        let mut read = BTreeSet::new();
        for name in section.value_names() {
            if !read.insert(name.to_string().to_lowercase()) {
                continue;
            }
            let key = match header.subsection_name() {
                Some(subsection) => format!("{}.{subsection}.{name}", header.name()),
                None => format!("{}.{name}", header.name()),
            };
            for value in section.values(&name) {
                settings.add(&key, &value.to_string(), &from);
            }
        }
    }
    Ok(settings)
}

/// What ssh prints for `host` where its settings say nothing of it.
pub(crate) fn plain(host: &SshHost) -> String {
    let port = host
        .arguments()
        .windows(2)
        .find_map(|two| (two[0] == "-p").then(|| two[1].clone()));
    let port = port.unwrap_or_else(|| "22".into());
    format!("user git\nhostname {}\nport {port}\n", host.host)
}

impl Remotes {
    pub fn new() -> std::sync::Arc<Remotes> {
        std::sync::Arc::default()
    }

    /// Each call made so far, its command line after `git`.
    pub fn calls(&self) -> Vec<Vec<String>> {
        self.calls.locked().clone()
    }

    /// How many calls so far began with `verb`: `fetch`, `push` or
    /// `ls-remote`.
    pub fn made(&self, verb: &str) -> usize {
        self.calls
            .locked()
            .iter()
            .filter(|l| l.first().map(String::as_str) == Some(verb))
            .count()
    }

    /// The repository at `path` served at `address` from now on, as at a
    /// forge's address.
    pub fn serve(&self, address: &str, path: &Path) {
        self.served
            .locked()
            .insert(address.into(), path.to_path_buf());
    }

    /// The remote at `address` refuses every fetch and listing from now
    /// on, git saying `words`.
    pub fn refuse(&self, address: &str, words: &str) {
        self.refusing.locked().insert(address.into(), words.into());
    }

    /// ssh says that `alias` is `host` at `port` from now on.
    pub fn alias(&self, alias: &str, host: &str, port: u16) {
        let said = Some((host.to_string(), port));
        self.hosts.locked().insert(alias.into(), said);
    }

    /// ssh cannot say which host `alias` is from now on.
    pub fn no_ssh(&self, alias: &str) {
        self.hosts.locked().insert(alias.into(), None);
    }

    /// The address that the last call reached.
    pub fn last_reached(&self) -> String {
        self.reached.locked().last().cloned().unwrap_or_default()
    }

    /// How many calls so far to `address` began with `verb`.
    pub fn made_to(&self, address: &str, verb: &str) -> usize {
        let calls = self.calls.locked();
        self.reached
            .locked()
            .iter()
            .zip(calls.iter())
            .filter(|(at, l)| *at == address && l.first().map(String::as_str) == Some(verb))
            .count()
    }

    /// The next push of one ref is sent and its answer is lost; the remote
    /// took it where `taken`.
    pub fn lose_next_answer(&self, taken: bool) {
        *self.unanswered.locked() = Some(taken);
    }

    /// The remote at `remote` declines every push to `name` from now on,
    /// its hook saying `words`.
    pub fn decline(&self, remote: &Path, name: &str, words: &str) {
        self.declines
            .locked()
            .insert((remote.to_path_buf(), name.into()), words.into());
    }
}

impl Transport for Remotes {
    fn call(&self, reach: &Reach<'_>, call: &Call<'_>) -> Result<Tried> {
        let local = LocalRefs::open(reach.git_dir)?;
        let url = reach.way.url().to_string();
        {
            let mut calls = self.calls.locked();
            calls.push(call.line(reach.remote));
            self.reached.locked().push(url.clone());
        }
        let path = match self.served.locked().get(&url) {
            Some(path) => path.clone(),
            None => PathBuf::from(url.strip_prefix("file://").unwrap_or(&url)),
        };
        let refused = match call {
            Call::Push { .. } | Call::Together { .. } => None,
            _ => self.refusing.locked().get(&url).cloned(),
        };
        let out = match (refused, LocalRefs::open(&path)) {
            (Some(words), _) => exited(128, "", &words),
            (None, Err(_)) => not_there(&url),
            (None, Ok(remote)) => match call {
                Call::Fetch { refspecs, prune } => fetch(&local, &remote, refspecs, *prune)?,
                Call::Push { refspec, lease } => {
                    let declined = self.declines.locked().iter().find_map(|((at, name), w)| {
                        (*at == path && refspec.ends_with(&format!(":{name}"))).then(|| w.clone())
                    });
                    let lost = self.unanswered.locked().take();
                    if lost != Some(false) {
                        let answer = push(&local, &remote, &url, refspec, *lease, declined)?;
                        match lost {
                            None => answer,
                            Some(_) => cut(),
                        }
                    } else {
                        cut()
                    }
                }
                Call::Together { steps } => {
                    let declines = self.declines.locked();
                    let declined = |name: &str| declines.get(&(path.clone(), name.into())).cloned();
                    push_together(&local, &remote, &url, steps, &declined)?
                }
                Call::List { patterns } => list(&remote, patterns)?,
                Call::Head => head(&remote)?,
            },
        };
        Ok(Tried {
            out,
            stopped: false,
            asked: reach.speaker.is_some(),
        })
    }

    /// No credential of the fake's is in an address that settings rewrote.
    fn reached(&self, _: &Path, url: &str) -> Reached {
        Reached {
            url: url.into(),
            header: false,
        }
    }

    fn settings(&self, git_dir: &Path) -> Result<Settings> {
        settings(git_dir)
    }

    fn ssh(&self, _: &Settings, host: &SshHost) -> Result<String> {
        match self.hosts.locked().get(&host.host) {
            Some(Some((is, port))) => Ok(format!("user git\nhostname {is}\nport {port}\n")),
            Some(None) => Err(anyhow!("ssh is not there")),
            None => Ok(plain(host)),
        }
    }
}

/// `git ls-remote --symref`'s answer for the remote's HEAD: the branch it
/// names and its revision, nothing where it names none that holds one.
fn head(remote: &LocalRefs) -> Result<Output> {
    let Some(branch) = remote.default_branch()? else {
        return Ok(exited(0, "", ""));
    };
    let name = format!("refs/heads/{branch}");
    Ok(match remote.read_ref(&name)? {
        Some(at) => exited(0, &format!("ref: {name}\tHEAD\n{at}\tHEAD\n"), ""),
        None => exited(0, "", ""),
    })
}

/// What git prints for a remote whose address holds no repository.
fn not_there(url: &str) -> Output {
    exited(
        128,
        "",
        &format!(
            "fatal: '{url}' does not appear to be a git repository\n\
             fatal: Could not read from remote repository.\n\n\
             Please make sure you have the correct access rights\n\
             and the repository exists.\n"
        ),
    )
}

/// What git prints where the connection is cut once a push was sent.
fn cut() -> Output {
    exited(
        128,
        "",
        "error: RPC failed; HTTP 502 curl 22 The requested URL returned error: 502\n",
    )
}

fn exited(code: i32, stdout: &str, stderr: &str) -> Output {
    Output {
        status: ExitStatus::from_raw(code << 8),
        stdout: stdout.as_bytes().to_vec(),
        stderr: stderr.as_bytes().to_vec(),
    }
}

/// Every ref of `repo`, by its whole name.
fn refs(repo: &LocalRefs) -> Result<BTreeMap<String, Rev>> {
    Ok(repo
        .refs_under("refs/")?
        .into_iter()
        .map(|(rest, rev)| (format!("refs/{rest}"), rev))
        .collect())
}

/// A fetch of `refspecs` from `remote` into `local`, each forced: nothing
/// at all where an exact source is not on the remote.
fn fetch(local: &LocalRefs, remote: &LocalRefs, refspecs: &[&str], prune: bool) -> Result<Output> {
    let theirs = refs(remote)?;
    let mut set: Vec<(String, Rev)> = Vec::new();
    let mut gone: Vec<String> = Vec::new();
    for spec in refspecs {
        let spec = spec.trim_start_matches('+');
        let (src, dst) = spec
            .split_once(':')
            .ok_or_else(|| anyhow!("the fake fetches only <src>:<dst>, not {spec}"))?;
        match (src.strip_suffix('*'), dst.strip_suffix('*')) {
            (Some(from), Some(to)) => {
                let found: BTreeMap<&str, &Rev> = theirs
                    .iter()
                    .filter_map(|(name, rev)| name.strip_prefix(from).map(|rest| (rest, rev)))
                    .collect();
                for (rest, rev) in &found {
                    set.push((format!("{to}{rest}"), (*rev).clone()));
                }
                if prune {
                    for (rest, _) in local.refs_under(to)? {
                        if !found.contains_key(rest.as_str()) {
                            gone.push(format!("{to}{rest}"));
                        }
                    }
                }
            }
            (None, None) => match (theirs.get(src), commit_id(src)) {
                (Some(rev), _) => set.push((dst.into(), rev.clone())),
                (None, Some(oid)) if open(remote)?.has_object(oid) => {
                    set.push((dst.into(), Rev::new(src)))
                }
                (None, Some(_)) => {
                    return Ok(exited(
                        128,
                        "",
                        &format!("fatal: remote error: upload-pack: not our ref {src}\n"),
                    ))
                }
                (None, None) => {
                    return Ok(exited(
                        128,
                        "",
                        &format!("fatal: couldn't find remote ref {src}\n"),
                    ))
                }
            },
            _ => anyhow::bail!("the fake fetches a pattern only into a pattern: {spec}"),
        }
    }
    let (from, to) = (open(remote)?, open(local)?);
    for (name, rev) in &set {
        copy(&from, &to, id(rev)?)?;
        local.write_ref(name, rev)?;
    }
    for name in gone {
        local.delete_ref(&name)?;
    }
    Ok(exited(0, "", ""))
}

/// A push of `refspec` from `local` to `remote`, at `url`, leased as
/// `lease` says, declined by the remote's hook with `declined`'s words.
fn push(
    local: &LocalRefs,
    remote: &LocalRefs,
    url: &str,
    refspec: &str,
    lease: Option<(&str, &str)>,
    declined: Option<String>,
) -> Result<Output> {
    let force = refspec.starts_with('+');
    let spec = refspec.trim_start_matches('+');
    let (src, dst) = spec
        .split_once(':')
        .ok_or_else(|| anyhow!("the fake pushes only <src>:<dst>, not {refspec}"))?;
    let line =
        |flag: &str, summary: &str| format!("To {url}\n{flag}\t{src}:{dst}\t{summary}\nDone\n");
    let failed = format!("error: failed to push some refs to '{url}'\n");
    let current = remote.read_ref(dst)?;
    if let Some((name, expected)) = lease {
        let held = remote.read_ref(name)?;
        if held.as_ref().map_or("", Rev::as_str) != expected {
            return Ok(exited(1, &line("!", "[rejected] (stale info)"), &failed));
        }
    }
    if let Some(words) = declined {
        return Ok(exited(
            1,
            &line("!", "[remote rejected] (pre-receive hook declined)"),
            &format!("remote: {words}\n{failed}"),
        ));
    }
    if src.is_empty() {
        let warned = match current {
            Some(_) => {
                remote.delete_ref(dst)?;
                ""
            }
            None => "remote: warning: deleting a non-existent ref\n",
        };
        return Ok(exited(0, &line("-", "[deleted]"), warned));
    }
    let new = Rev::new(src);
    if current.as_ref() == Some(&new) {
        return Ok(exited(0, &line("=", "[up to date]"), ""));
    }
    let (from, to) = (open(local)?, open(remote)?);
    if let (Some(old), false, None) = (&current, force, lease) {
        if !from.has_object(id(old)?) {
            return Ok(exited(1, &line("!", "[rejected] (fetch first)"), &failed));
        }
        if !descends(&from, id(&new)?, id(old)?)? {
            return Ok(exited(
                1,
                &line("!", "[rejected] (non-fast-forward)"),
                &failed,
            ));
        }
    }
    copy(&from, &to, id(&new)?)?;
    remote.write_ref(dst, &new)?;
    let summary = match &current {
        None => "[new reference]".to_string(),
        Some(old) => format!("{}..{}", old.short(), new.short()),
    };
    Ok(exited(
        0,
        &line(if current.is_none() { "*" } else { " " }, &summary),
        "",
    ))
}

/// A push of `steps` together from `local` to `remote`, at `url`: each is
/// made where every lease holds and the remote's hook declines none, as
/// `declined` says of a ref's name, and otherwise none is.
fn push_together(
    local: &LocalRefs,
    remote: &LocalRefs,
    url: &str,
    steps: &[Step],
    declined: &dyn Fn(&str) -> Option<String>,
) -> Result<Output> {
    let text = |rev: &Option<Rev>| rev.as_ref().map_or(String::new(), Rev::to_string);
    let refused = |why: &dyn Fn(&Step) -> &'static str, words: &str| {
        let lines: String = steps
            .iter()
            .map(|s| format!("!\t{}:{}\t{}\n", text(&s.to), s.name, why(s)))
            .collect();
        exited(
            1,
            &format!("To {url}\n{lines}Done\n"),
            &format!("{words}error: failed to push some refs to '{url}'\n"),
        )
    };
    let mut stale = BTreeSet::new();
    for s in steps {
        if remote.read_ref(&s.name)? != s.from {
            stale.insert(s.name.clone());
        }
    }
    if !stale.is_empty() {
        return Ok(refused(
            &|s| match stale.contains(&s.name) {
                true => "[rejected] (stale info)",
                false => "[rejected] (atomic push failed)",
            },
            "",
        ));
    }
    if let Some(words) = steps.iter().find_map(|s| declined(&s.name)) {
        return Ok(refused(
            &|s| match declined(&s.name) {
                Some(_) => "[remote rejected] (pre-receive hook declined)",
                None => "[remote rejected] (atomic push failure)",
            },
            &format!("remote: {words}\n"),
        ));
    }
    let (from, to) = (open(local)?, open(remote)?);
    let mut lines = String::new();
    for s in steps {
        let (flag, summary) = match &s.to {
            Some(new) => {
                copy(&from, &to, id(new)?)?;
                remote.write_ref(&s.name, new)?;
                match &s.from {
                    None => ("*", "[new reference]".to_string()),
                    Some(old) => (" ", format!("{}..{}", old.short(), new.short())),
                }
            }
            None => {
                remote.delete_ref(&s.name)?;
                ("-", "[deleted]".to_string())
            }
        };
        lines.push_str(&format!("{flag}\t{}:{}\t{summary}\n", text(&s.to), s.name));
    }
    Ok(exited(0, &format!("To {url}\n{lines}Done\n"), ""))
}

/// `ls-remote --refs` of `patterns` on `remote`: each ref a pattern
/// matches whole, by name.
fn list(remote: &LocalRefs, patterns: &[&str]) -> Result<Output> {
    let mut out = String::new();
    for (name, rev) in refs(remote)? {
        if patterns.iter().any(|p| matches(p, &name)) {
            out.push_str(&format!("{rev}\t{name}\n"));
        }
    }
    Ok(exited(0, &out, ""))
}

/// Whether `pattern`, where `*` matches any run of characters, `/` among
/// them, matches all of `name`.
fn matches(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((head, tail)) => {
            let Some(rest) = name.strip_prefix(head) else {
                return false;
            };
            (0..=rest.len())
                .filter(|at| rest.is_char_boundary(*at))
                .any(|at| matches(tail, &rest[at..]))
        }
    }
}

fn open(refs: &LocalRefs) -> Result<gix::Repository> {
    gix::open(refs.git_dir()).map_err(|e| anyhow!("opening {}: {e}", refs.git_dir().display()))
}

/// The commit a fetch's source names by its id, where it is one.
fn commit_id(src: &str) -> Option<ObjectId> {
    ObjectId::from_hex(src.as_bytes()).ok()
}

fn id(rev: &Rev) -> Result<ObjectId> {
    ObjectId::from_hex(rev.as_str().as_bytes()).map_err(|e| anyhow!("{rev}: {e}"))
}

/// Every object `tip` reaches that `to` lacks, copied from `from`.
fn copy(from: &gix::Repository, to: &gix::Repository, tip: ObjectId) -> Result<()> {
    let mut todo = vec![tip];
    let mut seen = BTreeSet::new();
    while let Some(at) = todo.pop() {
        if !seen.insert(at) || to.has_object(at) {
            continue;
        }
        let object = from
            .find_object(at)
            .map_err(|e| anyhow!("reading {at}: {e}"))?;
        match object.kind {
            gix::object::Kind::Commit => {
                let commit = gix::objs::CommitRef::from_bytes(&object.data, gix::hash::Kind::Sha1)
                    .map_err(|e| anyhow!("reading the commit {at}: {e}"))?;
                todo.push(commit.tree());
                todo.extend(commit.parents());
            }
            gix::object::Kind::Tree => {
                let tree = gix::objs::TreeRef::from_bytes(&object.data, gix::hash::Kind::Sha1)
                    .map_err(|e| anyhow!("reading the tree {at}: {e}"))?;
                todo.extend(
                    tree.entries
                        .iter()
                        .filter(|e| !e.mode.is_commit())
                        .map(|e| e.oid.to_owned()),
                );
            }
            gix::object::Kind::Tag => {
                let tag = gix::objs::TagRef::from_bytes(&object.data, gix::hash::Kind::Sha1)
                    .map_err(|e| anyhow!("reading the tag {at}: {e}"))?;
                todo.push(tag.target());
            }
            gix::object::Kind::Blob => {}
        }
        gix::prelude::Write::write_buf(&to.objects, object.kind, &object.data)
            .map_err(|e| anyhow!("writing {at}: {e}"))?;
    }
    Ok(())
}

/// Whether `tip` is `old` or descends from it, read in `repo`.
fn descends(repo: &gix::Repository, tip: ObjectId, old: ObjectId) -> Result<bool> {
    let mut todo = vec![tip];
    let mut seen = BTreeSet::new();
    while let Some(at) = todo.pop() {
        if at == old {
            return Ok(true);
        }
        if !seen.insert(at) {
            continue;
        }
        let object = repo
            .find_object(at)
            .map_err(|e| anyhow!("reading {at}: {e}"))?;
        let commit = gix::objs::CommitRef::from_bytes(&object.data, gix::hash::Kind::Sha1)
            .map_err(|e| anyhow!("reading the commit {at}: {e}"))?;
        todo.extend(commit.parents());
    }
    Ok(false)
}

/// A remote, `origin`, and the hosts that clone it, each a repository
/// built in the test's process with gix under the kit's state folder,
/// reached through one fake way, each program run through the kit's
/// scripted child call.
pub(crate) struct World {
    pub remotes: Arc<Remotes>,
    pub origin: ScratchRepo,
    /// The address that its clones have `origin` at: its path, or the one
    /// that a test names ([`World::at`]).
    address: String,
    name: String,
    state: PathBuf,
    programs: crate::programs::Programs,
}

impl World {
    /// `origin`, its `main` a commit holding `files`, in `kit`'s state
    /// folder; `name` names the test's folders.
    pub fn new(kit: &weir_resident::kit::Kit, name: &str, files: &[(&str, &str)]) -> World {
        let origin = ScratchRepo::new(kit.state(), &format!("{name}-origin"));
        let main = origin.commit(&[], files);
        origin.set_ref("refs/heads/main", &main);
        World {
            remotes: Remotes::new(),
            address: origin.path().display().to_string(),
            origin,
            name: name.into(),
            state: kit.state().to_path_buf(),
            programs: crate::kit_programs(kit),
        }
    }

    /// The same world, its `origin` served at `address`, as at a forge's: each
    /// clone made after has it there.
    pub fn at(self, address: &str) -> World {
        self.remotes.serve(address, self.origin.path());
        World {
            address: address.into(),
            ..self
        }
    }

    /// A way to `origin` that no count holds.
    fn uncounted(&self) -> Remotes {
        let way = Remotes::default();
        way.serve(&self.address, self.origin.path());
        way
    }

    /// The programs of the kit's scripted child call, which a profile of
    /// the world runs its programs through.
    pub fn programs(&self) -> crate::programs::Programs {
        self.programs.clone()
    }

    /// A host's clone of `origin`, as `git clone` leaves one: the remote
    /// `origin`, a tracking ref of each of origin's branches, and its own
    /// `main` at origin's. The clone's own fetch is not among the calls
    /// the world's way counts.
    pub fn clone(&self, host: &str) -> ScratchRepo {
        let repo = ScratchRepo::new(&self.state, &format!("{}-{host}", self.name));
        repo.config(&format!(
            "[remote \"origin\"]\n\turl = {}\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n",
            self.address
        ));
        self.fetch_through(&self.uncounted(), &repo, &[TRACKING]);
        let main = LocalRefs::open(repo.path())
            .unwrap()
            .read_ref("refs/remotes/origin/main")
            .unwrap();
        if let Some(main) = main {
            repo.set_ref("refs/heads/main", &main);
        }
        repo
    }

    /// A fetch of `refspecs` from `origin` into `repo`, as a person's own
    /// `git fetch` makes it, not counted among the way's calls.
    pub fn fetch(&self, repo: &ScratchRepo, refspecs: &[&str]) {
        self.fetch_through(&self.uncounted(), repo, refspecs);
    }

    fn fetch_through(&self, way: &Remotes, repo: &ScratchRepo, refspecs: &[&str]) {
        let call = Call::Fetch {
            refspecs,
            prune: false,
        };
        let to = way_of(repo, &call);
        let tried = way.call(&reach(repo, &to), &call).unwrap();
        assert!(tried.out.status.success(), "{:?}", tried.out);
    }

    /// `rev`, an object `repo` holds, pushed to `origin` as `name` whatever
    /// it held, as another host's `git push` sets it, not counted among the
    /// way's calls.
    pub fn push(&self, repo: &ScratchRepo, rev: &Rev, name: &str) {
        let refspec = format!("+{rev}:{name}");
        let call = Call::Push {
            refspec: &refspec,
            lease: None,
        };
        let to = way_of(repo, &call);
        let tried = self.uncounted().call(&reach(repo, &to), &call).unwrap();
        assert!(tried.out.status.success(), "{:?}", tried.out);
    }

    /// `origin`'s `branch` moved on by a commit over it that writes
    /// `files`, as another host's push moves it: the commit.
    pub fn moved(&self, branch: &str, files: &[(&str, &str)]) -> Rev {
        let name = format!("refs/heads/{branch}");
        let at = self.on_origin(&name).expect("origin holds the branch");
        let moved = commit_over(&self.origin, &at, files);
        self.origin.set_ref(&name, &moved);
        moved
    }

    /// The revision `origin`'s ref `name` holds.
    pub fn on_origin(&self, name: &str) -> Option<Rev> {
        LocalRefs::open(self.origin.path())
            .unwrap()
            .read_ref(name)
            .unwrap()
    }

    /// `repo`'s pushed refs of `origin` through the world's way, its retry
    /// policy's pauses skipped.
    pub fn pushed(&self, repo: &ScratchRepo) -> PushedRefs {
        self.pushed_as(repo, None)
    }

    /// As [`World::pushed`], reaching `origin` as `identity` where there
    /// is one.
    pub fn pushed_as(
        &self,
        repo: &ScratchRepo,
        identity: Option<Arc<dyn crate::identity::Identity>>,
    ) -> PushedRefs {
        let identity = identity.map(|i| (i, PathBuf::from("sluice")));
        let policy = Arc::new(crate::retry::Policy::command().recording());
        PushedRefs::open_through(
            repo.path(),
            "origin",
            identity,
            policy,
            self.remotes.clone(),
            self.programs.clone(),
        )
        .unwrap()
    }
}

/// The refspec of a clone's tracking refs.
pub(crate) const TRACKING: &str = "+refs/heads/*:refs/remotes/origin/*";

/// A commit of `repo`'s over `parent`, its tree `parent`'s with `files`
/// written over it, as a person's commit of those files makes it.
pub(crate) fn commit_over(repo: &ScratchRepo, parent: &Rev, files: &[(&str, &str)]) -> Rev {
    let mut tree: BTreeMap<String, String> = LocalRefs::open(repo.path())
        .unwrap()
        .tree_files(parent.as_str())
        .unwrap()
        .into_iter()
        .map(|(path, (_, bytes))| (path, String::from_utf8(bytes).unwrap()))
        .collect();
    for (path, text) in files {
        tree.insert(path.to_string(), text.to_string());
    }
    let all: Vec<(&str, &str)> = tree.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    repo.commit(&[parent], &all)
}

/// The way of `call` from `repo` to its `origin`.
fn way_of(repo: &ScratchRepo, call: &Call<'_>) -> Way {
    let settings = settings(&repo.git_dir()).unwrap();
    Way::of(&settings, "origin", call.does(), None).unwrap()
}

/// A try from `repo` to its `origin`, on the host's own credentials.
fn reach<'a>(repo: &'a ScratchRepo, way: &'a Way) -> Reach<'a> {
    Reach {
        git_dir: repo.path(),
        common_dir: repo.path(),
        remote: "origin",
        way,
        speaker: None,
        held: None,
        limit: std::time::Duration::from_secs(600),
    }
}

#[cfg(test)]
mod tests {
    use super::matches;

    /// The fake lists refs as `git ls-remote` matches its patterns: whole
    /// names, `*` across `/`.
    #[test]
    fn a_pattern_matches_whole_names_across_slashes() {
        assert!(matches("refs/sluice/state/*", "refs/sluice/state/bolt/x"));
        assert!(matches("refs/heads/main", "refs/heads/main"));
        assert!(!matches("refs/heads/main", "refs/heads/main2"));
        assert!(!matches(
            "refs/sluice/logs/main/*",
            "refs/sluice/logs/mainly/c1"
        ));
    }
}
