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

use super::protocol::Output;
use super::Hosting;
use crate::exec::Host as _;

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

/// Answer the hook's `reference-transaction`: its refusal's words on
/// standard error, and the exit, 0 or 1.
pub(crate) async fn answer(
    hosting: &Arc<Hosting>,
    folder: PathBuf,
    git_dir: Option<PathBuf>,
    by: String,
    lines: String,
) -> Output {
    let held = hosting.clone();
    answered(
        &hosting.connected,
        folder,
        git_dir,
        by,
        lines,
        move |dir, by, lines| judge(&held, dir, by, lines),
    )
    .await
}

/// [`answer`], each transaction that names a branch judged by `judge` as a
/// core call of `tasks`, with no wait for a round or a reading. A panic of
/// the judgment is said to the hook, which lets the transaction go, as a
/// transaction it cannot read is
/// (`the-protection-passes-what-it-cannot-read-said-once`).
async fn answered(
    tasks: &weir_resident::tasks::Tasks,
    folder: PathBuf,
    git_dir: Option<PathBuf>,
    by: String,
    lines: String,
    judge: impl FnOnce(&Path, &str, &str) -> Output + Send + 'static,
) -> Output {
    let dir = named(&folder, git_dir.as_deref());
    let began = std::time::Instant::now();
    let output = match names_a_branch(&lines) {
        false => Output::default(),
        true => {
            let judging = dir.clone();
            let said = by.clone();
            tasks
                .core_caught(move |_| judge(&judging, &said, &lines))
                .await
                .unwrap_or_else(|panicked| Output {
                    stdout: String::new(),
                    stderr: vec![crate::protect::unread(&anyhow::anyhow!(
                        "the judgment ended: {panicked}"
                    ))],
                    code: 0,
                    pass: None,
                })
        }
    };
    super::log(&format!(
        "sluice host: {}: reference transaction of `{by}`: {} in {} ms",
        dir.display(),
        match output.code {
            0 => "let go",
            _ => "refused",
        },
        began.elapsed().as_millis()
    ));
    output
}

/// The core call: bind `dir` for guarding as the
/// host holds it, judge `lines`, write each refusal, and give what it said
/// and its exit. A repository it cannot bind is let go, said once, as a
/// transaction it cannot read is
/// (`the-protection-passes-what-it-cannot-read-said-once`).
fn judge(hosting: &Hosting, dir: &Path, by: &str, lines: &str) -> Output {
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
        crate::protect::judged(&s, &bound, lines, by)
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
            let ended = answered(
                kit.tasks(),
                PathBuf::from("/host/held"),
                None,
                "git commit".to_string(),
                lines.clone(),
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
            let next = answered(
                kit.tasks(),
                PathBuf::from("/host/held"),
                None,
                "git commit".to_string(),
                lines,
                |_, _, _| Output {
                    code: 1,
                    ..Output::default()
                },
            )
            .await;
            assert_eq!(next.code, 1, "the next transaction is judged");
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
        let output = answered(
            &weir_resident::tasks::Tasks::new(),
            PathBuf::from("/host/held"),
            Some(PathBuf::from(".git")),
            "git commit".to_string(),
            format!("{zero} {} refs/heads/unit/s\n", "1".repeat(40)),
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
