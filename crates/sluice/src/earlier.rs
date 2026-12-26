//! What an earlier sluice left of a branch's record: files in the clone and
//! a ref on the branch's remote. This sluice looks only whether they are
//! there, reads none of them, and names the page that gives the reset by hand
//! (`an-upgrade-of-flume-or-sluice-starts-with-no-state@0c7fb686e0dc`).
//!
//! The reset leaves a mark in each of those places ([`mark`]), at which an
//! earlier sluice refuses the branch in its own words and writes nothing.

use std::collections::BTreeSet;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Context, Result};

use crate::profiles::branches::Branches;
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

/// The page that gives the steps of the reset.
const PAGE: &str = "https://sluice.boomdrive.dev/guides/upgrade-to-the-store/";

/// The refs of the records on a remote, each by its branch.
const STATE: &str = "refs/sluice/state/";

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

/// Where an earlier sluice's fetches kept the records of `remote` in the
/// clone.
fn copies(remote: &str) -> String {
    format!("refs/sluice-fetched/{remote}/state/")
}

/// Whether the record of `branch` in the clone holds the mark.
fn is_marked(common: &Path, branch: &str) -> bool {
    let version = std::fs::read(folder(common).join(branch).join(VERSION));
    version.is_ok_and(|version| version == MARK.as_bytes())
}

/// What is said of the records that an earlier sluice left in the clone of
/// `local` and that hold no mark, naming each branch; none where there is
/// none.
pub fn found(local: &LocalRefs) -> Result<Option<String>> {
    let common = local.common_dir()?;
    let mut branches = in_files(&common)?;
    branches.retain(|branch| !is_marked(&common, branch));
    for remote in local.remotes()? {
        let fetched = local.refs_under(&copies(&remote))?;
        branches.extend(fetched.into_iter().map(|(branch, _)| branch));
    }
    branches.sort();
    branches.dedup();
    if branches.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!(
        "{}: holds an earlier sluice's record of {}, and this sluice reads none of it: what was \
         queued there is in no queue now, and {PAGE} gives the steps",
        common.display(),
        branches.join(", ")
    )))
}

/// Says at the terminal, as a command starts the host process or has an
/// older one start afresh, what [`found`] says of the repository that the
/// command runs in. Nothing is said of a folder in no repository, and the
/// host's log says what cannot be read.
pub fn say_at_start() {
    let folder = crate::caller::folder().unwrap_or_default();
    let local = folder.ancestors().find_map(|at| LocalRefs::open(at).ok());
    if let Some(line) = local.and_then(|local| found(&local).ok().flatten()) {
        eprintln!("sluice: {line}");
    }
}

/// `sluice mark-earlier` in the repository that holds `dir`: a mark in each
/// record of an earlier sluice, in the clone and on each remote where one
/// kept its records, or that `names` names, each said on `out`. What else is
/// there stays.
pub fn mark(dir: &Path, names: &[String], programs: &Programs, out: &mut dyn Write) -> Result<i32> {
    let retry = Arc::new(crate::retry::Policy::command());
    let branches = Branches::open_as(dir, None, retry, programs.clone())?;
    mark_through(&branches, names, out)
}

/// The remotes that the default branch's policy names in any of its tables, at
/// each revision of it that the clone holds. One that cannot be read names
/// none, and is said on `out`.
fn named_remotes(branches: &Branches, out: &mut dyn Write) -> Result<BTreeSet<String>> {
    let mut named = BTreeSet::new();
    let Some(default) = branches.default_branch()? else {
        return Ok(named);
    };
    for policy in branches.policies_of(&default)? {
        match policy {
            Ok(policy) => named.extend(policy.branches.into_iter().filter_map(|(_, r)| r.remote)),
            Err(why) => writeln!(
                out,
                "took no remote from a policy that cannot be read: {why:#}"
            )?,
        }
    }
    Ok(named)
}

