//! What `sluice host` reads of a folder's repository with gix, in its own
//! process, where it read with a git process: a worktree's head, branch,
//! top and uncommitted paths, and whether a place holds anything beyond
//! its commits
//! (`sluice-host-reads-git-in-process-and-starts-git-only-to-reach-a-remote-or-change-the-repository`).

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use gix::bstr::{BString, ByteSlice as _};

/// The repository that holds `folder`, found upward from it as git finds
/// it, with none of git's variables of the environment applied.
pub fn open(folder: &Path) -> Result<gix::Repository> {
    Ok(gix::discover(folder)?)
}

/// The common git directory of the repository that holds `folder`, by its real
/// path, found as [`open`] finds it and with the repository not opened: one
/// whose configuration does not read, or of a format that gix does not know, has
/// one all the same.
pub fn common_unopened(folder: &Path) -> Result<PathBuf> {
    let (found, _) = gix::discover::upwards(folder)?;
    let (own, _) = found.into_repository_and_work_tree_directories();
    let common = match gix::discover::path::from_plain_file(&own.join("commondir")) {
        Some(common) => own.join(common?),
        None => own,
    };
    Ok(std::fs::canonicalize(common)?)
}

/// The repository that holds `folder`, as [`open`] finds it; `None` where
/// no folder from `folder` up holds one. Any other failure is an error.
pub fn found(folder: &Path) -> Result<Option<gix::Repository>> {
    use gix::discover::upwards::Error as Upwards;
    match gix::discover(folder) {
        Ok(repo) => Ok(Some(repo)),
        Err(e)
            if matches!(
                e.downcast_any_ref::<Upwards>(),
                Some(
                    Upwards::NoGitRepository { .. }
                        | Upwards::NoGitRepositoryWithinCeiling { .. }
                        | Upwards::NoGitRepositoryWithinFs { .. }
                )
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

/// A folder's worktree as gix reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// The repository's common folder, absolute with no links.
    pub common: PathBuf,
    /// The worktree's top, absolute with no links; `None` where the folder
    /// has no files checked out: a bare repository or a git folder.
    pub top: Option<PathBuf>,
    /// The branch `HEAD` names, short; `None` for a detached head.
    pub branch: Option<String>,
    /// The commit `HEAD`, or the branch it names, holds, read from the refs
    /// with no object opened; `None` where its branch has no commit.
    pub head: Option<String>,
}

/// What `repo`, opened from `folder`, holds of its worktree: its common
/// folder, its top where the folder has files checked out, its branch and
/// its head.
pub fn seen(repo: &gix::Repository, folder: &Path) -> Result<Seen> {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let common = real(repo.common_dir());
    let folder = real(folder);
    let git_dir = real(repo.git_dir());
    // `git rev-parse --is-inside-work-tree`: false in a bare repository
    // and inside a git folder.
    let top = repo
        .workdir()
        .map(real)
        .filter(|top| folder.starts_with(top))
        .filter(|_| !folder.starts_with(&git_dir) && !folder.starts_with(&common));
    // The head as `HEAD`, or the branch it names, holds it, unpeeled, so
    // reading a worktree opens no object: a branch and a detached `HEAD`
    // name a commit.
    let read = repo.head().context("reading HEAD")?;
    let branch = read.referent_name().map(|name| name.shorten().to_string());
    let head = read.id().map(|id| id.detach().to_string());
    Ok(Seen {
        common,
        top,
        branch,
        head,
    })
}

/// Every path of `repo`'s worktree held beyond its commits, as `git
/// status --porcelain=v1 --untracked-files=all` shows it and
/// [`crate::profiles::worktrunk::dirty`] reads it: `XY path`, and for a
/// rename or copy `XY new <- old`; the changes first, then the untracked
/// paths, each in the order of their paths. With `ignored`, the ignored
/// paths follow, `!! path`, as `--ignored` adds them.
pub fn dirty(repo: &gix::Repository, ignored: bool) -> Result<Vec<String>> {
    use gix::status::index_worktree::Item as Worktree;
    use gix::status::Item;
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct Entry {
        x: Option<char>,
        y: Option<char>,
        from: Option<BString>,
        conflict: Option<&'static str>,
    }
    let mut changes: BTreeMap<BString, Entry> = BTreeMap::new();
    let mut untracked: Vec<BString> = Vec::new();
    let mut ignores: Vec<BString> = Vec::new();
    let iter = repo
        .status(gix::progress::Discard)?
        .untracked_files(gix::status::UntrackedFiles::Files)
        .dirwalk_options(|o| {
            o.empty_patterns_match_prefix(false)
                .emit_ignored(ignored.then_some(gix::dir::walk::EmissionMode::Matching))
        })
        .into_iter(Vec::<BString>::new())?;
    for item in iter {
        match item? {
            Item::TreeIndex(change) => {
                use gix::diff::index::ChangeRef;
                let (path, x, from) = match change {
                    ChangeRef::Addition { location, .. } => (location.into_owned(), 'A', None),
                    ChangeRef::Deletion { location, .. } => (location.into_owned(), 'D', None),
                    ChangeRef::Modification {
                        location,
                        previous_entry_mode,
                        entry_mode,
                        ..
                    } => {
                        // A file that became a link, or a link a file, is
                        // a change of type; a file that became executable
                        // is a modification, as git shows them.
                        let typed = previous_entry_mode != entry_mode
                            && !(is_file(previous_entry_mode) && is_file(entry_mode));
                        (location.into_owned(), if typed { 'T' } else { 'M' }, None)
                    }
                    ChangeRef::Rewrite {
                        source_location,
                        location,
                        copy,
                        ..
                    } => (
                        location.into_owned(),
                        if copy { 'C' } else { 'R' },
                        Some(source_location.into_owned()),
                    ),
                };
                let entry = changes.entry(path).or_default();
                entry.x = Some(x);
                entry.from = from;
            }
            Item::IndexWorktree(Worktree::Modification {
                rela_path, status, ..
            }) => {
                use gix::status::plumbing::index_as_worktree::{Change, Conflict, EntryStatus};
                let entry = changes.entry(rela_path).or_default();
                match status {
                    EntryStatus::Conflict { summary, .. } => {
                        entry.conflict = Some(match summary {
                            Conflict::BothDeleted => "DD",
                            Conflict::AddedByUs => "AU",
                            Conflict::DeletedByThem => "UD",
                            Conflict::AddedByThem => "UA",
                            Conflict::DeletedByUs => "DU",
                            Conflict::BothAdded => "AA",
                            Conflict::BothModified => "UU",
                        })
                    }
                    EntryStatus::Change(Change::Removed) => entry.y = Some('D'),
                    EntryStatus::Change(Change::Type { .. }) => entry.y = Some('T'),
                    EntryStatus::Change(
                        Change::Modification { .. } | Change::SubmoduleModification(_),
                    ) => entry.y = Some('M'),
                    EntryStatus::IntentToAdd => entry.y = Some('A'),
                    EntryStatus::NeedsUpdate(_) => {}
                }
            }
            Item::IndexWorktree(Worktree::DirectoryContents { entry, .. }) => {
                let mut path = entry.rela_path;
                if matches!(
                    entry.disk_kind,
                    Some(gix::dir::entry::Kind::Directory | gix::dir::entry::Kind::Repository)
                ) {
                    path.push(b'/');
                }
                match entry.status {
                    gix::dir::entry::Status::Untracked => untracked.push(path),
                    gix::dir::entry::Status::Ignored(_) if ignored => ignores.push(path),
                    _ => {}
                }
            }
            Item::IndexWorktree(Worktree::Rewrite { .. }) => {}
        }
    }
    untracked.sort();
    ignores.sort();
    let mut out: Vec<String> = changes
        .into_iter()
        .filter_map(|(path, e)| {
            let xy = match e.conflict {
                Some(xy) => xy.to_string(),
                None if e.x.is_none() && e.y.is_none() => return None,
                None => format!("{}{}", e.x.unwrap_or(' '), e.y.unwrap_or(' ')),
            };
            Some(match e.from {
                Some(from) => format!("{xy} {} <- {}", path.to_str_lossy(), from.to_str_lossy()),
                None => format!("{xy} {}", path.to_str_lossy()),
            })
        })
        .collect();
    out.extend(untracked.iter().map(|p| format!("?? {}", p.to_str_lossy())));
    out.extend(ignores.iter().map(|p| format!("!! {}", p.to_str_lossy())));
    Ok(out)
}

/// Whether an index entry's mode is a file's, executable or not.
fn is_file(mode: gix::index::entry::Mode) -> bool {
    mode == gix::index::entry::Mode::FILE || mode == gix::index::entry::Mode::FILE_EXECUTABLE
}
