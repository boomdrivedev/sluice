//! What an earlier sluice left of a branch's record: files in the clone and
//! a ref on the branch's remote. This sluice looks only whether they are
//! there, reads none of them, and names the notes of its version, which give
//! the reset by hand
//! (`an-upgrade-of-flume-or-sluice-starts-with-no-state@0c7fb686e0dc`).
//!
//! The reset leaves a mark in each of those places ([`mark`]), at which an
//! earlier sluice refuses the branch in its own words and writes nothing.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::profiles::local_refs::LocalRefs;
use crate::profiles::pushed_refs::PushedRefs;
use crate::programs::Programs;

/// The file that each record in the clone has.
const RECORD: &str = "branch.json";

/// The file of a record in the clone that an earlier sluice reads before
/// all else.
const VERSION: &str = "version";

/// The file of a record on a remote that an earlier sluice reads before all
/// else.
const HOME: &str = "home.json";

/// What an earlier sluice says where it refuses a branch at a mark.
const MARK: &str = "a newer sluice keeps this branch: take a newer version of sluice";

/// Where each version's notes are.
const NOTES: &str = "https://github.com/boomdrivedev/sluice/releases";

/// The folder of the records in the clone whose common folder is `common`.
fn folder(common: &Path) -> PathBuf {
    common.join("sluice")
}

/// The branches that an earlier sluice left a record of in the clone, by the
/// files' names alone.
fn in_files(common: &Path) -> Result<Vec<String>> {
    let root = folder(common);
    let mut found = Vec::new();
    let mut folders = vec![root.clone()];
    while let Some(dir) = folders.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(e).with_context(|| format!("listing {}", dir.display())),
        };
        for entry in entries {
            let entry = entry.with_context(|| format!("listing {}", dir.display()))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            // What begins with a dot is of runs and places, never a branch's.
            if name.starts_with('.') || !entry.file_type()?.is_dir() {
                continue;
            }
            let path = entry.path();
            if path.join(RECORD).exists() {
                let branch = path.strip_prefix(&root)?.to_string_lossy();
                found.push(branch.replace(std::path::MAIN_SEPARATOR, "/"));
            }
            folders.push(path);
        }
    }
    found.sort();
    Ok(found)
}

/// The branches whose record on `remote` an earlier sluice fetched to the
/// clone, by the refs' names alone.
fn fetched(local: &LocalRefs, remote: &str) -> Result<Vec<String>> {
    let refs = local.refs_under(&format!("refs/sluice-fetched/{remote}/state/"))?;
    Ok(refs.into_iter().map(|(branch, _)| branch).collect())
}

/// What the host's log says of the records that an earlier sluice left in
/// the clone of `local`; none where there is none.
pub fn found(local: &LocalRefs) -> Result<Option<String>> {
    let common = local.common_dir()?;
    let mut branches = in_files(&common)?;
    for remote in local.remotes()? {
        branches.extend(fetched(local, &remote)?);
    }
    branches.sort();
    branches.dedup();
    let named = match branches.as_slice() {
        [] => return Ok(None),
        [one] => one.clone(),
        [first, rest @ ..] => format!("{first} and {} more", rest.len()),
    };
    let version = crate::version::own().map_or("this version".into(), |v| format!("sluice {v}"));
    Ok(Some(format!(
        "{}: holds an earlier sluice's record of {named}, and this sluice reads none of it: \
         the notes of {version} give the reset by hand, {NOTES}",
        common.display()
    )))
}

