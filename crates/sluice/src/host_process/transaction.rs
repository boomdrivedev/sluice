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

use super::doors::Own;
use super::protocol::Output;
use super::Hosting;
use crate::exec::Host as _;
use crate::protect::Asker;

/// The folder git names: `folder`, where git ran the hook, joined with
/// its `GIT_DIR` where it set one.
pub fn named(folder: &Path, git_dir: Option<&Path>) -> PathBuf {
    match git_dir {
        Some(d) if !d.as_os_str().is_empty() => folder.join(d),
        _ => folder.to_path_buf(),
    }
}

/// Whether any line of the transaction `lines` updates a branch: one that
/// updates none is let go with nothing bound.
fn names_a_branch(lines: &str) -> bool {
    lines
        .lines()
        .filter_map(|l| l.split(' ').nth(2))
        .any(|name| name.starts_with("refs/heads/"))
}

/// The hook's transaction, each word of it the asker's own.
pub(crate) struct Asked {
    pub folder: PathBuf,
    pub git_dir: Option<PathBuf>,
    pub by: String,
    pub lines: String,
}

/// The common git directory of the repository that `dir` is in, by its real
/// path; `None` where it holds no repository that can be read.
fn common_of(dir: &Path) -> Option<PathBuf> {
    let repo = crate::profiles::git_read::open(dir).ok()?;
    std::fs::canonicalize(repo.common_dir()).ok()
}

/// Whether a transaction at a sandboxed run's door is of a repository that the
/// run's own tests made: one whose common git directory, `common`, lies in
/// the run's temporary folder, or, where it can't be read, whose folder `dir`
/// does. It is no repository of the person's, and one gets sluice's hook where
/// their git settings name its folder for every repository, so its writes go
/// unjudged and unrecorded, as they do with no hook.
fn made_by_the_run(own: &Own, common: Option<&Path>, dir: &Path) -> bool {
    let at = match common {
        Some(common) => Some(common.to_path_buf()),
        None => std::fs::canonicalize(dir).ok(),
    };
    own.scratch
        .as_ref()
        .zip(at)
        .is_some_and(|(scratch, at)| at.starts_with(scratch))
}

/// What the hook is told at a sandboxed run's door of a transaction in a
/// repository that is neither that of the run's checkout nor
/// [the run's own](made_by_the_run): its write is refused, and nothing of it
/// is judged or written.
fn elsewhere() -> Output {
    Output {
        stdout: String::new(),
        stderr: vec![
            "error: a test in the sandbox writes the repository of its own checkout alone here, \
             and those it makes under SLUICE_TMP, so sluice's branch protection refuses this \
             write\n  \
             make the repository under SLUICE_TMP, or run git there without sluice's hook: \
             git -c core.hooksPath=/dev/null"
                .to_string(),
        ],
        code: 1,
        pass: None,
    }
}

/// Answer the hook's `reference-transaction`: its refusal's words on
/// standard error, and the exit, 0 or 1. Where it came by a sandboxed run's
/// door, `only` is what the door is bound to: a transaction of a repository
/// that the run made goes, and one of any other but its checkout's is
/// refused, whatever it updates.
pub(crate) async fn answer(
    hosting: &Arc<Hosting>,
    asked: Asked,
    asker: Asker,
    only: Option<Arc<Own>>,
) -> Output {
    let held = hosting.clone();
    let (output, line) = answered(&hosting.connected, asked, only, move |dir, by, lines| {
        judge(&held, dir, by, lines, asker)
    })
    .await;
    super::log(&line);
    output
}

/// [`answer`], and the host's log line of it: each transaction that names a
/// branch judged by `judge` as a
/// core call of `tasks`, with no wait for a round or a reading, after `only`
/// let its repository pass. A panic of
/// the judgment is said to the hook, which lets the transaction go, as a
/// transaction it cannot read is
/// (`the-protection-passes-what-it-cannot-read-said-once`). The line names the
/// repository as the host found it, and holds none of `asked`'s words.
async fn answered(
    tasks: &weir_resident::tasks::Tasks,
    asked: Asked,
    only: Option<Arc<Own>>,
    judge: impl FnOnce(&Path, &str, &str) -> Output + Send + 'static,
) -> (Output, String) {
    let began = std::time::Instant::now();
    let judges = names_a_branch(&asked.lines);
    let (output, of) = match judges || only.is_some() {
        false => (Output::default(), "one of no branch".to_string()),
        true => tasks
            .core_caught(move |_| {
                let dir = named(&asked.folder, asked.git_dir.as_deref());
                let common = common_of(&dir);
                match only {
                    Some(own) if common.as_ref() != Some(&own.repository) => {
                        match made_by_the_run(&own, common.as_deref(), &dir) {
                            true => (
                                Output::default(),
                                "a sandboxed run's, in its temporary folder".to_string(),
                            ),
                            false => (
                                elsewhere(),
                                format!("a sandboxed run's, outside {}", own.repository.display()),
                            ),
                        }
                    }
                    only => {
                        // At a door the repository it is bound to is judged,
                        // and what was asked is not opened a second time.
                        let dir = only.map_or(dir, |own| own.repository.clone());
                        let of = match &common {
                            Some(common) => format!("{:?}", common.display().to_string()),
                            None => "a folder that holds no repository".to_string(),
                        };
                        let output = match judges {
                            true => judge(&dir, &asked.by, &asked.lines),
                            false => Output::default(),
                        };
                        (output, of)
                    }
                }
            })
            .await
            .unwrap_or_else(|panicked| {
                let output = Output {
                    stdout: String::new(),
                    stderr: vec![crate::protect::unread(&anyhow::anyhow!(
                        "the judgment ended: {panicked}"
                    ))],
                    code: 0,
                    pass: None,
                };
                (output, "one whose judgment ended".to_string())
            }),
    };
    let line = format!(
        "sluice host: reference transaction, {of}: {} in {} ms",
        match output.code {
            0 => "let go",
            _ => "refused",
        },
        began.elapsed().as_millis()
    );
    (output, line)
}

