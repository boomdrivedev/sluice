//! `sluice host` judges the transaction that branch protection's hook
//! sends, and writes each refused write (`the-git-hook-asks-sluice-host`;
//! `reads-go-through-the-resident@69134e5825d7`,
//! `residents-do-the-network-and-git-work@a2d68cf95ffe`).
//!
//! The connection's task answers it before any read or change, from the
//! state that the host keeps: one call on the pool for blocking work binds
//! the repository git names for guarding, judges each line by the branch's
//! ref on the host and its policy, and writes each refusal under the
//! branch's lock. It waits for no round and no reading, so a round that
//! holds the repository holds no commit.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use sluice_core::{Sluice, SystemClock};
use sluice_seams::Spelling;

use super::doors::Own;
use super::index::{identity, Identity};
use super::protocol::Output;
use super::Hosting;
use crate::exec::Host as _;
use crate::profiles::git_read::common_unopened;
use crate::protect::Asker;

/// The folder git names: `folder`, where git ran the hook, joined with
/// its `GIT_DIR` where it set one.
pub fn named(folder: &Path, git_dir: Option<&Path>) -> PathBuf {
    match git_dir {
        Some(d) if !d.as_os_str().is_empty() => folder.join(d),
        _ => folder.to_path_buf(),
    }
}

/// Whether any line of the transaction `lines` updates a branch, on whatever
/// file system its repository is: one that updates none is let go with nothing
/// bound.
fn names_a_branch(lines: &str) -> bool {
    lines
        .lines()
        .filter_map(|l| l.split(' ').nth(2))
        .any(|name| Spelling::Letters.branch(name).is_some())
}

/// The hook's transaction, each word of it the asker's own.
pub(crate) struct Asked {
    pub folder: PathBuf,
    pub git_dir: Option<PathBuf>,
    pub by: String,
    pub lines: String,
}

/// A repository to judge.
struct Found {
    /// Where it is opened.
    at: PathBuf,
    /// The common git directory that the host knows it by, whose records it
    /// has, where a run asked at its door: a run that renames a repository
    /// names no records.
    known: Option<PathBuf>,
}

/// The path at which the repository `id` is judged, which was found at `found`
/// and which the host knows at `known`: the host's own while the repository
/// is there, so one repository is one in every record, and `found` where it
/// was renamed.
fn at_its_path(id: Identity, known: PathBuf, found: &Path) -> Found {
    let at = match identity(&known) {
        Ok(at) if at == id => known.clone(),
        _ => found.to_path_buf(),
    };
    Found {
        at,
        known: Some(known),
    }
}

/// The answer for a transaction that was not judged for `why`: refused at a
/// sandboxed run's door, `sandboxed`, or where the host process had no
/// descriptor to read it with, and let go otherwise
/// ([`crate::protect::unjudged`]).
fn unjudged(why: &anyhow::Error, sandboxed: bool) -> Output {
    let (said, code) = crate::protect::unjudged(why, sandboxed);
    Output {
        stdout: String::new(),
        stderr: vec![said],
        code,
        pass: None,
    }
}

/// Answer the hook's `reference-transaction`: its refusal's words on
/// standard error, and the exit, 0 or 1. Where it came by a sandboxed run's
/// door, `own` is the repository that the door is bound to. That one is
/// judged, and so is each that this host has a queue for, wherever it lies
/// (`a-session-submits-a-head-and-never-moves-a-branch@45520757d788`), found
/// among those that the host has served with none of its files read. Each is
/// known by what its folder is, never by the path that was asked: a folder has
/// more than one, and a run may rename one that it can write. A transaction of any
/// other goes, unjudged and unrecorded: sluice lands on no such repository
/// here.
pub(crate) async fn answer(
    hosting: &Arc<Hosting>,
    asked: Asked,
    asker: Asker,
    own: Option<Arc<Own>>,
) -> Output {
    let (held, listing) = (hosting.clone(), hosting.clone());
    let (output, line) = answered(
        &hosting.connected,
        asked,
        own,
        move |id| listing.seen.finds(&listing.index(), id),
        move |found, by, lines| judge(&held, found, by, lines, asker),
    )
    .await;
    if let Some(line) = line {
        super::log(&line);
    }
    output
}

