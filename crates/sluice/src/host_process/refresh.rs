//! `sluice host` answers a refresh
//! (`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
//! items 2 and 7;
//! `a-remote-is-asked-once-a-tick-and-an-idle-one-once-a-minute@9a7d29380509`).
//!
//! A refresh names its client's folder, the branch and the remote its
//! command names, and its caller's session and trace context. The
//! connection's task resolves the folder to its repository, as a read's
//! is, and the refresh is one call on the pool for blocking work: the call
//! binds the repository's branches alone, each remote reached as a round
//! reaches it, asks each remote through its one fetcher with the caller's
//! variables and folder, keeps what it says on standard error, and drops
//! the binding before it returns. It takes no lock of the repository's, so
//! it waits for no pass in flight and no change asked before it, and the
//! fetch of a round in flight is joined rather than waited out. Until it
//! answers, `sluice host` sends a `stderr` line every ten seconds
//! (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change@82eea48f0777`).
//!
//! A refresh writes no record, puts back no hook, notes nothing in the
//! host's index, tells the repository's scheduler nothing and wakes no
//! pass. A fetch that moves a ref is a change of the repository's refs,
//! which the watch of a followed repository takes in as it takes any
//! other.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use weir_resident::tasks::Tasks as Resident;

use super::changes::{alive, STILL_MAKING};
use super::own_log::words_of;
use super::protocol::{Answer, Output, Request};
use super::reads::{failed, resolved};
use super::Hosting;
use crate::identity::Identity;
use crate::profiles::branches::Branches;
use crate::refresh::Asked;

/// A refresh as its request asks it.
pub(crate) struct Refresh {
    pub folder: PathBuf,
    pub caller: BTreeMap<String, String>,
    pub asked: Asked,
    pub json: bool,
}

impl Refresh {
    /// The refresh `request` asks; `None` for any other request.
    pub fn of(request: &Request) -> Option<Refresh> {
        match request {
            Request::Refresh {
                folder,
                caller,
                branch,
                remote,
                json,
            } => Some(Refresh {
                folder: folder.clone(),
                caller: caller.clone(),
                asked: Asked {
                    branch: branch.clone(),
                    remote: remote.clone(),
                },
                json: *json,
            }),
            _ => None,
        }
    }
}

/// The line that says the refresh is still being made, `since` after it
/// was asked.
fn still(since: Duration) -> String {
    format!(
        "waiting: sluice host is fetching for the refresh ({}s since it was asked)",
        since.as_secs()
    )
}

/// Make the refresh `request` and send its answer on `writer`, with a
/// `stderr` line every [`STILL_MAKING`] until then. A client that leaves
/// stops nothing: the refresh is made, and the error says its answer did
/// not reach its client.
pub(crate) async fn answer_on(
    hosting: &Arc<Hosting>,
    request: Request,
    writer: &mut (impl tokio::io::AsyncWrite + Unpin),
) -> Result<()> {
    let making = answer(hosting, request);
    alive(writer, making, STILL_MAKING, still)
        .await
        .context("the refresh was made, and its answer did not reach its client")
}

/// The refresh `request`, answered: its folder resolved as a read's is, the
/// act on the pool for blocking work, and one line in the host's log, which
/// for one that failed says why, once and then as a count.
async fn answer(hosting: &Arc<Hosting>, request: Request) -> Answer {
    let Some(refresh) = Refresh::of(&request) else {
        return Answer::Error("the request is no refresh".into());
    };
    let repository = match resolved(hosting, &refresh.folder).await {
        Ok(r) => r,
        Err(words) => {
            super::log_again(&format!("sluice host: {} failed: {words}", request.said()));
            return Answer::Output(failed(&words, refresh.json));
        }
    };
    let held = hosting.clone();
    let output = made(&hosting.connected, refresh, move |folder| {
        bound(&held, folder)
    })
    .await;
    let said = format!(
        "sluice host: {}: refresh {}",
        repository.display(),
        request.said()
    );
    match output.code {
        0 => super::log(&said),
        code => super::log_again(&format!("{said}, exit {code}: {}", words_of(&output))),
    }
    Answer::Output(output)
}