/// `sluice mark-earlier` in the repository that holds `dir`: a mark in each
/// place where the clone shows a record of an earlier sluice, each said on
/// `out`. What else is there stays.
pub fn mark(dir: &Path, programs: &Programs, out: &mut dyn Write) -> Result<i32> {
    let local = LocalRefs::open(dir)?;
    let common = local.common_dir()?;
    let mut marked = 0;
    for branch in in_files(&common)? {
        let at = mark_files(&common, &branch)?;
        writeln!(out, "marked {}", at.display())?;
        marked += 1;
    }
    for remote in local.remotes()? {
        let branches = fetched(&local, &remote)?;
        if branches.is_empty() {
            continue;
        }
        let pushed = PushedRefs::open(dir, &remote, programs.clone())?;
        for branch in branches {
            let name = mark_remote(&pushed, &branch)?;
            writeln!(out, "marked {name} on {remote}")?;
            marked += 1;
        }
    }
    if marked == 0 {
        writeln!(out, "no earlier sluice's record is here")?;
    }
    Ok(0)
}

/// The mark in the clone's record of `branch`: the file where it is.
fn mark_files(common: &Path, branch: &str) -> Result<PathBuf> {
    let at = folder(common).join(branch).join(VERSION);
    std::fs::write(&at, MARK).with_context(|| format!("writing {}", at.display()))?;
    Ok(at)
}

