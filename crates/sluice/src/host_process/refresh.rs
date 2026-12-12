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

/// The refresh `request`, answered: its folder resolved as a read's is,
/// one line in the host's log, and the act on the pool for blocking work.
async fn answer(hosting: &Arc<Hosting>, request: Request) -> Answer {
    let Some(refresh) = Refresh::of(&request) else {
        return Answer::Error("the request is no refresh".into());
    };
    let repository = match resolved(hosting, &refresh.folder).await {
        Ok(r) => r,
        Err(words) => return Answer::Output(failed(&words, refresh.json)),
    };
    super::log(&format!(
        "sluice host: {}: refresh {}",
        repository.display(),
        serde_json::to_string(&request).unwrap_or_default()
    ));
    let held = hosting.clone();
    Answer::Output(
        made(&hosting.connected, refresh, move |folder| {
            bound(&held, folder)
        })
        .await,
    )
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
    pool.core_caught(move || {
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