/// [`answer`], and the host's log line of it, `None` for a transaction that
/// goes unjudged at a door: each other one that names a branch judged by
/// `judge` as a core call of `tasks`, with no wait for a round or a reading.
/// `served` gives the path at which this host serves a repository, by what its
/// common git directory is, `None` for one that it has no queue for, and is
/// asked at a door alone. Where it cannot say, or no repository is found, the
/// transaction at a door is refused, since it may be of one that this host
/// serves. So is one of a repository that it does not know, at a door that
/// opened while it could not read which it serves. A panic of the judgment is
/// said to the hook as a transaction it cannot read is: let go, but refused at
/// a door (`the-protection-passes-what-it-cannot-read-said-once`). The line names the
/// repository as the host found it, at a door by the path that the host knows
/// it at, and holds none of `asked`'s words.
async fn answered(
    tasks: &weir_resident::tasks::Tasks,
    asked: Asked,
    own: Option<Arc<Own>>,
    served: impl FnOnce(Identity) -> anyhow::Result<Option<PathBuf>> + Send + 'static,
    judge: impl FnOnce(&Found, &str, &str) -> Output + Send + 'static,
) -> (Output, Option<String>) {
    let began = std::time::Instant::now();
    let sandboxed = own.is_some();
    let (output, of) = match names_a_branch(&asked.lines) {
        false => (Output::default(), Some("one of no branch".to_string())),
        true => tasks
            .core_caught(move |_| {
                let dir = named(&asked.folder, asked.git_dir.as_deref());
                let common = common_unopened(&dir);
                let named = |at: &Path| format!("{:?}", at.display().to_string());
                let asked_at = |at| Found { at, known: None };
                let (found, of) = match (own, &common) {
                    (None, Ok(common)) => (asked_at(dir), named(common)),
                    (None, Err(_)) => (
                        asked_at(dir),
                        "a folder that holds no repository".to_string(),
                    ),
                    // The repository that was found is judged, and what was
                    // asked is not opened a second time.
                    (Some(own), Ok(common)) => {
                        let known = identity(common).map_err(Into::into).and_then(|id| {
                            let at = match id == own.id {
                                true => Some(own.common.clone()),
                                false => served(id)?,
                            };
                            anyhow::Ok(at.map(|at| (id, at)))
                        });
                        match known {
                            Ok(Some((id, at))) => {
                                let of = named(&at);
                                (at_its_path(id, at, common), of)
                            }
                            Ok(None) if own.all_known => return (Output::default(), None),
                            Ok(None) => {
                                let why = anyhow::anyhow!(
                                    "its list of repositories did not read as this run began, \
                                     and it does not know this one"
                                );
                                let of = "one of a repository that the host does not know";
                                return (unjudged(&why, sandboxed), Some(of.to_string()));
                            }
                            Err(e) => {
                                let of = "one whose repository the host cannot look up";
                                return (unjudged(&e, sandboxed), Some(of.to_string()));
                            }
                        }
                    }
                    (Some(_), Err(e)) => {
                        let of = "one of a repository that cannot be read".to_string();
                        return (unjudged(e, sandboxed), Some(of));
                    }
                };
                (judge(&found, &asked.by, &asked.lines), Some(of))
            })
            .await
            .unwrap_or_else(|panicked| {
                let output = unjudged(
                    &anyhow::anyhow!("the judgment ended: {panicked}"),
                    sandboxed,
                );
                (output, Some("one whose judgment ended".to_string()))
            }),
    };
    let line = of.map(|of| {
        format!(
            "sluice host: reference transaction, {of}: {} in {} ms",
            match output.code {
                0 => "let go",
                _ => "refused",
            },
            began.elapsed().as_millis()
        )
    });
    (output, line)
}