/// `refresh`, made on `pool`'s pool for blocking work over the branches
/// `bind` makes of its folder, with its caller's variables and folder in
/// place of the host process's own, and no lock of the repository's: what
/// it prints, what it says on standard error, and its exit. A panic
/// answers its words.
pub(crate) async fn made(
    pool: &Resident,
    refresh: Refresh,
    bind: impl FnOnce(&Path) -> Result<Branches> + Send + 'static,
) -> Output {
    let json = refresh.json;
    pool.core_caught(move |_| {
        let Refresh {
            folder,
            caller,
            asked,
            json,
        } = refresh;
        let within = Some(folder.clone());
        let (ran, mut stderr) = crate::telemetry::capturing(|| {
            crate::caller::in_folder(caller, within, || {
                bind(&folder).and_then(|branches| crate::refresh::refresh(&branches, &asked))
            })
        });
        let mut output = crate::refresh::answered(ran, json);
        stderr.append(&mut output.stderr);
        output.stderr = stderr;
        output
    })
    .await
    .unwrap_or_else(|panicked| failed(&format!("the refresh ended: {panicked}"), json))
}

/// The branches of the repository holding `folder`, bound for a refresh
/// and nothing of its queue: each remote reached as the identity the
/// host's settings give, as a round reaches it, each call under a
/// command's retry policy
/// (`every-call-to-a-remote-runs-under-one-retry-policy`), each git run
/// through the host's programs.
fn bound(hosting: &Hosting, folder: &Path) -> Result<Branches> {
    // A refresh reads the host's settings as its command read them as it
    // started, as a change does.
    let instance =
        crate::instance::Instance::read().unwrap_or_else(|_| hosting.settings.instance());
    let retry = Arc::new(crate::retry::Policy::command().recording_where_set());
    let app = crate::profiles::forge_app(
        &instance,
        Some(&hosting.stores),
        &retry,
        &hosting.tokens,
        &hosting.programs,
    )?;
    let identity = match app {
        Some(app) => Some((app as Arc<dyn Identity>, std::env::current_exe()?)),
        None => None,
    };
    Branches::open_as(folder, identity, retry, hosting.programs.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host_process::pass::Report;
    use crate::host_process::tasks::{Bind, InPlay, Looked, Tasks, Worker};
    use crate::profiles::pushed_refs::fake::World;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;
    use tokio::io::AsyncBufReadExt;

    /// A round of the repository that runs a long check: its pass says it
    /// began, and ends once the test says so, or a minute later.
    struct LongCheck {
        began: tokio::sync::mpsc::UnboundedSender<()>,
        ends: Arc<Mutex<std::sync::mpsc::Receiver<()>>>,
        passed: Arc<AtomicUsize>,
    }

    impl Worker for LongCheck {
        fn in_play(&mut self) -> bool {
            false
        }

        fn pass(
            &mut self,
            _: Option<chrono::DateTime<chrono::Utc>>,
            _: Duration,
        ) -> Result<Report, String> {
            let _ = self.began.send(());
            let ends = self.ends.lock().unwrap_or_else(|e| e.into_inner());
            let _ = ends.recv_timeout(Duration::from_secs(60));
            self.passed.fetch_add(1, Ordering::SeqCst);
            Ok(Report::default())
        }

        fn step(&mut self, _: &str) -> (Result<serde_json::Value, String>, bool) {
            (Ok(serde_json::Value::Null), false)
        }

        fn gone(&mut self) -> bool {
            false
        }
    }

    /// Spec remote-refresh, "sluice host answers a refresh with no wait
    /// for a round": while a round of `main` runs a long check, and a
    /// change asked after it waits for it, a refresh of `main` is answered
    /// with `main` as origin holds it, before the round ends; the round is
    /// the one pass it was.
    #[test]
    fn a_refresh_is_answered_while_a_pass_is_in_flight() {
        weir_resident::kit::run(crate::kit_setup(), |kit| async move {
            let world = World::new(
                &kit,
                "host-refresh-in-flight",
                &[(
                    ".config/sluice.toml",
                    "[branches.main]\nremote = \"origin\"\n",
                )],
            );
            let repo = world.clone("host");
            let moved = world.moved("main", &[("b.txt", "b\n")]);
            let (began, mut beginning) = tokio::sync::mpsc::unbounded_channel();
            let (end, ends) = std::sync::mpsc::channel();
            let ends = Arc::new(Mutex::new(ends));
            let passed = Arc::new(AtomicUsize::new(0));
            let bind: Bind = {
                let passed = passed.clone();
                Arc::new(move |_: &Path| {
                    Ok(Box::new(LongCheck {
                        began: began.clone(),
                        ends: ends.clone(),
                        passed: passed.clone(),
                    }) as Box<dyn Worker>)
                })
            };
            let look: InPlay = Arc::new(|_: &Path| Looked::default());
            let tasks = Tasks::new(bind, look, Arc::new(|_: &Path| Ok(())), kit.tasks());
            let repository = repo.git_dir();
            let handle = tasks.handle(&repository);
            let round = tokio::spawn(async move { handle.pass(None).await });
            beginning.recv().await.expect("the round began");
            let changing = tasks.changing(&repository);
            let change = std::thread::spawn(move || {
                let _whole = changing.write().unwrap_or_else(|e| e.into_inner());
            });

            let refresh = Refresh {
                folder: repo.path().to_path_buf(),
                caller: BTreeMap::new(),
                asked: Asked {
                    branch: Some("main".into()),
                    remote: None,
                },
                json: true,
            };
            let (programs, remotes) = (world.programs(), world.remotes.clone());
            let out = made(kit.tasks(), refresh, move |folder| {
                let retry = Arc::new(crate::retry::Policy::command().recording());
                Ok(Branches::open_as(folder, None, retry, programs)?.through(remotes))
            })
            .await;
            assert_eq!(passed.load(Ordering::SeqCst), 0, "answered in the round");
            assert!(!change.is_finished(), "the change waits for the round");
            assert_eq!(out.code, 0, "{out:?}");
            let doc: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
            assert_eq!(doc["revision"], moved.as_str(), "{doc}");

            end.send(()).unwrap();
            round.await.unwrap().unwrap();
            change.join().unwrap();
            assert_eq!(passed.load(Ordering::SeqCst), 1, "the one pass it was");
        });
    }

    /// Spec remote-refresh, "sluice host answers a refresh with no wait
    /// for a round", its scenario "A slow fetch": a refresh whose fetch
    /// takes 25 seconds sends its client two lines that say sluice host is
    /// fetching, ten seconds apart, then its answer
    /// (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change@82eea48f0777`).
    #[tokio::test(flavor = "current_thread", start_paused = true)]
    async fn a_slow_refresh_sends_a_line_every_ten_seconds() {
        let (client, mut host) = tokio::io::duplex(1 << 16);
        let answer = Answer::Output(Output {
            stdout: "{\"copies\":[]}\n".into(),
            ..Output::default()
        });
        let given = answer.clone();
        let fetching = async move {
            tokio::time::sleep(Duration::from_secs(25)).await;
            given
        };
        alive(&mut host, fetching, STILL_MAKING, still)
            .await
            .expect("answered");
        drop(host);
        let mut lines = tokio::io::BufReader::new(client).lines();
        let mut said = Vec::new();
        while let Some(line) = lines.next_line().await.unwrap() {
            said.push(serde_json::from_str::<Answer>(&line).unwrap());
        }
        assert_eq!(
            said,
            [
                Answer::Stderr(
                    "waiting: sluice host is fetching for the refresh (10s since it was asked)"
                        .into()
                ),
                Answer::Stderr(
                    "waiting: sluice host is fetching for the refresh (20s since it was asked)"
                        .into()
                ),
                answer,
            ]
        );
    }
}