/// The mark in the record of `branch` on the remote of `pushed`, in place of
/// the record: the ref where it is. It is one commit, whoever leaves it.
fn mark_remote(pushed: &PushedRefs, branch: &str) -> Result<String> {
    let name = format!("refs/sluice/state/{branch}");
    let home = serde_json::json!({ "state": MARK }).to_string();
    let local = pushed.local();
    let rev = local.root_commit(HOME, home.as_bytes(), &format!("sluice: {MARK}\n"))?;
    let spec = format!("+{rev}:{name}");
    if let Some(why) = pushed.push(None, &spec, &name, Some(rev.as_str()))?.why() {
        bail!("pushing {name} to {} failed: {why}", pushed.remote());
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::profiles::pushed_refs::fake::World;
    use crate::profiles::{Bound, Stores, Tokens};
    use crate::scratch_repo::ScratchRepo;

    const POLICY: (&str, &str) = (
        ".config/sluice.toml",
        "[branches.main]\nrequired = [\"#gate\"]\n",
    );

    /// A record of `branch` in the clone `repo` that no sluice can parse.
    fn left(repo: &ScratchRepo, branch: &str) -> PathBuf {
        let dir = repo.git_dir().join("sluice").join(branch);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(RECORD), "no JSON").unwrap();
        std::fs::write(dir.join(VERSION), "41\n").unwrap();
        dir
    }

    /// record-start's "An earlier record": the first binding of a clone that
    /// holds an earlier sluice's record of `main`, in its files and fetched
    /// from its remote, says that it reads none of it and names the notes,
    /// and no later one says it again. The branch starts with no state, and
    /// the files stay as they were.
    #[test]
    fn an_earlier_record_is_named_and_never_read() {
        crate::in_kit(|kit, programs| {
            let world = World::new(&kit, "earlier-record", &[POLICY]);
            let repo = world.clone("a");
            let dir = left(&repo, "main");
            left(&repo, "bolt/x");
            let state = repo.commit(&[], &[(HOME, "no JSON")]);
            repo.set_ref("refs/sluice-fetched/origin/state/main", &state);

            let host = kit.state().join("host");
            std::fs::create_dir_all(&host).unwrap();
            let said = Arc::new(Mutex::new(Vec::new()));
            let log = said.clone();
            let spoken = sluice_store::drive::SPOKEN;
            let stores = Stores::new(&host, kit.tasks(), spoken, crate::store_build())
                .saying(move |line| log.lock().unwrap().push(line.to_string()));
            let stores = Arc::new(stores);
            let bind = || {
                Bound::open_holding(
                    repo.path(),
                    std::env::current_exe().unwrap(),
                    crate::instance::Instance::from_file(None, 1).unwrap(),
                    Arc::new(crate::retry::Policy::command()),
                    &Tokens::default(),
                    Some(&stores),
                    &programs,
                )
                .unwrap()
            };
            let bound = bind();
            bind();
            let common = std::fs::canonicalize(repo.git_dir()).unwrap();
            assert_eq!(
                *said.lock().unwrap(),
                [format!(
                    "{}: holds an earlier sluice's record of bolt/x and 1 more, and this sluice \
                     reads none of it: the notes of this version give the reset by hand, \
                     https://github.com/boomdrivedev/sluice/releases",
                    common.display()
                )]
            );
            assert!(bound.state.branches().unwrap().is_empty());
            assert_eq!(bound.state.read("main").unwrap().version, 0);
            assert_eq!(bound.state.next_number("main").unwrap().number, 1);
            let kept = |file: &str| std::fs::read_to_string(dir.join(file)).unwrap();
            assert_eq!(
                (kept(RECORD), kept(VERSION)),
                ("no JSON".into(), "41\n".into())
            );
        })
    }

    /// A clone with no record of an earlier sluice's has nothing said of it:
    /// what runs and places keep beside them is no record.
    #[test]
    fn a_clone_with_no_earlier_record_has_nothing_said() {
        crate::in_kit(|kit, _| {
            let world = World::new(&kit, "earlier-none", &[POLICY]);
            let repo = world.clone("a");
            let runs = repo.git_dir().join("sluice/.runs/one");
            std::fs::create_dir_all(&runs).unwrap();
            std::fs::write(runs.join(RECORD), "a run's").unwrap();
            assert_eq!(found(&LocalRefs::open(repo.path()).unwrap()).unwrap(), None);
        })
    }

    /// record-start's "An older sluice on another host": the marks, by their
    /// places and bytes, at which an earlier sluice refuses a branch. Its code
    /// is not in this tree, so what it does is cited, as of `b9e32d141`:
    ///
    /// - `crates/sluice/src/profiles/local_files.rs`, `read_version`: each
    ///   read and write of a record in files parses `<common>/sluice/
    ///   <branch>/version` as a number first, and fails with what the file
    ///   holds: `<path>/version holds "<the mark>"`.
    /// - `crates/sluice/src/profiles/remote_refs.rs`, `fetched_home`: each
    ///   lock, read and write of a branch parses `home.json` of
    ///   `refs/sluice/state/<branch>`, as fetched, first (`records.rs`,
    ///   `find_route`). Its `state` is `open`, `moving` or `closed`
    ///   (`HomeState` in `sluice-core/src/records.rs`), and any other fails
    ///   with ``reading <branch>'s home.json on <remote>: unknown variant
    ///   `<the mark>` ``.
    #[test]
    fn an_older_sluice_refuses_at_the_mark() {
        crate::in_kit(|kit, _| {
            let world = World::new(&kit, "earlier-mark", &[POLICY]);
            let repo = world.clone("a");
            let dir = left(&repo, "bolt/x");
            let common = std::fs::canonicalize(repo.git_dir()).unwrap();
            assert_eq!(in_files(&common).unwrap(), ["bolt/x"]);
            mark_files(&common, "bolt/x").unwrap();
            let version = std::fs::read_to_string(dir.join("version")).unwrap();
            assert_eq!(
                version,
                "a newer sluice keeps this branch: take a newer version of sluice"
            );
            assert!(version.trim().parse::<u64>().is_err());

            // The remote's record goes, whatever it held.
            let state = repo.commit(&[], &[("version", "41\n"), ("branch.json", "{}")]);
            world.push(&repo, &state, "refs/sluice/state/bolt/x");
            let pushed = world.pushed(&repo);
            for _ in 0..2 {
                mark_remote(&pushed, "bolt/x").unwrap();
            }
            let at = world.on_origin("refs/sluice/state/bolt/x").unwrap();
            let origin = LocalRefs::open(world.origin.path()).unwrap();
            let files = origin.tree_files(at.as_str()).unwrap();
            let files: Vec<(&str, &[u8])> = files
                .iter()
                .map(|(name, (_, bytes))| (name.as_str(), bytes.as_slice()))
                .collect();
            let home: &[u8] = b"{\"state\":\"a newer sluice keeps this branch: \
                take a newer version of sluice\"}";
            assert_eq!(files, [("home.json", home)]);
        })
    }
}
