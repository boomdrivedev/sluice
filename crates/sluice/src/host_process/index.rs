//! The repositories the host process holds, found again when it starts
//! ("Index, on any sluice use", the user's choice): a JSON list of common
//! git directories in `host/repositories`, written whole under
//! `host/start.lock`. A command of sluice's that finds its repository has
//! sluice, records or a policy at a revision the host holds, notes it where
//! it is not listed yet; one listed costs nothing to note. The host process
//! drops a listed repository whose directory is gone, or which has no
//! sluice, read as an idle tick reads it. The host process's index is of
//! the folder it holds ([`super::folder`]), a command's of the folder its
//! path names when it asks.
//!
//! The host process serves more than the file lists: its [`Index::list`]
//! gives the file's repositories, then each that the host's drives register
//! ([`super::registered`]) and the file does not list. Those are never
//! written to the file, so one that its drive registers no more is served
//! only where a command noted it.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};

use super::folder::Folder;
use super::registered::Registered;
use crate::exec::Host;
use crate::profiles::Bound;
use crate::Locked as _;

const NAME: &str = "repositories";

/// What each repository is that the host process has served, by its folder's
/// [`Identity`], for the next image of it while a run goes on. It is a file
/// apart from the list, which an older sluice reads as paths alone.
const SERVED: &str = "served";

/// The index under the host process's folder `dir`.
#[derive(Clone)]
pub struct Index {
    dir: PathBuf,
    /// The host process's own folder, wherever it is now; a command's
    /// index has none and opens the folder at `dir` for each call.
    held: Option<Arc<Folder>>,
    /// What the host's drives register, which the host process serves
    /// beside the file's; a command's index has none.
    registered: Option<Arc<Registered>>,
}

impl Index {
    /// A command's: the folder at `dir` as each call finds it.
    pub fn at(dir: &Path) -> Index {
        Index {
            dir: dir.to_path_buf(),
            held: None,
            registered: None,
        }
    }

    /// The host process's: the folder it holds, written there alone, and
    /// what its drives register, `registered`.
    pub(crate) fn held(folder: Arc<Folder>, registered: Arc<Registered>) -> Index {
        Index {
            dir: folder.path().to_path_buf(),
            held: Some(folder),
            registered: Some(registered),
        }
    }

    /// Read again what the host's drives register, which the next
    /// [`Index::list`] gives. It blocks the calling thread.
    pub(crate) fn renew(&self) {
        if let Some(registered) = &self.registered {
            registered.read();
        }
    }

    fn path(&self) -> PathBuf {
        self.dir.join(NAME)
    }

    /// The folder its calls read and write. The folder is never made
    /// here: a command's [`super::Paths`] makes it, and a host process
    /// whose folder is gone writes nothing there again.
    fn folder(&self) -> std::io::Result<Arc<Folder>> {
        match &self.held {
            Some(f) => Ok(f.clone()),
            None => Folder::open(&self.dir).map(Arc::new),
        }
    }

    /// Every repository the file lists, in order, then, in the host
    /// process's index, each registered one as last read that the file does
    /// not list: what the host serves. None where nothing was noted and
    /// nothing is registered.
    pub fn list(&self) -> Result<Vec<PathBuf>> {
        let mut listed = match self.folder() {
            Ok(folder) => self.list_in(&folder)?,
            Err(e) if e.kind() == ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e).with_context(|| format!("reading {}", self.dir.display())),
        };
        for repository in self.registered.iter().flat_map(|r| r.served()) {
            if !listed.contains(&repository) {
                listed.push(repository);
            }
        }
        Ok(listed)
    }

    /// The names of each registered repository whose clone is there and does
    /// not read.
    pub(crate) fn unread(&self) -> Vec<String> {
        let of = self.registered.iter();
        of.flat_map(|registered| registered.unread()).collect()
    }

    /// Every repository the file lists, read in `folder`.
    fn list_in(&self, folder: &Folder) -> Result<Vec<PathBuf>> {
        match folder.read(NAME) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .with_context(|| format!("reading {}", self.path().display())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e).with_context(|| format!("reading {}", self.path().display())),
        }
    }

    /// What an earlier image of the host process kept of what it served; none
    /// where there is no such file.
    fn served(&self) -> Result<Vec<(Identity, PathBuf)>> {
        let at = self.dir.join(SERVED);
        match self.folder().and_then(|folder| folder.read(SERVED)) {
            Ok(bytes) => {
                serde_json::from_slice(&bytes).with_context(|| format!("reading {}", at.display()))
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e).with_context(|| format!("reading {}", at.display())),
        }
    }

    /// Keep `served` for the next image of the host process.
    fn keep_served(&self, served: &BTreeMap<Identity, PathBuf>) -> Result<()> {
        let served: Vec<_> = served.iter().collect();
        self.folder()?
            .write(SERVED, &serde_json::to_vec_pretty(&served)?)
    }

    /// List `repository`, a common git directory, in the file where it is
    /// not listed there: whether it was written.
    pub fn note(&self, repository: &Path) -> Result<bool> {
        let folder = self
            .folder()
            .with_context(|| format!("opening {}", self.dir.display()))?;
        if self.list_in(&folder)?.iter().any(|r| r == repository) {
            return Ok(false);
        }
        let _lock = folder.lock("start.lock")?;
        let mut listed = self.list_in(&folder)?;
        if listed.iter().any(|r| r == repository) {
            return Ok(false);
        }
        listed.push(repository.to_path_buf());
        folder.write(NAME, &serde_json::to_vec_pretty(&listed)?)?;
        Ok(true)
    }

    /// Take each repository `drops` says goes out of the file: those it
    /// took out.
    pub fn prune(&self, drops: impl Fn(&Path) -> bool) -> Result<Vec<PathBuf>> {
        let folder = match self.folder() {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e).with_context(|| format!("reading {}", self.dir.display())),
        };
        let gone: Vec<PathBuf> = self
            .list_in(&folder)?
            .into_iter()
            .filter(|r| drops(r))
            .collect();
        if gone.is_empty() {
            return Ok(gone);
        }
        let _lock = folder.lock("start.lock")?;
        let listed: Vec<PathBuf> = self
            .list_in(&folder)?
            .into_iter()
            .filter(|r| !gone.contains(r))
            .collect();
        folder.write(NAME, &serde_json::to_vec_pretty(&listed)?)?;
        Ok(gone)
    }
}