/// The core call: bind `dir` for guarding as the
/// host holds it, judge `lines`, write each refusal, and give what it said
/// and its exit. A repository it cannot bind is let go, said once, as a
/// transaction it cannot read is
/// (`the-protection-passes-what-it-cannot-read-said-once`).
fn judge(hosting: &Hosting, dir: &Path, by: &str, lines: &str, asker: Asker) -> Output {
    let (code, stderr) = crate::telemetry::capturing(|| {
        let program = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("sluice"));
        let bound = match crate::profiles::Bound::guarding(
            dir,
            program,
            Arc::new(crate::retry::Policy::command().recording_where_set()),
            &hosting.tokens,
            &hosting.stores,
            &hosting.programs,
        ) {
            Ok(bound) => bound,
            Err(e) => {
                crate::telemetry::say(&crate::protect::unread(&e));
                return 0;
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
    /// judged, from a worktree of it as from the repository itself. One of
    /// another repository, or of a folder that holds none, is refused, a tag's
    /// among them, and never reaches the judgment. At the common socket, where
    /// an open run asks, a second repository's is judged as the first's is.
    #[test]
    fn a_runs_door_judges_the_runs_own_repository_alone() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let state = std::fs::canonicalize(kit.state()).unwrap();
            let own = repository(&state, "own.git");
            let other = repository(&state, "other.git");
            // What the run's tests made. A worktree there of another
            // repository is the other's.
            let scratch = state.join("scratch");
            std::fs::create_dir_all(&scratch).unwrap();
            let made = repository(&scratch, "made.git");
            let theirs = scratch.join("theirs");
            std::fs::create_dir_all(&theirs).unwrap();
            let at = format!("gitdir: {}\n", other.join("worktrees/w").display());
            std::fs::write(theirs.join(".git"), at).unwrap();
            let none = state.join("none");
            std::fs::create_dir_all(&none).unwrap();
            let zero = "0".repeat(40);
            let line = |name: &str| format!("{zero} {} {name}\n", "1".repeat(40));
            let (branch, tag) = (line("refs/heads/unit/s"), line("refs/tags/v1"));
            let tree = |name: &str| state.join(format!("{name}-w"));
            let door = Some(Arc::new(Own {
                repository: own.clone(),
                scratch: Some(scratch.clone()),
            }));
            for (folder, git_dir, lines, only, judged, code) in [
                (own.clone(), None, &branch, &door, true, 0),
                (tree("own.git"), None, &branch, &door, true, 0),
                (
                    tree("own.git"),
                    Some(own.join("worktrees/w")),
                    &branch,
                    &door,
                    true,
                    0,
                ),
                (own.clone(), None, &tag, &door, false, 0),
                (other.clone(), None, &branch, &door, false, 1),
                (other.clone(), None, &tag, &door, false, 1),
                (tree("other.git"), None, &branch, &door, false, 1),
                // What git names decides, not where it ran.
                (own.clone(), Some(other.clone()), &branch, &door, false, 1),
                (none.clone(), None, &branch, &door, false, 1),
                (made.clone(), None, &branch, &door, false, 0),
                (scratch.join("made.git-w"), None, &branch, &door, false, 0),
                (theirs.clone(), None, &branch, &door, false, 1),
                (own.clone(), None, &branch, &None, true, 0),
                (other.clone(), None, &branch, &None, true, 0),
            ] {
                let seen = Arc::new(std::sync::Mutex::new(None));
                let saw = seen.clone();
                let at = format!("{}, {git_dir:?}: {lines}", folder.display());
                let (output, line) = answered(
                    kit.tasks(),
                    asked(&folder, git_dir.as_deref(), lines),
                    only.clone(),
                    move |dir, _, _| {
                        *saw.lock().unwrap() = Some(dir.to_path_buf());
                        Output::default()
                    },
                )
                .await;
                assert_eq!(output.code, code, "{at}");
                // At a door it is the door's own repository that is judged.
                let at_door = only.as_ref().map(|own| own.repository.clone());
                let judges = at_door.unwrap_or_else(|| named(&folder, git_dir.as_deref()));
                assert_eq!(*seen.lock().unwrap(), judged.then_some(judges), "{at}");
                assert_eq!(output.stderr.is_empty(), code == 0, "{at}");
                // The host's log names the repository that it found, and never
                // the command or, at a door, another repository's path.
                assert!(!line.contains("git commit"), "{line}");
                if only.is_some() {
                    assert!(
                        line.contains("own.git") || line.contains("in its temporary folder"),
                        "{line}"
                    );
                    assert!(!line.contains("other.git"), "{line}");
                }
            }
            // One that can't be read is the run's by its folder.
            let own = door.expect("a door");
            assert!(made_by_the_run(&own, None, &theirs));
            assert!(!made_by_the_run(&own, None, &none));
            assert!(!made_by_the_run(&own, None, &scratch.join("gone")));
            let said = elsewhere().stderr.join("\n");
            assert!(said.contains("its own checkout alone"), "{said}");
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
            move |dir, by, lines| {
                *seen.lock().unwrap() =
                    Some((dir.to_path_buf(), by.to_string(), lines.to_string()));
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