/// The core call: bind `found` for guarding as the
/// host holds it, judge `lines`, write each refusal, and give what it said
/// and its exit. A repository it cannot bind is let go, said once, as a
/// transaction it cannot read is
/// (`the-protection-passes-what-it-cannot-read-said-once`), but at a sandboxed
/// run's door or where it has no descriptor to read it with.
fn judge(hosting: &Hosting, found: &Found, by: &str, lines: &str, asker: Asker) -> Output {
    let (code, stderr) = crate::telemetry::capturing(|| {
        let program = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("sluice"));
        let bound = match crate::profiles::Bound::guarding(
            &found.at,
            found.known.as_deref(),
            program,
            Arc::new(crate::retry::Policy::command().recording_where_set()),
            &hosting.tokens,
            &hosting.stores,
            &hosting.programs,
        )
        // For want of a descriptor the repository bound can be one above.
        .and_then(|bound| {
            crate::descriptors::left()?;
            Ok(bound)
        }) {
            Ok(bound) => bound,
            Err(e) => {
                let (said, code) = crate::protect::unjudged(&e, asker.sandboxed);
                crate::telemetry::say(&said);
                return code;
            }
        };
        let s = Sluice::new(bound.seams(), &SystemClock)
            .as_peer(bound.peer())
            .guarding();
        crate::protect::judged(&s, &bound, lines, by, asker)
    });
    Output {
        stdout: String::new(),
        stderr,
        code,
        pass: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hook's transaction `lines` of `git commit`, run in `folder`.
    fn asked(folder: impl Into<PathBuf>, git_dir: Option<&Path>, lines: &str) -> Asked {
        Asked {
            folder: folder.into(),
            git_dir: git_dir.map(Path::to_path_buf),
            by: "git commit".to_string(),
            lines: lines.to_string(),
        }
    }

    /// The hook judges the repository git names: the folder git ran in, or
    /// `GIT_DIR` there.
    #[test]
    fn the_folder_is_the_one_git_names() {
        assert_eq!(named(Path::new("/w/x"), None), PathBuf::from("/w/x"));
        assert_eq!(
            named(Path::new("/w/x"), Some(Path::new(".git"))),
            PathBuf::from("/w/x/.git")
        );
        assert_eq!(
            named(Path::new("/w/x"), Some(Path::new("/r.git"))),
            PathBuf::from("/r.git")
        );
        assert_eq!(
            named(Path::new("/w/x"), Some(Path::new(""))),
            PathBuf::from("/w/x")
        );
    }

    /// A transaction that updates no branch binds nothing.
    #[test]
    fn a_transaction_of_no_branch_is_let_go() {
        let zero = "0".repeat(40);
        assert!(!names_a_branch(&format!("{zero} a refs/tags/v1\n")));
        assert!(!names_a_branch(&format!("{zero} a HEAD\n")));
        assert!(names_a_branch(&format!("{zero} a refs/heads/main\n")));
        assert!(names_a_branch(&format!("{zero} a refs/Heads/main\n")));
    }

    /// A judgment that panics is said to the hook, which lets its
    /// transaction go, and the host judges the next transaction: the panic
    /// ends its own judgment alone.
    #[test]
    fn a_judgment_that_panics_is_said_and_the_next_is_judged() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let zero = "0".repeat(40);
            let lines = format!("{zero} {} refs/heads/unit/s\n", "1".repeat(40));
            let (ended, _) = answered(
                kit.tasks(),
                asked("/host/held", None, &lines),
                None,
                |_| panic!("looked up"),
                |_, _, _| panic!("a record the judgment cannot read"),
            )
            .await;
            assert_eq!(ended.code, 0, "the hook lets the transaction go");
            assert_eq!(
                ended.stderr,
                vec![crate::protect::unread(&anyhow::anyhow!(
                    "the judgment ended: the core call panicked: a record the judgment cannot read"
                ))]
            );
            let (next, _) = answered(
                kit.tasks(),
                asked("/host/held", None, &lines),
                None,
                |_| panic!("looked up"),
                |_, _, _| Output {
                    code: 1,
                    ..Output::default()
                },
            )
            .await;
            assert_eq!(next.code, 1, "the next transaction is judged");
        });
    }

    /// A repository in the kit's folder `name`, with a linked worktree beside
    /// it, `<name>-w`; its common git directory.
    fn repository(state: &Path, name: &str) -> PathBuf {
        let common = state.join(name);
        gix::init_bare(&common).unwrap();
        let own = common.join("worktrees/w");
        let tree = state.join(format!("{name}-w"));
        std::fs::create_dir_all(&own).unwrap();
        std::fs::create_dir_all(&tree).unwrap();
        let written = [
            (own.join("HEAD"), "ref: refs/heads/w\n".to_string()),
            (own.join("commondir"), "../..\n".to_string()),
            (
                own.join("gitdir"),
                format!("{}\n", tree.join(".git").display()),
            ),
            (tree.join(".git"), format!("gitdir: {}\n", own.display())),
        ];
        for (at, text) in written {
            std::fs::write(at, text).unwrap();
        }
        common
    }

    /// At a sandboxed run's door a transaction of the run's own repository is
    /// judged, from a worktree of it wherever that lies as from the repository
    /// itself. So is one of a repository that this host has a queue for, in the
    /// run's own checkout too. One of any other repository goes and never
    /// reaches the judgment or the host's log, wherever it lies and whatever it
    /// updates, one that gix cannot open too; one whose repository cannot be
    /// found or looked up, or whose judgment ends, is refused, saying why. Each
    /// is known by what it is: by another path to it, and by the name that a run
    /// gave it since its door opened. At the common socket, where an open run
    /// asks, each repository's is judged and none is looked up.
    #[test]
    fn a_runs_door_judges_its_own_repository_and_each_that_the_host_lands_on() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let state = std::fs::canonicalize(kit.state()).unwrap();
            let own = repository(&state, "own.git");
            let other = repository(&state, "other.git");
            // As a test makes one in its checkout's own folder.
            std::fs::create_dir_all(state.join("own.git-w/target")).unwrap();
            let made = repository(&state.join("own.git-w/target"), "made.git");
            // One that the host has a queue for, cloned there too.
            let landed = repository(&state.join("own.git-w/target"), "landed.git");
            // A worktree of the run's own repository beside it.
            let ours = state.join("own.git-w/target/ours");
            std::fs::create_dir_all(&ours).unwrap();
            let at = format!("gitdir: {}\n", own.join("worktrees/w").display());
            std::fs::write(ours.join(".git"), at).unwrap();
            let zero = "0".repeat(40);
            let line = |name: &str| format!("{zero} {} {name}\n", "1".repeat(40));
            let (branch, tag) = (line("refs/heads/unit/s"), line("refs/tags/v1"));
            let tree = |name: &str| state.join(format!("{name}-w"));
            let door = Some(Arc::new(Own::at(&own, true).unwrap()));
            let queued = identity(&landed).unwrap();
            let gitdir = own.join("worktrees/w");
            for (folder, git_dir, lines, only, judged) in [
                (own.clone(), None, &branch, &door, true),
                (tree("own.git"), None, &branch, &door, true),
                (tree("own.git"), Some(gitdir), &branch, &door, true),
                (ours.clone(), None, &branch, &door, true),
                (own.clone(), None, &tag, &door, false),
                (other.clone(), None, &branch, &door, false),
                (other.clone(), None, &tag, &door, false),
                (tree("other.git"), None, &branch, &door, false),
                // What git names decides, not where it ran.
                (own.clone(), Some(other.clone()), &branch, &door, false),
                (other.clone(), Some(own.clone()), &branch, &door, true),
                (made.clone(), None, &branch, &door, false),
                (landed.clone(), None, &branch, &door, true),
                (landed.clone(), None, &tag, &door, false),
                (own.clone(), Some(landed.clone()), &branch, &door, true),
                (
                    state.join("own.git-w/target/landed.git-w"),
                    None,
                    &branch,
                    &door,
                    true,
                ),
                (own.clone(), None, &branch, &None, true),
                (other.clone(), None, &branch, &None, true),
            ] {
                let seen = Arc::new(std::sync::Mutex::new(None));
                let saw = seen.clone();
                let at = format!("{}, {git_dir:?}: {lines}", folder.display());
                let (serves, at_door) = (landed.clone(), only.is_some());
                let (output, line) = answered(
                    kit.tasks(),
                    asked(&folder, git_dir.as_deref(), lines),
                    only.clone(),
                    move |id| {
                        assert!(at_door, "looked up at the common socket");
                        Ok((id == queued).then_some(serves))
                    },
                    move |found, _, _| {
                        *saw.lock().unwrap() = Some(found.at.clone());
                        Output {
                            code: 1,
                            ..Output::default()
                        }
                    },
                )
                .await;
                assert_eq!(output.code, i32::from(judged), "{at}");
                assert!(output.stderr.is_empty(), "{at}: {:?}", output.stderr);
                // At a door it is the repository found that is judged.
                let asked = named(&folder, git_dir.as_deref());
                let judges = match only {
                    Some(_)
                        if asked.starts_with(state.join("own.git-w/target/landed.git"))
                            || asked.ends_with("landed.git-w") =>
                    {
                        landed.clone()
                    }
                    Some(own) => own.common.clone(),
                    None => asked,
                };
                assert_eq!(*seen.lock().unwrap(), judged.then_some(judges), "{at}");
                // The host's log names the repository that it judged, and
                // never the command.
                match line {
                    Some(line) if judged => {
                        assert!(line.contains(".git\""), "{line}");
                        assert!(!line.contains("git commit"), "{line}");
                    }
                    Some(line) => assert!(line.contains("of no branch"), "{line}"),
                    None => assert!(!judged && *lines == branch, "{at}"),
                }
            }
            let (output, line) = answered(
                kit.tasks(),
                asked(state.join("gone"), None, &branch),
                door.clone(),
                |_| panic!("looked up"),
                |_, _, _| panic!("judged"),
            )
            .await;
            let refused = |output: &Output, why: &str| {
                assert_eq!(output.code, 1, "{output:?}");
                assert_eq!(output.stderr.len(), 1, "{output:?}");
                let said = &output.stderr[0];
                assert!(said.contains("cannot judge this write"), "{said}");
                assert!(said.contains(why), "{said}");
            };
            refused(&output, "");
            assert!(line.unwrap().contains("cannot be read"));
            // The host's list does not read: a write that may be of one on it is
            // refused, and the run's own repository is judged without it.
            for (folder, listed) in [(&other, true), (&own, false)] {
                let (output, line) = answered(
                    kit.tasks(),
                    asked(folder, None, &branch),
                    door.clone(),
                    |_| anyhow::bail!("the list does not read"),
                    |_, _, _| Output {
                        code: 7,
                        ..Output::default()
                    },
                )
                .await;
                match listed {
                    true => refused(&output, "the list does not read"),
                    false => assert_eq!((output.code, output.stderr.len()), (7, 0)),
                }
                assert_eq!(line.unwrap().contains("cannot look up"), listed);
            }
            let (output, _) = answered(
                kit.tasks(),
                asked(&own, None, &branch),
                door.clone(),
                |_| panic!("looked up"),
                |_, _, _| panic!("a record the judgment cannot read"),
            )
            .await;
            refused(&output, "a record the judgment cannot read");
            // The host did not know each that it serves as the door opened: one
            // that it does not know now may be one that the run renamed.
            let unlisted = Some(Arc::new(Own::at(&own, false).unwrap()));
            for (folder, code) in [(&other, 1), (&own, 7)] {
                let (output, _) = answered(
                    kit.tasks(),
                    asked(folder, None, &branch),
                    unlisted.clone(),
                    |_| Ok(None),
                    |_, _, _| Output {
                        code: 7,
                        ..Output::default()
                    },
                )
                .await;
                match code {
                    1 => refused(&output, "did not read as this run began"),
                    _ => assert_eq!((output.code, output.stderr.len()), (code, 0)),
                }
            }
            // A repository whose objects lie elsewhere is known by itself, in
            // the run's own checkout too, and by a worktree of it.
            std::fs::remove_dir_all(made.join("objects")).unwrap();
            for folder in [&made, &state.join("own.git-w/target/made.git-w")] {
                let (output, line) = answered(
                    kit.tasks(),
                    asked(folder, None, &branch),
                    door.clone(),
                    |_| Ok(None),
                    |_, _, _| panic!("judged"),
                )
                .await;
                assert_eq!((output, line), (Output::default(), None));
            }
            // A repository whose configuration does not read is known all the
            // same: one that the host does not serve goes, and the run's own
            // reaches the judgment, which says what it cannot read.
            for (folder, code) in [(&other, 0), (&own, 7)] {
                std::fs::write(folder.join("config"), "[core\n").unwrap();
                assert!(crate::profiles::git_read::open(folder).is_err());
                let (output, _) = answered(
                    kit.tasks(),
                    asked(folder, None, &branch),
                    door.clone(),
                    |_| Ok(None),
                    |_, _, _| Output {
                        code: 7,
                        ..Output::default()
                    },
                )
                .await;
                assert_eq!((output.code, output.stderr.len()), (code, 0));
            }
        });
    }

    /// A repository is the run's own, or one that the host serves, by whatever
    /// path it is asked about. By another path to it, a link or on macOS the
    /// one through its volume, it is judged at the path that the host knows; once
    /// renamed, at the one that it has now, and the host's log names it by the
    /// first.
    #[test]
    fn a_runs_door_knows_a_repository_by_any_path_to_it() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let state = std::fs::canonicalize(kit.state()).unwrap();
            let lines = format!("{} {} refs/heads/unit/s\n", "0".repeat(40), "1".repeat(40));
            for name in ["own.git", "landed.git"] {
                let known = repository(&state, name);
                let id = identity(&known).unwrap();
                let own = match name {
                    "own.git" => known.clone(),
                    _ => repository(&state, "another.git"),
                };
                let door = Some(Arc::new(Own::at(&own, true).unwrap()));
                let link = state.join(format!("link-{name}"));
                std::os::unix::fs::symlink(&known, &link).unwrap();
                let mut paths = vec![(link, known.clone())];
                if cfg!(target_os = "macos") {
                    let volume = Path::new("/System/Volumes/Data");
                    let through = volume.join(known.strip_prefix("/").unwrap());
                    assert_eq!(identity(&through).unwrap(), id, "one folder");
                    assert_ne!(std::fs::canonicalize(&through).unwrap(), known);
                    paths.push((through, known.clone()));
                }
                let aside = state.join(format!("aside-{name}"));
                paths.push((aside.clone(), aside.clone()));
                for (git_dir, at) in paths {
                    if git_dir == aside {
                        std::fs::rename(&known, &aside).unwrap();
                    }
                    let (seen, serves) = (Arc::new(std::sync::Mutex::new(None)), known.clone());
                    let saw = seen.clone();
                    let (output, line) = answered(
                        kit.tasks(),
                        asked(&state, Some(&git_dir), &lines),
                        door.clone(),
                        move |of| Ok((of == id).then_some(serves)),
                        move |found, _, _| {
                            *saw.lock().unwrap() = Some((found.at.clone(), found.known.clone()));
                            Output {
                                code: 1,
                                ..Output::default()
                            }
                        },
                    )
                    .await;
                    assert_eq!(output.code, 1, "{}", git_dir.display());
                    // Its records are those of the one that the host knows.
                    let judged = Some((at, Some(known.clone())));
                    assert_eq!(*seen.lock().unwrap(), judged, "{}", git_dir.display());
                    let line = line.expect("judged");
                    let named = format!("{:?}", known.display().to_string());
                    assert!(line.contains(&named), "{line}");
                }
            }
        });
    }

    /// A host process with no descriptor left refuses a write at a door in the
    /// run's own repository, in one that it serves and in any other, since it
    /// cannot tell which it is, and lets none of them go; with descriptors
    /// again it judges the first. The bound is this process's, which runs this
    /// test alone.
    #[test]
    fn a_door_lets_no_write_go_for_want_of_a_descriptor() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let state = std::fs::canonicalize(kit.state()).unwrap();
            let own = repository(&state, "own.git");
            let other = repository(&state, "other.git");
            let door = Some(Arc::new(Own::at(&own, true).unwrap()));
            let lines = format!("{} {} refs/heads/unit/s\n", "0".repeat(40), "1".repeat(40));
            let ask = |folder: &Path| {
                answered(
                    kit.tasks(),
                    asked(folder, None, &lines),
                    door.clone(),
                    |_| Ok(None),
                    |_, _, _| Output {
                        code: 7,
                        ..Output::default()
                    },
                )
            };
            // Judged once first, so what the judgment starts is started.
            assert_eq!(ask(&own).await.0.code, 7);
            let (soft, hard) = rlimit::getrlimit(rlimit::Resource::NOFILE).unwrap();
            // Each open file stays, and none past it opens.
            rlimit::setrlimit(rlimit::Resource::NOFILE, 3, hard).unwrap();
            let (of_own, of_other) = (ask(&own).await, ask(&other).await);
            rlimit::setrlimit(rlimit::Resource::NOFILE, soft, hard).unwrap();
            for (output, line) in [of_own, of_other] {
                assert_eq!(output.code, 1, "{output:?}");
                assert_eq!(output.stderr.len(), 1, "{output:?}");
                assert!(
                    output.stderr[0].contains("as many files open"),
                    "{output:?}"
                );
                assert!(line.unwrap().contains("refused"));
            }
            // And where the host's own list is what it has no descriptor for.
            let (output, _) = answered(
                kit.tasks(),
                asked(&other, None, &lines),
                door.clone(),
                |_| Err(std::io::Error::from_raw_os_error(libc::EMFILE).into()),
                |_, _, _| panic!("judged"),
            )
            .await;
            assert_eq!(output.code, 1, "{output:?}");
            assert_eq!(ask(&own).await.0.code, 7);
            assert_eq!(ask(&other).await.0, Output::default());
        });
    }

    /// A worker whose pass says it began, then waits until the test lets
    /// it end.
    struct Held {
        began: Arc<tokio::sync::Notify>,
        gate: Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
    }

    impl super::super::tasks::Worker for Held {
        fn in_play(&mut self) -> bool {
            true
        }

        fn pass(
            &mut self,
            _: Option<chrono::DateTime<chrono::Utc>>,
            _: std::time::Duration,
        ) -> Result<super::super::pass::Report, String> {
            self.began.notify_one();
            let (shut, opened) = &*self.gate;
            let mut shut = shut.lock().unwrap();
            while *shut {
                shut = opened.wait(shut).unwrap();
            }
            Ok(super::super::pass::Report::default())
        }

        fn step(&mut self, _: &str) -> (Result<serde_json::Value, String>, bool) {
            (Ok(serde_json::Value::Null), true)
        }

        fn gone(&mut self) -> bool {
            false
        }
    }

    /// A hook's reference transaction that updates a branch is judged and
    /// answered while a round of its repository is under way on the
    /// repository's worker: the answer waits for no round and no reading
    /// (`the-git-hook-asks-sluice-host`).
    #[tokio::test(flavor = "current_thread", start_paused = true)]
    async fn a_transaction_is_answered_while_a_round_holds_its_repository() {
        use super::super::tasks::{Bind, InPlay, Looked, Tasks, Worker};
        let repo = PathBuf::from("/host/held.git");
        let began = Arc::new(tokio::sync::Notify::new());
        let gate = Arc::new((std::sync::Mutex::new(true), std::sync::Condvar::new()));
        let (signal, shut) = (began.clone(), gate.clone());
        let bind: Bind = Arc::new(move |_: &Path| {
            Ok(Box::new(Held {
                began: signal.clone(),
                gate: shut.clone(),
            }) as Box<dyn Worker>)
        });
        let look: InPlay = Arc::new(|_: &Path| Looked::default());
        let tasks = Tasks::new(
            bind,
            look,
            Arc::new(|_: &Path| Ok(())),
            &weir_resident::tasks::Tasks::new(),
        )
        .passes_when_asked();
        let round = {
            let handle = tasks.handle(&repo);
            tokio::spawn(async move { handle.pass(None).await })
        };
        began.notified().await;
        let zero = "0".repeat(40);
        let judged = Arc::new(std::sync::Mutex::new(None));
        let seen = judged.clone();
        let lines = format!("{zero} {} refs/heads/unit/s\n", "1".repeat(40));
        let (output, _) = answered(
            &weir_resident::tasks::Tasks::new(),
            asked("/host/held", Some(Path::new(".git")), &lines),
            None,
            |_| panic!("looked up"),
            move |found, by, lines| {
                *seen.lock().unwrap() = Some((found.at.clone(), by.to_string(), lines.to_string()));
                Output::default()
            },
        )
        .await;
        assert_eq!(output.code, 0);
        let (dir, by, lines) = judged.lock().unwrap().clone().expect("judged");
        assert_eq!(dir, PathBuf::from("/host/held/.git"));
        assert_eq!(by, "git commit");
        assert!(lines.contains("refs/heads/unit/s"), "{lines}");
        assert!(!round.is_finished(), "the round is still under way");
        *gate.0.lock().unwrap() = false;
        gate.1.notify_all();
        round.await.unwrap().expect("the round ends");
    }
}