/// What a folder is, whichever path leads to it. A folder has more than one
/// path, by a link or by the volume it is on, and a rename gives it another,
/// but it stays the same folder.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct Identity {
    device: u64,
    inode: u64,
    /// When it was made, on Linux, which may give a new folder the inode of
    /// one that is gone; `None` where its file system does not say. macOS
    /// gives no inode twice, and there a folder's owner can change when it
    /// was made, so it tells nothing.
    made: Option<std::time::SystemTime>,
}

/// The [`Identity`] of the folder at `at`. It opens no file, so it needs no
/// descriptor.
pub fn identity(at: &Path) -> std::io::Result<Identity> {
    use std::os::unix::fs::MetadataExt as _;
    std::fs::metadata(at).map(|m| Identity {
        device: m.dev(),
        inode: m.ino(),
        made: cfg!(target_os = "linux")
            .then(|| m.created().ok())
            .flatten(),
    })
}

/// Each repository that the host process has served, by what its common git
/// directory is, with the real path it was last listed at. One that was
/// renamed since is not at its listed path and is known here all the same. It
/// is kept in the file [`SERVED`] too, so the next image knows one that a run
/// which goes on renamed.
#[derive(Default)]
pub struct Seen(Mutex<Known>);

#[derive(Default)]
struct Known {
    served: BTreeMap<Identity, PathBuf>,
    /// Whether what an earlier image served was taken in, or is not wanted.
    recalled: bool,
    /// Whether the file holds all of `served`.
    kept: bool,
}

impl Seen {
    /// Take in nothing of what an earlier image served: no run goes on that
    /// began before this one.
    pub(crate) fn begins(&self) {
        self.0.locked().recalled = true;
    }

    /// Take in each repository that `index` lists, where it is there, after
    /// those that an earlier image served. No repository is opened. An error
    /// where either does not read; a file that is not written is said on the
    /// host's log alone, since this image knows them.
    pub(crate) fn look(&self, index: &Index) -> Result<()> {
        let mut known = self.0.locked();
        if !known.recalled {
            for (id, at) in index.served()? {
                known.served.entry(id).or_insert(at);
            }
            known.recalled = true;
        }
        for listed in index.list()? {
            let Ok(at) = std::fs::canonicalize(listed) else {
                continue;
            };
            let Ok(id) = identity(&at) else {
                continue;
            };
            if known.served.get(&id) != Some(&at) {
                known.served.insert(id, at);
                known.kept = false;
            }
        }
        if !known.kept {
            match index.keep_served(&known.served) {
                Ok(()) => known.kept = true,
                Err(e) => super::log_again(&format!("sluice host: keeping what it serves: {e:#}")),
            }
        }
        Ok(())
    }

    /// The path that the host serves the repository `id` at, `index` looked at
    /// first; `None` for one that it serves at none. An index that does not
    /// read is an error for a repository not seen before.
    pub(crate) fn finds(&self, index: &Index, id: Identity) -> Result<Option<PathBuf>> {
        let looked = self.look(index);
        match self.0.locked().served.get(&id) {
            Some(at) => Ok(Some(at.clone())),
            None => looked.map(|()| None),
        }
    }
}

/// Tells `stores` of each clone that `index` lists, so that a round of one
/// knows the others from the start, whichever is opened first. One whose name
/// does not read is known once it is opened.
pub(crate) fn know_clones(index: &Index, stores: &crate::profiles::Stores) -> Result<()> {
    know(&index.list()?, stores);
    Ok(())
}