/// [`mark`] through `branches`. An earlier sluice kept its records on the
/// remotes that the policy names, and fetched them from there: any other
/// remote can be another team's, whose queue a mark would stop, so it is
/// marked only by its name. Each is asked for its records, since a clone
/// made after them holds no copy. One that refuses keeps no other from its
/// marks, and is named at the end.
fn mark_through(branches: &Branches, names: &[String], out: &mut dyn Write) -> Result<i32> {
    let local = branches.local();
    let remotes = local.remotes()?;
    if let Some(name) = names.iter().find(|name| !remotes.contains(name)) {
        bail!("this repository has no remote {name}, and nothing is marked");
    }
    let policy = named_remotes(branches, out)?;
    let common = local.common_dir()?;
    let mut marked = 0;
    for branch in in_files(&common)? {
        let at = mark_files(&common, &branch)?;
        writeln!(out, "marked {}", at.display())?;
        marked += 1;
    }
    let mut refused = Vec::new();
    for remote in remotes {
        let own = policy.contains(&remote) || names.contains(&remote);
        if !own && local.refs_under(&copies(&remote))?.is_empty() {
            writeln!(
                out,
                "left {remote}, which the default branch's policy does not name: if its records \
                 are this repository's own, mark them with sluice mark-earlier {remote}"
            )?;
            continue;
        }
        let listed = branches.on_remote(&remote).and_then(|pushed| {
            let records = pushed.listed(&format!("{STATE}*"))?;
            Ok((pushed, records))
        });
        let (pushed, records) = match listed {
            Ok(listed) => listed,
            Err(why) => {
                refused.push(format!("{remote}: {why:#}"));
                continue;
            }
        };
        let before = refused.len();
        for (name, _) in records {
            let Some(branch) = name.strip_prefix(STATE) else {
                continue;
            };
            match mark_remote(&pushed, branch) {
                Ok(name) => {
                    writeln!(out, "marked {name} on {remote}")?;
                    marked += 1;
                }
                Err(why) => refused.push(format!("{remote}: {why:#}")),
            }
        }
        // As an earlier sluice's own fetch would leave them.
        if refused.len() == before {
            for (branch, _) in local.refs_under(&copies(&remote))? {
                local.delete_ref(&format!("{}{branch}", copies(&remote)))?;
            }
        }
    }
    if !refused.is_empty() {
        bail!(
            "not every record is marked; run sluice mark-earlier again once these answer:\n{}",
            refused.join("\n")
        );
    }
    if marked == 0 {
        writeln!(out, "no earlier sluice's record was found to mark")?;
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
    let name = format!("{STATE}{branch}");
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
    use std::sync::Mutex;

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
    /// from its remote, says that it reads none of it and names the page,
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
                    "{}: holds an earlier sluice's record of bolt/x, main, and this sluice reads \
                     none of it: what was queued there is in no queue now, and \
                     https://sluice.boomdrive.dev/guides/upgrade-to-the-store/ gives the steps",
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

    /// The marks of `sluice mark-earlier <names>` in `repo`, and what it said.
    fn marks(world: &World, repo: &ScratchRepo, names: &[&str]) -> (Result<i32>, String) {
        let retry = Arc::new(crate::retry::Policy::command().recording());
        let branches = Branches::open_as(repo.path(), None, retry, world.programs());
        let branches = branches.unwrap().through(world.remotes.clone());
        let names: Vec<String> = names.iter().map(ToString::to_string).collect();
        let mut out = Vec::new();
        let done = mark_through(&branches, &names, &mut out);
        (done, String::from_utf8(out).unwrap())
    }

    /// A policy whose `main` is on origin.
    const ON_ORIGIN: (&str, &str) = (
        ".config/sluice.toml",
        "[branches.main]\nrequired = [\"#gate\"]\nremote = \"origin\"\n",
    );

    /// record-start's "A clone made after the record": a clone that never
    /// fetched the remote's record of `main` marks it there, past a remote
    /// that refuses, which it names. Once every remote answered, nothing is
    /// said of a record any more.
    #[test]
    fn a_fresh_clone_marks_what_its_remote_holds() {
        crate::in_kit(|kit, _| {
            let world = World::new(&kit, "earlier-fresh", &[ON_ORIGIN]);
            let old = world.clone("a");
            let state = old.commit(&[], &[(HOME, "no JSON")]);
            world.push(&old, &state, "refs/sluice/state/main");

            let away = "https://away.example/o/r.git";
            world.remotes.refuse(away, "fatal: not today");
            let repo = world.clone("b");
            repo.config(&format!("[remote \"away\"]\n\turl = {away}\n"));
            let (done, said) = marks(&world, &repo, &["away"]);
            assert_eq!(said, "marked refs/sluice/state/main on origin\n");
            let why = format!("{:#}", done.unwrap_err());
            assert!(why.contains("away: ") && why.contains("not today"), "{why}");
            assert!(!why.contains("origin"), "{why}");
            let at = world.on_origin("refs/sluice/state/main").unwrap();
            assert_ne!(at, state);

            left(&old, "bolt/x");
            old.set_ref("refs/sluice-fetched/origin/state/main", &state);
            let said = || found(&LocalRefs::open(old.path()).unwrap()).unwrap();
            assert!(said().unwrap().contains("record of bolt/x, main, and"));
            assert_eq!(marks(&world, &old, &[]).0.unwrap(), 0);
            assert_eq!(said(), None);
            assert_eq!(world.on_origin("refs/sluice/state/main"), Some(at));
        })
    }

    /// record-start's "Another team's remote": a remote that no policy names
    /// keeps its record and is named, until it is marked by its name or the
    /// clone holds a record that was fetched from it.
    #[test]
    fn a_remote_that_no_policy_names_keeps_its_record() {
        crate::in_kit(|kit, _| {
            let world = World::new(&kit, "earlier-team", &[ON_ORIGIN]);
            let team = ScratchRepo::new(kit.state(), "earlier-team-upstream");
            let state = team.commit(&[], &[(HOME, "no JSON")]);
            let record = "refs/sluice/state/main";
            team.set_ref(record, &state);
            let held = || {
                LocalRefs::open(team.path())
                    .unwrap()
                    .read_ref(record)
                    .unwrap()
            };
            let clone = |name: &str| {
                let repo = world.clone(name);
                let at = team.path().display();
                repo.config(&format!("[remote \"upstream\"]\n\turl = {at}\n"));
                repo
            };
            let repo = clone("a");
            let (done, said) = marks(&world, &repo, &[]);
            assert_eq!(done.unwrap(), 0);
            assert!(said.contains("sluice mark-earlier upstream"), "{said}");
            assert_eq!(held(), Some(state.clone()));

            assert!(marks(&world, &repo, &["upstraem"]).0.is_err());
            assert_eq!(held(), Some(state.clone()));
            marks(&world, &repo, &["upstream"]).0.unwrap();
            assert_ne!(held(), Some(state.clone()));

            team.set_ref(record, &state);
            let used = clone("b");
            let own = used.commit(&[], &[(HOME, "no JSON")]);
            used.set_ref("refs/sluice-fetched/upstream/state/main", &own);
            marks(&world, &used, &[]).0.unwrap();
            assert_ne!(held(), Some(state));
        })
    }

    /// record-start's "A remote that a pattern names": a remote that the
    /// default branch's policy names for bolts alone is marked in a clone with
    /// no bolt, and a policy that cannot be read is said.
    #[test]
    fn every_table_of_the_default_branchs_policy_names_its_remote() {
        crate::in_kit(|kit, _| {
            let bolts = "[branches.main]\nrequired = [\"#gate\"]\n\n\
                         [branches.\"bolt/*\"]\nrequired = [\"#gate\"]\nremote = \"origin\"\n";
            let world = World::new(&kit, "earlier-bolts", &[(ON_ORIGIN.0, bolts)]);
            let repo = world.clone("a");
            let state = repo.commit(&[], &[(HOME, "no JSON")]);
            world.push(&repo, &state, "refs/sluice/state/bolt/x");
            let (done, said) = marks(&world, &repo, &[]);
            assert_eq!(done.unwrap(), 0);
            assert_eq!(said, "marked refs/sluice/state/bolt/x on origin\n");

            let world = World::new(&kit, "earlier-unread", &[(ON_ORIGIN.0, "no TOML")]);
            let (_, said) = marks(&world, &world.clone("a"), &[]);
            assert!(said.contains("a policy that cannot be read: "), "{said}");
            assert!(said.contains("sluice mark-earlier origin"), "{said}");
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