/// Tells `stores` of each of `clones` that it does not know, and has it end
/// the runs of each repository that has none left. A clone whose name does not
/// read can be of any repository, so none is ended while there is one.
///
/// `unread` names the repositories of the registered clones that are there and
/// do not read.
pub(crate) fn end_with_no_clone(
    clones: &[PathBuf],
    unread: &[String],
    stores: &crate::profiles::Stores,
) -> Result<()> {
    know(clones, stores);
    if !clones.iter().all(|clone| stores.is_known_clone(clone)) {
        stores.clones_unread();
        return Ok(());
    }
    let gone = crate::profiles::repository_gone;
    stores.end_with_no_clone(gone, unread, std::time::Instant::now())
}

fn know(clones: &[PathBuf], stores: &crate::profiles::Stores) {
    for clone in clones.iter().filter(|clone| !stores.is_known_clone(clone)) {
        let refs = crate::profiles::local_refs::LocalRefs::open(clone);
        if let Ok(name) = refs.and_then(|refs| refs.repository_name()) {
            stores.knows_clone(&name, clone);
        }
    }
}

/// Whether the repository at the common git directory `repository` still
/// has sluice: it is not gone, and its records list a branch, or a
/// revision the host holds, its own branches' or a remote's tracking
/// branches' as last fetched, has the policy. Nothing is fetched and no
/// remote asked: a remote's branches are listed as last fetched.
pub fn has_sluice(repository: &Path, programs: &crate::programs::Programs) -> Result<bool> {
    if crate::profiles::repository_gone(repository) {
        return Ok(false);
    }
    let bound = Bound::open_with(
        repository,
        std::env::current_exe()?,
        crate::instance::Instance::from_file(None, 1)?,
        Arc::new(crate::retry::Policy::command().recording_where_set()),
        programs,
    )?;
    if !bound.state.branches()?.is_empty() {
        return Ok(true);
    }
    let tips = bound.tips()?;
    bound.holds_policy(&tips)
}

/// Whether the repository at the common git directory `repository` has
/// work in play, read as an idle tick reads it: each remote that keeps
/// branches' records read as the last ask of it fetched them, asking none
/// (`a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`);
/// then its branches' records and its previews, and the cloud's open asks
/// of its previews that `asked` keeps, with no process started. A
/// repository that is gone has none, and the look says it is gone. The
/// look pushes nothing and runs no round: where a branch holds a landing
/// the forge refused, it says so, and the minute's backstop has the
/// worker's pass round the branch, which pushes the landing again
/// (`a-read-of-sluice-changes-nothing@0da3064ddbf7`,
/// `rounds-alone-push-a-held-landing-once-a-minute-at-most@a3fb6ab1d08d`).
pub fn in_play(
    repository: &Path,
    instance: crate::instance::Instance,
    tokens: &crate::profiles::Tokens,
    stores: &std::sync::Arc<crate::profiles::Stores>,
    programs: &crate::programs::Programs,
    asked: Option<&super::asks::Asks>,
) -> Result<super::tasks::Looked> {
    if crate::profiles::repository_gone(repository) {
        return Ok(super::tasks::Looked {
            gone: true,
            ..Default::default()
        });
    }
    let bound = Bound::open_holding(
        repository,
        std::env::current_exe()?,
        instance,
        Arc::new(crate::retry::Policy::round().recording_where_set()),
        tokens,
        Some(stores),
        programs,
    )?;
    bound.git.reads();
    let s = sluice_core::Sluice::new(bound.seams(), &sluice_core::SystemClock)
        .as_peer(crate::exec::Host::peer(&bound));
    let looked = super::pass::look(
        &s,
        &*bound.pulls,
        &sluice_core::SystemClock,
        asked.map(|asked| (asked, repository)),
    );
    let stale = bound.stale_all();
    Ok(super::tasks::Looked {
        refused: stale.values().next().map(ToString::to_string),
        stale,
        ..looked
    })
}

/// The state read of a change to the repository at the common git directory
/// `repository`: each branch's records, what is in play and what is held,
/// read as the host holds them, beside whatever pass is in flight. It asks
/// no remote and no forge: its binding is the look's, which reads each
/// remote's records as the last ask of it fetched them, and it is given no
/// way to the forge's pull requests. It takes no branch's lock and writes
/// nothing. A repository it cannot open, or whose branches it cannot list,
/// fails it with the words; a branch whose records cannot be read is that
/// branch's alone, as a read of it says
/// (`a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`,
/// `a-branch-that-cannot-be-read-is-refused-alone@c8d236d40181`).
pub fn state(
    repository: &Path,
    instance: crate::instance::Instance,
    tokens: &crate::profiles::Tokens,
    stores: &std::sync::Arc<crate::profiles::Stores>,
    programs: &crate::programs::Programs,
) -> Result<()> {
    let bound = Bound::open_holding(
        repository,
        std::env::current_exe()?,
        instance,
        Arc::new(crate::retry::Policy::round().recording_where_set()),
        tokens,
        Some(stores),
        programs,
    )?;
    bound.git.reads();
    let s = sluice_core::Sluice::new(bound.seams(), &sluice_core::SystemClock)
        .as_peer(crate::exec::Host::peer(&bound));
    s.seams()
        .state
        .branches()
        .context("listing the branches with records")?;
    super::pass::in_play(&s, None);
    super::pass::held(&s);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::registered::tests as registered;
    use super::*;

    /// A scratch folder under the kit's state folder.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(state: &Path, name: &str) -> Scratch {
            let dir = state.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(std::fs::canonicalize(&dir).unwrap())
        }
    }

    impl Scratch {
        /// The index in its `host/`, made as a command's `Paths` makes it.
        fn host(&self) -> Index {
            std::fs::create_dir_all(self.0.join("host")).unwrap();
            Index::at(&self.0.join("host"))
        }
    }

    /// A repository with one commit on `main` under `dir`, holding a
    /// `README` and `files`, built in this process with gix: its common git
    /// directory.
    fn repository(dir: &Path, files: &[(&str, &str)]) -> PathBuf {
        let repo = crate::scratch_repo::ScratchRepo::at(dir);
        let mut all = vec![("README", "scratch\n")];
        all.extend_from_slice(files);
        let root = repo.commit(&[], &all);
        repo.set_ref("refs/heads/main", &root);
        std::fs::canonicalize(repo.git_dir()).unwrap()
    }

    /// A repository is listed once, and noting one listed writes nothing.
    #[test]
    fn a_repository_is_listed_once() {
        crate::in_kit(|kit, _| {
            let s = Scratch::new(kit.state(), "once");
            let index = s.host();
            assert!(index.list().unwrap().is_empty());
            let (a, b) = (PathBuf::from("/x/a.git"), PathBuf::from("/x/b.git"));
            assert!(index.note(&a).unwrap());
            // The index's time set to a moment long past: a write moves it.
            let written = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
            std::fs::File::options()
                .write(true)
                .open(index.path())
                .unwrap()
                .set_modified(written)
                .unwrap();
            assert!(!index.note(&a).unwrap());
            assert_eq!(
                std::fs::metadata(index.path()).unwrap().modified().unwrap(),
                written,
                "nothing written for one listed"
            );
            assert!(index.note(&b).unwrap());
            assert_eq!(index.list().unwrap(), [a, b]);
        })
    }

    /// A listed repository whose directory is gone leaves the index.
    #[test]
    fn a_gone_repository_leaves_the_index() {
        crate::in_kit(|kit, programs| {
            let s = Scratch::new(kit.state(), "gone");
            let index = s.host();
            let kept = repository(&s.0.join("kept"), &[(".config/sluice.toml", "")]);
            let gone = repository(&s.0.join("gone"), &[(".config/sluice.toml", "")]);
            index.note(&kept).unwrap();
            index.note(&gone).unwrap();
            std::fs::remove_dir_all(s.0.join("gone")).unwrap();
            let out = index
                .prune(|r| !has_sluice(r, &programs).unwrap_or(false))
                .unwrap();
            assert_eq!(out, [gone]);
            assert_eq!(index.list().unwrap(), [kept]);
        })
    }

    /// A listed repository with no records and no policy at any revision
    /// the host holds leaves the index.
    #[test]
    fn a_repository_with_no_sluice_leaves_the_index() {
        crate::in_kit(|kit, programs| {
            let s = Scratch::new(kit.state(), "none");
            let index = s.host();
            let set_up = repository(&s.0.join("set-up"), &[(".config/sluice.toml", "")]);
            let none = repository(&s.0.join("none"), &[]);
            assert!(has_sluice(&set_up, &programs).unwrap());
            assert!(!has_sluice(&none, &programs).unwrap());
            index.note(&set_up).unwrap();
            index.note(&none).unwrap();
            let out = index
                .prune(|r| !has_sluice(r, &programs).unwrap_or(false))
                .unwrap();
            assert_eq!(out, [none]);
            assert_eq!(index.list().unwrap(), [set_up]);
        })
    }

    /// A repository is found on the list by what it is, whatever path it was
    /// noted by, and one that is not on it or is gone is not. One renamed since
    /// it was seen is found still, though the list no longer reads, and so is
    /// not the one put at its path; one that no look saw is told by the list
    /// alone.
    #[test]
    fn a_listed_repository_is_found_by_what_it_is() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let s = Scratch::new(kit.state(), "real");
            let index = s.host();
            let [noted, linked, other] = ["noted.git", "linked.git", "other.git"].map(|name| {
                let at = s.0.join(name);
                std::fs::create_dir_all(&at).unwrap();
                at
            });
            let link = s.0.join("link.git");
            std::os::unix::fs::symlink(&linked, &link).unwrap();
            let gone = s.0.join("gone.git");
            for at in [&noted, &link, &gone] {
                index.note(at).unwrap();
            }
            let of = |at: &Path| identity(at).unwrap();
            let (is_noted, is_other) = (of(&noted), of(&other));
            let seen = Seen::default();
            assert_eq!(seen.finds(&index, is_noted).unwrap(), Some(noted.clone()));
            assert_eq!(seen.finds(&index, of(&linked)).unwrap(), Some(linked));
            assert_eq!(seen.finds(&index, is_other).unwrap(), None);

            let aside = s.0.join("aside.git");
            std::fs::rename(&noted, &aside).unwrap();
            assert_eq!(of(&aside), is_noted);
            assert_eq!(seen.finds(&index, is_noted).unwrap(), Some(noted.clone()));
            let unseen = Seen::default();
            unseen.begins();
            assert_eq!(unseen.finds(&index, is_noted).unwrap(), None);
            std::fs::write(index.path(), "no list").unwrap();
            assert_eq!(seen.finds(&index, is_noted).unwrap(), Some(noted));
            assert!(seen.finds(&index, is_other).is_err());
        });
    }

    /// The next image of the host process knows a repository that a run
    /// renamed before it started, and one that no run went on past knows only
    /// what is listed. While what the earlier one kept does not read, each
    /// look is an error, so no door opens as though all were known.
    #[test]
    fn a_renamed_repository_is_known_to_the_next_image() {
        crate::in_kit(|kit, _| {
            let s = Scratch::new(kit.state(), "served");
            let index = s.host();
            let at = s.0.join("shop.git");
            std::fs::create_dir_all(&at).unwrap();
            index.note(&at).unwrap();
            let at = std::fs::canonicalize(at).unwrap();
            let id = identity(&at).unwrap();
            Seen::default().look(&index).unwrap();
            std::fs::rename(&at, s.0.join("aside.git")).unwrap();

            let next = Seen::default();
            assert_eq!(next.finds(&index, id).unwrap(), Some(at.clone()));
            let kept = index.dir.join(SERVED);
            let whole = std::fs::read(&kept).unwrap();
            std::fs::write(&kept, "no list").unwrap();
            let next = Seen::default();
            assert!(next.look(&index).is_err());
            assert!(next.finds(&index, id).is_err());
            std::fs::write(&kept, whole).unwrap();
            assert_eq!(next.finds(&index, id).unwrap(), Some(at));

            let alone = Seen::default();
            alone.begins();
            assert_eq!(alone.finds(&index, id).unwrap(), None);
            assert_eq!(Seen::default().finds(&index, id).unwrap(), None);
        })
    }

    /// On Linux a folder made since is no repository that had its inode, which
    /// the system may give again.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_folder_with_the_inode_of_one_that_is_gone_is_another() {
        crate::in_kit(|kit, _| {
            let s = Scratch::new(kit.state(), "inode");
            let index = s.host();
            let at = s.0.join("shop.git");
            std::fs::create_dir_all(&at).unwrap();
            index.note(&at).unwrap();
            let id = identity(&at).unwrap();
            let seen = Seen::default();
            assert!(seen.finds(&index, id).unwrap().is_some());
            let made = std::time::SystemTime::UNIX_EPOCH;
            let again = Identity {
                made: Some(made),
                ..id
            };
            assert_eq!(seen.finds(&index, again).unwrap(), None);
        })
    }

    /// A host that starts knows each clone on its list before it opens it, so
    /// the round that comes first finds the files of the other clone's run.
    #[test]
    fn a_starting_host_knows_each_clone_on_its_list() {
        crate::in_kit(|kit, programs| {
            let s = Scratch::new(kit.state(), "clones");
            let index = s.host();
            let policy = [(".config/sluice.toml", "")];
            // Two folders of one name are two clones of one repository.
            let one = repository(&s.0.join("a/shop"), &policy);
            let two = repository(&s.0.join("b/shop"), &policy);
            index.note(&one).unwrap();
            index.note(&two).unwrap();
            let stores = Arc::new(crate::profiles::Stores::new(
                &s.0.join("host"),
                kit.tasks(),
                sluice_store::drive::SPOKEN,
                crate::store_build(),
            ));
            know_clones(&index, &stores).unwrap();
            let bound = Bound::open_holding(
                &two,
                PathBuf::from("/opt/sluice/bin/sluice"),
                crate::instance::Instance::from_file(None, 1).unwrap(),
                Arc::new(crate::retry::Policy::command()),
                &crate::profiles::Tokens::default(),
                Some(&stores),
                &programs,
            )
            .unwrap();
            let seams = bound.seams();
            let others = seams.state.other_clones().unwrap();
            assert_eq!(others, std::slice::from_ref(&one));
            let place = "sluice/try/main/c1/0";
            assert!(!seams.tests.held_in(place, &others).unwrap());
            // As the supervisor of a run writes it.
            let run = one.join("sluice/.runs").join(crate::runs::flat_name(place));
            std::fs::create_dir_all(&run).unwrap();
            std::fs::write(run.join("request.json"), "{}").unwrap();
            assert!(seams.tests.held_in(place, &others).unwrap());
            std::fs::remove_dir_all(&run).unwrap();
            // And as a checkout that no run was started in yet.
            let made = one.join("sluice/.places");
            std::fs::create_dir_all(&made).unwrap();
            let made = made.join(format!("{}.json", crate::runs::flat_name(place)));
            std::fs::write(made, "{}").unwrap();
            assert!(seams.tests.held_in(place, &others).unwrap());
        })
    }

    /// An index whose folder is gone is written nowhere, and the folder is
    /// not made again.
    #[test]
    fn a_gone_folder_is_not_made_again() {
        crate::in_kit(|kit, _| {
            let s = Scratch::new(kit.state(), "folder-gone");
            let index = s.host();
            index.note(Path::new("/x/a.git")).unwrap();
            std::fs::remove_dir_all(s.0.join("host")).unwrap();
            assert!(index.note(Path::new("/x/b.git")).is_err());
            assert!(index.prune(|_| true).is_ok_and(|gone| gone.is_empty()));
            assert!(!s.0.join("host").exists());
        })
    }

    /// The host process's index, of the folder it holds, notes into that
    /// folder once it is moved and another is made at its path, and the
    /// other is written nothing: an answer that notes a repository as the
    /// folder goes, as a fault once wrote `start.lock` and `repositories`
    /// into the new folder.
    #[test]
    fn a_held_index_writes_nothing_into_a_folder_made_again() {
        crate::in_kit(|kit, _| {
            let host = registered::Host::new(&kit, "held-host");
            let s = Scratch::new(kit.state(), "held");
            s.host();
            let (dir, aside) = (s.0.join("host"), s.0.join("aside"));
            let index = Index::held(Arc::new(Folder::open(&dir).unwrap()), host.registered);
            index.note(Path::new("/x/a.git")).unwrap();
            std::fs::rename(&dir, &aside).unwrap();
            std::fs::create_dir(&dir).unwrap();
            assert!(index.note(Path::new("/x/b.git")).unwrap());
            assert_eq!(index.prune(|r| r.ends_with("a.git")).unwrap().len(), 1);
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
            assert_eq!(Index::at(&aside).list().unwrap(), [Path::new("/x/b.git")]);
        })
    }

    /// The host process lists its index, then each repository its drives
    /// register that the index does not list, one in both once, and writes
    /// nothing: a command's index of the same file lists the file alone. One
    /// its drive registers no more stays where a command noted it; and what
    /// is noted and pruned is the file's alone.
    #[test]
    fn the_host_lists_its_index_and_what_its_drives_register() {
        crate::in_kit(|kit, _| {
            let host = registered::Host::new(&kit, "listed");
            let atlas = host.clone_of("acme", "atlas", registered::POLICY);
            let charts = host.clone_of("acme", "charts", registered::POLICY);
            host.registers("acct-1", "[\"acme/charts\", \"acme/atlas\"]");
            let dir = host.state.join("host");
            std::fs::create_dir_all(&dir).unwrap();
            let index = Index::held(
                Arc::new(Folder::open(&dir).unwrap()),
                host.registered.clone(),
            );
            let command = Index::at(&dir);
            index.renew();
            assert_eq!(index.list().unwrap(), [charts.clone(), atlas.clone()]);
            assert!(!index.path().exists(), "a list wrote the file");

            // A command ran in one of them, and in one no drive registers.
            let noted = PathBuf::from("/x/a.git");
            assert!(command.note(&noted).unwrap());
            assert!(index.note(&atlas).unwrap(), "registered, not noted");
            let bytes = std::fs::read(index.path()).unwrap();
            let served = [noted.clone(), atlas.clone(), charts.clone()];
            assert_eq!(index.list().unwrap(), served);
            assert_eq!(command.list().unwrap(), [noted.clone(), atlas.clone()]);

            host.registers("acct-1", "[]");
            index.renew();
            assert_eq!(index.list().unwrap(), [noted.clone(), atlas.clone()]);
            assert_eq!(std::fs::read(index.path()).unwrap(), bytes);

            host.registers("acct-1", "[\"acme/charts\"]");
            index.renew();
            assert_eq!(index.list().unwrap(), served);
            assert_eq!(index.prune(|r| r != atlas).unwrap(), [noted]);
            assert_eq!(index.list().unwrap(), [atlas.clone(), charts]);
            assert_eq!(command.list().unwrap(), [atlas]);
        })
    }

    /// `a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`:
    /// a change's state read of a repository whose `main` takes pull
    /// requests and is on a remote whose folder does not exist, with a
    /// submission in its records as last fetched, reads it on the host
    /// alone: no git process names the remote, and nothing asks for the
    /// token that each call to GitHub needs first.
    #[test]
    fn a_changes_state_read_asks_no_remote_and_no_forge() {
        use crate::instance::{Command, Forge, Instance, Source, DISCOVERY};
        use sluice_core::ops::{SubmitHead, SubmitRequest};
        crate::in_kit(|kit, programs| {
            let s = Scratch::new(kit.state(), "state-read");
            let policy = "[signers.a]\nssh = \"a ssh-ed25519 AAAA\"\n\n\
                          [branches.main]\nrequired = [\"#gate\"]\ntrust = [\"a\"]\n\
                          remote = \"origin\"\n\n\
                          [branches.main.pull_requests]\nreviews = 0\n";
            // A submission to `main`, as another host decided it.
            let f = sluice_fakes::Fakes::new();
            let tip = f
                .world
                .init("main", &[(sluice_core::policy::POLICY_PATH, policy)]);
            f.world.on_remote("main");
            let head = f.world.work(&tip, &[("a", Some("1"))]);
            f.world.session("unit/a", "agent", &head);
            sluice_core::Sluice::new(f.seams(), &f.clock)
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
                .unwrap();
            // This host's clone, as last fetched, its remote a GitHub
            // repository git reaches at a folder that is not there.
            let repo = crate::scratch_repo::ScratchRepo::at(&s.0.join("repo"));
            repo.config(&format!(
                "[remote \"origin\"]\n\turl = https://github.com/o/r.git\n\
                 \tfetch = +refs/heads/*:refs/remotes/origin/*\n\
                 [url \"{}/\"]\n\tinsteadOf = https://github.com/o/\n",
                s.0.join("not-there").display()
            ));
            let main = repo.commit(&[], &[(sluice_core::policy::POLICY_PATH, policy)]);
            repo.set_ref("refs/heads/main", &main);
            repo.set_ref("refs/remotes/origin/main", &main);
            let common = std::fs::canonicalize(repo.git_dir()).unwrap();

            let instance = || Instance {
                forge: Some(Forge {
                    app_id: 4242,
                    source: Source::Credential(Command {
                        program: "github-token".into(),
                        args: Vec::new(),
                    }),
                    discovery: DISCOVERY,
                }),
                ..Instance::from_file(None, 1).unwrap()
            };
            let host = kit.state().join("host");
            std::fs::create_dir_all(&host).unwrap();
            let stores = Arc::new(crate::profiles::Stores::new(
                &host,
                kit.tasks(),
                sluice_store::drive::SPOKEN,
                crate::store_build(),
            ));
            let tokens = crate::profiles::Tokens::default();
            let bound = held_in(&common, instance(), &stores, &programs);
            written(&*bound.state, f.world.events());
            let before = programs_called(&kit);
            state(&common, instance(), &tokens, &stores, &programs).unwrap();
            let called = programs_called(&kit)[before.len()..].to_vec();
            assert!(
                !called.iter().any(|c| c.contains("origin")
                    || c.contains("github")
                    || c.contains("not-there")),
                "{called:?}"
            );
            // The submission is in the queue that it read.
            let looked = in_play(&common, instance(), &tokens, &stores, &programs, None).unwrap();
            assert!(looked.in_play, "{looked:?}");
        })
    }

    /// The repository at `common` bound over `stores`, as sluice host binds
    /// it.
    fn held_in(
        common: &Path,
        instance: crate::instance::Instance,
        stores: &Arc<crate::profiles::Stores>,
        programs: &crate::programs::Programs,
    ) -> Bound {
        Bound::open_holding(
            common,
            std::env::current_exe().unwrap(),
            instance,
            Arc::new(crate::retry::Policy::command()),
            &crate::profiles::Tokens::default(),
            Some(stores),
            programs,
        )
        .unwrap()
    }

    /// The published example of the event `name`, the `n`th of a test and of
    /// `main`, with the fields of `with` in place of its own.
    fn event(n: u32, name: &str, with: serde_json::Value) -> sluice_events::Event {
        let mut args = crate::published::file(8, name)["examples"][0].clone();
        let every = serde_json::json!({
            "event_id": format!("0190b1c2-{n:04}-7c3e-9e21-4f0d6b7c8a91"),
            "repository": "scratch", "branch": "main", "branch_has_remote": false,
            "host": "this-host", "cause": null, "at": "2026-12-12T09:00:00Z",
        });
        let fields = args.as_object_mut().unwrap();
        for more in [every, with] {
            fields.extend(more.as_object().unwrap().clone());
        }
        sluice_events::Event::read(&format!("v8.{name}"), args).unwrap()
    }

    /// Commits `events` of `main`, as another command made them, to the store
    /// that `state` reads.
    fn written(state: &dyn sluice_seams::State, events: Vec<sluice_events::Event>) {
        let _lock = state.wait_lock("main").unwrap();
        let commit = sluice_seams::StoreCommit {
            read_at: state.read("main").unwrap().version,
            events,
            ..Default::default()
        };
        let written = state.commit("main", commit).unwrap();
        assert!(matches!(written, sluice_seams::Written::Written(_)));
    }

    /// Each program the kit's scripted child call was asked for so far,
    /// with its arguments.
    fn programs_called(kit: &weir_resident::kit::Kit) -> Vec<String> {
        kit.scripted()
            .calls()
            .into_iter()
            .map(|c| format!("{} {}", c.program, c.arguments.join(" ")))
            .collect()
    }

    /// `a-read-of-sluice-changes-nothing@0da3064ddbf7`: a look at a
    /// repository whose one work is a landing the forge refused pushes
    /// nothing and runs no round: the landing stays held and `main` where
    /// it was, and the look says it holds the landing, for the minute's
    /// backstop to have the worker push it.
    #[test]
    fn a_look_pushes_no_held_landing() {
        use sluice_core::line::Line;
        use sluice_seams::Branch as _;
        crate::in_kit(|kit, programs| {
            let s = Scratch::new(kit.state(), "held-landing");
            let policy = (
                ".config/sluice.toml",
                "[branches.main]\nrequired = [\"#gate\"]\n",
            );
            let repo = crate::scratch_repo::ScratchRepo::at(&s.0.join("repo"));
            let root = repo.commit(&[], &[("README", "scratch\n"), policy]);
            let landing = repo.commit(&[&root], &[("README", "landed\n"), policy]);
            repo.set_ref("refs/heads/main", &root);
            let common = std::fs::canonicalize(repo.git_dir()).unwrap();
            let instance = || crate::instance::Instance::from_file(None, 1).unwrap();
            let host = kit.state().join("host");
            std::fs::create_dir_all(&host).unwrap();
            let stores = Arc::new(crate::profiles::Stores::new(
                &host,
                kit.tasks(),
                sluice_store::drive::SPOKEN,
                crate::store_build(),
            ));
            let bound = held_in(&common, instance(), &stores, &programs);
            let claim = "0190b1c2-0005-7c3e-9e21-4f0d6b7c8a91";
            let passed = serde_json::json!([{
                "check": "a:test", "cache_key": "k1", "outcome": "passed",
                "outcome_for_gate": "passed", "not_counted_reason": null, "from_cache": false,
                "never_cached": false, "failed_dependencies": [], "missing_input_file": null,
                "error_message": null, "duration_ms": 9, "attempt_count": 1, "cpu_ms": null,
                "peak_memory_bytes": null, "failed_tests": [], "failed_test_count": 0,
                "quarantined_tests_passed": [], "quarantined_tests_failed": [],
                "test_report_sha256": null,
            }]);
            let events = [
                ("LeadAcquired", serde_json::json!({ "lead_term": 1 })),
                (
                    "WorkSubmitted",
                    serde_json::json!({
                        "submission_id": "s1", "source_branch": "x", "head_revision": landing,
                    }),
                ),
                (
                    "CombinationFormed",
                    serde_json::json!({
                        "combination_id": "c1", "branch_revision": root,
                        "combined_revision": landing, "submission_ids": ["s1"], "lead_term": 1,
                    }),
                ),
                (
                    "RunPlanned",
                    serde_json::json!({
                        "run_id": "r1", "combination_id": "c1", "checks": ["a:test"],
                        "lead_term": 1,
                    }),
                ),
                ("RunClaimed", serde_json::json!({ "run_id": "r1" })),
                (
                    "RunFinished",
                    serde_json::json!({
                        "run_id": "r1", "claim_event_id": claim, "check_results": passed,
                    }),
                ),
                (
                    "LandingStarted",
                    serde_json::json!({
                        "landing_id": "l1", "from_revision": root, "to_revision": landing,
                        "commits": [{
                            "submission_id": "s1", "landed_revision": landing,
                            "combination_id": "c1",
                        }],
                        "lead_term": 1,
                    }),
                ),
                (
                    "LandingPushRejected",
                    serde_json::json!({
                        "landing_id": "l1", "error_message": "push declined", "lead_term": 1,
                    }),
                ),
            ];
            let events = (1..).zip(events);
            let events = events.map(|(n, (name, with))| event(n, name, with));
            let events = events.collect();
            written(&*bound.state, events);
            let tokens = crate::profiles::Tokens::default();
            let looked = in_play(&common, instance(), &tokens, &stores, &programs, None).unwrap();
            assert!(looked.held, "{looked:?}");
            assert!(!looked.in_play, "{looked:?}");
            assert_eq!(bound.branch.held("main").unwrap(), Some(root), "pushed");
            let line = Line::load("main", bound.state.read("main").unwrap()).unwrap();
            assert!(line.doc.landing.is_some_and(|l| l.refused.is_some()));
        })
    }
}
