//! A subscription: one connection that serves many
//! folders (`one-subscription-per-plugin@dcc7b7fec9ee`).
//!
//! The client sends `{"add":"<folder>"}` and `{"remove":"<folder>"}` lines.
//! An `add` line can name how the client follows the folder, as `as`. The
//! resident sends a `document` line for a folder when the folder is added,
//! and after that each time the folder's document changes. A folder that
//! the client follows so that it gets reports gets a `pass` line for each
//! report, in order. A `{"forecast":"<worktree>","branch":"<branch>"}` line
//! asks for one forecast of the worktree's head on the branch, which the
//! resident sends as a `forecast` line when it is made; the documents and
//! the reports go on while it is made. A `{"worktree":"<folder>"}` line
//! follows the worktree that holds the folder: the resident sends a
//! `worktree` line when it is asked, and again each time the line it reads
//! differs from the last one it sent on the connection, until a `remove` of
//! the folder, or a line that ends the
//! follow (`a-subscription-follows-a-worktrees-head-branch-commits-ahead-and-remotes`).
//! The folder's documents and its worktree are two follows: an `add` of the
//! folder, and a document that ends it, replace or end its documents alone,
//! and a `remove` ends both.
//!
//! A `{"state":"<folder>"}` line follows the whole state of the repository
//! that holds the folder: the resident sends it in `state` lines, then each
//! change, and each outcome past the positions that the line gives as
//! `after`, until a `remove` of the folder. The client keeps its positions,
//! and the resident keeps none (`a-reader-keeps-its-own-position`).
//!
//! A client that asks for it gets an `alive` line at least every ten
//! seconds, so it can tell a resident with nothing to say from one that
//! hangs.
//!
//! The connection's task holds a `StreamMap` of `WatchStream`s of the
//! documents and a `StreamMap` of the reports, each keyed by folder, and a
//! guard for each folder. It waits in one `select!` on the client's next
//! line, the next document, the next report and its token. While the task
//! waits for a write, it does not poll the documents. A `watch` channel
//! holds one value, so a slow client gets only the newest document of each
//! folder. A report that is ready goes before a document that is ready: a
//! folder's document is read after the pass whose report it follows, so a
//! client that reads a document reads every report before it.
//!
//! This module names no type of sluice. It uses only tokio, tokio-util,
//! tokio-stream, futures-util and serde.

use std::collections::BTreeMap;
use std::future::Future;
use std::path::PathBuf;
use std::time::Duration;

use futures_util::stream::FuturesUnordered;
use futures_util::SinkExt;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{mpsc, watch};
use tokio_stream::wrappers::{ReceiverStream, UnboundedReceiverStream, WatchStream};
use tokio_stream::{StreamExt, StreamMap};
use tokio_util::codec::{FramedRead, FramedWrite, LinesCodec};
use tokio_util::sync::CancellationToken;

/// A line that the client sends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Ask<K> {
    /// Serve `add`, followed as `as` says, or as the default.
    Add {
        add: PathBuf,
        #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
        kind: Option<K>,
    },
    /// Serve `remove` no more.
    Remove { remove: PathBuf },
    /// Forecast the head of the worktree `forecast` on `branch`, once.
    Forecast { forecast: PathBuf, branch: String },
    /// Follow the worktree that holds `worktree`.
    Worktree { worktree: PathBuf },
    /// Follow the whole state of the repository that holds `state`, and
    /// each outcome of the drives that `after` names, past the position
    /// that it gives of each; with none named, of the drive `local` from
    /// its first. `works` names whose outcomes the client reads, each a
    /// worktree's branch or a request's `pull/<n>`; none names everyone's.
    State {
        state: PathBuf,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        after: BTreeMap<String, u64>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        works: Vec<String>,
    },
}

/// A folder's document, as the resident sends it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Document<D> {
    pub folder: PathBuf,
    pub overview: D,
}

/// A folder's report, as the resident sends it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pass<R> {
    pub folder: PathBuf,
    pub report: R,
}

/// A worktree's forecast on a branch, as the resident sends it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forecast<D> {
    pub folder: PathBuf,
    pub branch: String,
    pub forecast: D,
}

/// A line that the resident sends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sent<D, R, W> {
    Document(Document<D>),
    Pass(Pass<R>),
    Forecast(Forecast<D>),
    /// A followed worktree's line, which names its folder.
    Worktree(W),
    /// A part of a followed state, which names its folder.
    State(D),
    /// The resident lives: the seconds since the subscription opened.
    Alive(u64),
    /// A line that the resident could not read, in these words.
    Error(String),
}

/// What a folder is served with.
pub struct Served<D, R, G> {
    /// The folder's documents. `None` is a document not yet made, which
    /// the loop passes over.
    pub documents: watch::Receiver<Option<D>>,
    /// The folder's reports, where it is followed so.
    pub reports: Option<mpsc::UnboundedReceiver<R>>,
    /// What the loop drops when the folder is removed or the connection
    /// ends.
    pub guard: G,
}

/// A followed worktree's lines.
pub struct Followed<W, F> {
    /// The worktree's lines, each one that differs from the last. `None`
    /// is a line not yet read, which the loop passes over.
    pub lines: watch::Receiver<Option<W>>,
    /// What the loop drops when the follow ends or the connection does.
    pub following: F,
}

/// A followed state's lines.
pub struct Stated<D, F> {
    /// The lines in order. Its sender waits while the client is slow.
    pub lines: mpsc::Receiver<D>,
    /// What the loop drops when the follow ends or the connection does.
    pub stating: F,
}

/// What a resident serves on a subscription.
pub trait Serves: Send + Sync {
    /// How a client follows a folder.
    type Kind: DeserializeOwned + Default + Send;
    /// A folder's document.
    type Document: Clone + Serialize + Send + Sync + 'static;
    /// A folder's report.
    type Report: Serialize + Send + 'static;
    /// What keeps a folder followed while the loop holds it.
    type Guard: Send;
    /// A followed worktree's line.
    type Worktree: Clone + PartialEq + Serialize + Send + Sync + 'static;
    /// What keeps a worktree followed while the loop holds it.
    type Following: Send;
    /// What keeps a state followed while the loop holds it.
    type Stating: Send;

    /// Serve `folder`, followed as `kind`. Where it cannot be served, the
    /// document that says why, which the loop sends once.
    fn serve(
        &self,
        folder: PathBuf,
        kind: Self::Kind,
    ) -> impl Future<
        Output = Result<Served<Self::Document, Self::Report, Self::Guard>, Self::Document>,
    > + Send;

    /// Whether `document` ends its folder's part of the subscription: its
    /// repository is gone, or has no sluice.
    fn ends(&self, document: &Self::Document) -> bool;

    /// The forecast of the head of the worktree `folder` on `branch`, as a
    /// document: the forecast, or the document that says why there is
    /// none.
    fn forecast(
        &self,
        folder: PathBuf,
        branch: String,
    ) -> impl Future<Output = Self::Document> + Send;

    /// Follow the worktree that holds `folder`: its lines as the resident
    /// reads them.
    fn follow(
        &self,
        folder: PathBuf,
    ) -> impl Future<Output = Followed<Self::Worktree, Self::Following>> + Send;

    /// Whether `line` ends its worktree's follow: its folder is in no
    /// repository.
    fn unfollowed(&self, line: &Self::Worktree) -> bool;

    /// Follow the state of the repository that holds `folder`, as
    /// [`Ask::State`] asks it.
    fn state(
        &self,
        folder: PathBuf,
        after: BTreeMap<String, u64>,
        works: Vec<String>,
    ) -> Stated<Self::Document, Self::Stating>;
}

/// What a connection's loop holds.
struct Held<S: Serves> {
    documents: StreamMap<PathBuf, WatchStream<Option<S::Document>>>,
    passes: StreamMap<PathBuf, UnboundedReceiverStream<S::Report>>,
    guards: std::collections::BTreeMap<PathBuf, S::Guard>,
    /// Each followed worktree's lines, what keeps it followed, and the
    /// last line sent of it.
    worktrees: StreamMap<PathBuf, WatchStream<Option<S::Worktree>>>,
    followings: std::collections::BTreeMap<PathBuf, S::Following>,
    sent: std::collections::BTreeMap<PathBuf, S::Worktree>,
    /// Each followed state's lines, and what keeps it followed.
    states: StreamMap<PathBuf, ReceiverStream<S::Document>>,
    statings: std::collections::BTreeMap<PathBuf, S::Stating>,
}

impl<S: Serves> Held<S> {
    /// End each of `folder`'s follows: its documents, its worktree and its
    /// state.
    fn remove(&mut self, folder: &PathBuf) {
        self.end_documents(folder);
        self.unfollow(folder);
        self.states.remove(folder);
        self.statings.remove(folder);
    }

    /// End `folder`'s documents and reports, and keep its worktree's
    /// follow.
    fn end_documents(&mut self, folder: &PathBuf) {
        self.documents.remove(folder);
        self.passes.remove(folder);
        self.guards.remove(folder);
    }

    fn unfollow(&mut self, folder: &PathBuf) {
        self.worktrees.remove(folder);
        self.followings.remove(folder);
        self.sent.remove(folder);
    }
}

/// Serve a subscription on `lines` and `sink`, `folders` added first,
/// until the client closes it, sends a line that cannot be read, or
/// `token` is cancelled. Where `alive` is given, a line that says so goes
/// at each end of it, whatever else is sent.
pub async fn serve<S, R, W>(
    serves: &S,
    folders: Vec<(PathBuf, S::Kind)>,
    mut lines: FramedRead<R, LinesCodec>,
    mut sink: FramedWrite<W, LinesCodec>,
    alive: Option<Duration>,
    token: CancellationToken,
) -> Result<(), String>
where
    S: Serves,
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut held: Held<S> = Held {
        documents: StreamMap::new(),
        passes: StreamMap::new(),
        guards: Default::default(),
        worktrees: StreamMap::new(),
        followings: Default::default(),
        sent: Default::default(),
        states: StreamMap::new(),
        statings: Default::default(),
    };
    let opened = tokio::time::Instant::now();
    let mut ticks = alive.map(|every| tokio::time::interval_at(opened + every, every));
    // The forecasts asked and not yet made, each sent when it is made.
    let mut forecasts = FuturesUnordered::new();
    for (folder, kind) in folders {
        if let Some(sent) = add(serves, &mut held, folder, kind).await {
            send::<S, _>(&mut sink, &sent).await?;
        }
    }
    loop {
        // In this order: a pass's report goes before the document read
        // after it, so a wait that ends on a document has read what each
        // pass before it said.
        tokio::select! {
            biased;
            () = token.cancelled() => return Ok(()),
            line = lines.next() => {
                let Some(Ok(line)) = line else {
                    return Ok(());
                };
                match serde_json::from_str::<Ask<S::Kind>>(line.trim_end()) {
                    Ok(Ask::Add { add: folder, kind }) => {
                        let kind = kind.unwrap_or_default();
                        if let Some(sent) = add(serves, &mut held, folder, kind).await {
                            send::<S, _>(&mut sink, &sent).await?;
                        }
                    }
                    Ok(Ask::Remove { remove }) => held.remove(&remove),
                    Ok(Ask::Forecast { forecast, branch }) => {
                        forecasts.push(forecast_of(serves, forecast, branch));
                    }
                    Ok(Ask::Worktree { worktree }) => {
                        held.unfollow(&worktree);
                        let followed = serves.follow(worktree.clone()).await;
                        held.worktrees.insert(worktree.clone(), WatchStream::new(followed.lines));
                        held.followings.insert(worktree, followed.following);
                    }
                    Ok(Ask::State { state, after, works }) => {
                        let stated = serves.state(state.clone(), after, works);
                        held.states.insert(state.clone(), ReceiverStream::new(stated.lines));
                        held.statings.insert(state, stated.stating);
                    }
                    Err(e) => {
                        let words = format!("a subscription's line that could not be read: {e}");
                        let _ = send::<S, _>(&mut sink, &Sent::Error(words.clone())).await;
                        return Err(words);
                    }
                }
            }
            Some((folder, report)) = held.passes.next(), if !held.passes.is_empty() => {
                send::<S, _>(&mut sink, &Sent::Pass(Pass { folder, report })).await?;
            }
            Some((folder, document)) = held.documents.next(), if !held.documents.is_empty() => {
                // A document not yet made: the first reading's follows.
                let Some(document) = document else {
                    continue;
                };
                let ends = serves.ends(&document);
                let sent = Sent::Document(Document { folder: folder.clone(), overview: document });
                send::<S, _>(&mut sink, &sent).await?;
                if ends {
                    held.end_documents(&folder);
                }
            }
            Some((_, line)) = held.states.next(), if !held.states.is_empty() => {
                send::<S, _>(&mut sink, &Sent::State(line)).await?;
            }
            Some(sent) = forecasts.next(), if !forecasts.is_empty() => {
                send::<S, _>(&mut sink, &sent).await?;
            }
            Some((folder, line)) = held.worktrees.next(), if !held.worktrees.is_empty() => {
                // A line not yet read, or the one sent last.
                let Some(line) = line else {
                    continue;
                };
                if held.sent.get(&folder) == Some(&line) {
                    continue;
                }
                let ends = serves.unfollowed(&line);
                send::<S, _>(&mut sink, &Sent::Worktree(line.clone())).await?;
                held.sent.insert(folder.clone(), line);
                if ends {
                    held.unfollow(&folder);
                }
            }
            _ = async { ticks.as_mut().expect("asked for").tick().await }, if ticks.is_some() => {
                send::<S, _>(&mut sink, &Sent::Alive(opened.elapsed().as_secs())).await?;
            }
        }
    }
}

/// The forecast of `folder`'s head on `branch`, as the line to send.
async fn forecast_of<S: Serves>(
    serves: &S,
    folder: PathBuf,
    branch: String,
) -> Sent<S::Document, S::Report, S::Worktree> {
    let forecast = serves.forecast(folder.clone(), branch.clone()).await;
    Sent::Forecast(Forecast {
        folder,
        branch,
        forecast,
    })
}

/// Add `folder`, followed as `kind`, replacing the documents and reports
/// the loop held for it, and keeping its worktree's follow; where it
/// cannot be served, the document to send for it.
async fn add<S: Serves>(
    serves: &S,
    held: &mut Held<S>,
    folder: PathBuf,
    kind: S::Kind,
) -> Option<Sent<S::Document, S::Report, S::Worktree>> {
    held.end_documents(&folder);
    match serves.serve(folder.clone(), kind).await {
        Ok(served) => {
            held.documents
                .insert(folder.clone(), WatchStream::new(served.documents));
            if let Some(reports) = served.reports {
                held.passes
                    .insert(folder.clone(), UnboundedReceiverStream::new(reports));
            }
            held.guards.insert(folder, served.guard);
            None
        }
        Err(document) => Some(Sent::Document(Document {
            folder,
            overview: document,
        })),
    }
}

/// Send `sent` as one line.
async fn send<S: Serves, W: AsyncWrite + Unpin>(
    sink: &mut FramedWrite<W, LinesCodec>,
    sent: &Sent<S::Document, S::Report, S::Worktree>,
) -> Result<(), String> {
    let line = serde_json::to_string(sent).map_err(|e| e.to_string())?;
    sink.send(line).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    #[derive(Default, Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum Kind {
        #[default]
        Watch,
        Run,
    }

    /// A guard that counts the guards alive.
    struct Counted(Arc<AtomicUsize>);

    impl Drop for Counted {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }

    /// Folders and their channels, as a test holds them.
    #[derive(Default)]
    struct Fake {
        documents: Mutex<BTreeMap<PathBuf, watch::Sender<Option<String>>>>,
        reports: Mutex<BTreeMap<PathBuf, mpsc::UnboundedSender<String>>>,
        alive: Arc<AtomicUsize>,
        served: AtomicUsize,
        /// What lets the forecast of `/slow` be made.
        release: tokio::sync::Notify,
        /// Each followed worktree's lines.
        worktrees: Mutex<BTreeMap<PathBuf, watch::Sender<Option<String>>>>,
        /// Each followed state's lines.
        states: Mutex<BTreeMap<PathBuf, mpsc::Sender<String>>>,
    }

    impl Fake {
        fn document(&self, folder: &str, document: &str) {
            let mut documents = self.documents.lock().unwrap();
            let tx = documents
                .entry(PathBuf::from(folder))
                .or_insert_with(|| watch::Sender::new(None));
            tx.send_replace(Some(document.to_string()));
        }

        fn worktree(&self, folder: &str, line: &str) {
            let mut worktrees = self.worktrees.lock().unwrap();
            let tx = worktrees
                .entry(PathBuf::from(folder))
                .or_insert_with(|| watch::Sender::new(None));
            tx.send_replace(Some(line.to_string()));
        }

        fn report(&self, folder: &str, report: &str) -> bool {
            self.reports
                .lock()
                .unwrap()
                .get(&PathBuf::from(folder))
                .is_some_and(|tx| tx.send(report.to_string()).is_ok())
        }
    }

    impl Serves for Fake {
        type Kind = Kind;
        type Document = String;
        type Report = String;
        type Guard = Counted;
        type Worktree = String;
        type Following = Counted;
        type Stating = Counted;

        async fn serve(
            &self,
            folder: PathBuf,
            kind: Kind,
        ) -> Result<Served<String, String, Counted>, String> {
            if folder.as_path() == std::path::Path::new("/gone") {
                return Err("gone".into());
            }
            self.served.fetch_add(1, Ordering::SeqCst);
            let documents = self
                .documents
                .lock()
                .unwrap()
                .entry(folder.clone())
                .or_insert_with(|| watch::Sender::new(None))
                .subscribe();
            let reports = match kind {
                Kind::Run => {
                    let (tx, rx) = mpsc::unbounded_channel();
                    self.reports.lock().unwrap().insert(folder, tx);
                    Some(rx)
                }
                Kind::Watch => None,
            };
            self.alive.fetch_add(1, Ordering::SeqCst);
            Ok(Served {
                documents,
                reports,
                guard: Counted(self.alive.clone()),
            })
        }

        fn ends(&self, document: &String) -> bool {
            document == "gone"
        }

        async fn forecast(&self, folder: PathBuf, branch: String) -> String {
            if folder.as_path() == std::path::Path::new("/slow") {
                self.release.notified().await;
            }
            format!("{} on {branch}", folder.display())
        }

        async fn follow(&self, folder: PathBuf) -> Followed<String, Counted> {
            let lines = self
                .worktrees
                .lock()
                .unwrap()
                .entry(folder)
                .or_insert_with(|| watch::Sender::new(None))
                .subscribe();
            self.alive.fetch_add(1, Ordering::SeqCst);
            Followed {
                lines,
                following: Counted(self.alive.clone()),
            }
        }

        fn unfollowed(&self, line: &String) -> bool {
            line.ends_with("in no repository")
        }

        fn state(
            &self,
            folder: PathBuf,
            after: BTreeMap<String, u64>,
            works: Vec<String>,
        ) -> Stated<String, Counted> {
            let (tx, lines) = mpsc::channel(4);
            tx.try_send(format!("{after:?} of {works:?}")).unwrap();
            self.states.lock().unwrap().insert(folder, tx);
            self.alive.fetch_add(1, Ordering::SeqCst);
            Stated {
                lines,
                stating: Counted(self.alive.clone()),
            }
        }
    }

    /// A client's end of a subscription that `fake` serves, its loop on a
    /// task that ends with `token`.
    struct Client {
        lines: tokio::io::Lines<BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>>,
        write: tokio::io::WriteHalf<tokio::io::DuplexStream>,
        ended: tokio::task::JoinHandle<Result<(), String>>,
    }

    impl Client {
        fn start(fake: Arc<Fake>, token: CancellationToken) -> Client {
            Client::start_alive(fake, None, token)
        }

        fn start_alive(
            fake: Arc<Fake>,
            alive: Option<Duration>,
            token: CancellationToken,
        ) -> Client {
            let (client, server) = tokio::io::duplex(1 << 16);
            let (sr, sw) = tokio::io::split(server);
            let ended = tokio::spawn(async move {
                serve(
                    &*fake,
                    Vec::new(),
                    FramedRead::new(sr, LinesCodec::new()),
                    FramedWrite::new(sw, LinesCodec::new()),
                    alive,
                    token,
                )
                .await
            });
            let (cr, write) = tokio::io::split(client);
            Client {
                lines: BufReader::new(cr).lines(),
                write,
                ended,
            }
        }

        async fn say(&mut self, line: &str) {
            self.write
                .write_all(format!("{line}\n").as_bytes())
                .await
                .unwrap();
        }

        /// The next line, within a second; `None` where none came.
        async fn next(&mut self) -> Option<serde_json::Value> {
            let line = tokio::time::timeout(Duration::from_secs(1), self.lines.next_line())
                .await
                .ok()?
                .ok()??;
            Some(serde_json::from_str(&line).unwrap())
        }
    }

    /// listener-feed's "A quiet hour": a subscriber that asks nothing gets a
    /// line every ten seconds while nothing changes, and one that did not
    /// ask for them gets none.
    #[tokio::test(start_paused = true)]
    async fn a_quiet_subscription_gives_a_line_every_ten_seconds() {
        let fake = Arc::new(Fake::default());
        fake.document("/a", "a1");
        let every = Duration::from_secs(10);
        let mut c = Client::start_alive(fake.clone(), Some(every), CancellationToken::new());
        c.say(r#"{"add":"/a"}"#).await;
        assert!(c.next().await.unwrap()["document"].is_object());
        for n in 1..=360 {
            let line = tokio::time::timeout(every + Duration::from_secs(1), c.lines.next_line())
                .await
                .expect("a line every ten seconds")
                .unwrap()
                .unwrap();
            assert_eq!(line, format!(r#"{{"alive":{}}}"#, 10 * n));
        }
        let mut c = Client::start(fake, CancellationToken::new());
        let none = tokio::time::timeout(Duration::from_secs(3600), c.lines.next_line()).await;
        assert!(none.is_err(), "none asked for: {none:?}");
    }

    /// A state is followed as its ask gives it, its positions and works
    /// with it: each line goes as it comes, an ask again starts afresh with
    /// the first follow ended, and a `remove` ends it.
    #[tokio::test(start_paused = true)]
    async fn a_state_is_followed_until_its_folder_is_removed() {
        let fake = Arc::new(Fake::default());
        let mut c = Client::start(fake.clone(), CancellationToken::new());
        c.say(r#"{"state":"/a","after":{"local":41},"works":["unit/a"]}"#)
            .await;
        assert_eq!(
            c.next().await.unwrap(),
            serde_json::json!({"state": r#"{"local": 41} of ["unit/a"]"#})
        );
        let tx = fake.states.lock().unwrap()[&PathBuf::from("/a")].clone();
        tx.send("changed".into()).await.unwrap();
        assert_eq!(
            c.next().await.unwrap(),
            serde_json::json!({"state": "changed"})
        );
        c.say(r#"{"state":"/a"}"#).await;
        assert_eq!(
            c.next().await.unwrap(),
            serde_json::json!({"state": "{} of []"})
        );
        assert!(tx.is_closed(), "the first follow ended");
        assert_eq!(fake.alive.load(Ordering::SeqCst), 1);
        c.say(r#"{"remove":"/a"}"#).await;
        assert_eq!(c.next().await, None);
        assert_eq!(fake.alive.load(Ordering::SeqCst), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn an_added_folder_gets_its_document_at_once() {
        let fake = Arc::new(Fake::default());
        fake.document("/a", "a1");
        let mut c = Client::start(fake.clone(), CancellationToken::new());
        c.say(r#"{"add":"/a"}"#).await;
        assert_eq!(
            c.next().await.unwrap(),
            serde_json::json!({"document": {"folder": "/a", "overview": "a1"}})
        );
        // A folder with no document yet gets its first one when it comes.
        c.say(r#"{"add":"/b"}"#).await;
        assert_eq!(c.next().await, None);
        fake.document("/b", "b1");
        assert_eq!(
            c.next().await.unwrap()["document"]["overview"],
            serde_json::json!("b1")
        );
    }

    /// A pass's report and the document read after it, both ready when
    /// the loop next looks: the report goes first, every time, so a wait
    /// that ends on the document has read the report.
    #[tokio::test(start_paused = true)]
    async fn a_report_goes_before_the_document_read_after_it() {
        let fake = Arc::new(Fake::default());
        fake.document("/a", "a0");
        let mut c = Client::start(fake.clone(), CancellationToken::new());
        c.say(r#"{"add":"/a","as":"run"}"#).await;
        assert!(c.next().await.is_some());
        for n in 1..=32 {
            assert!(fake.report("/a", &format!("pass {n}")));
            fake.document("/a", &format!("a{n}"));
            let first = c.next().await.unwrap();
            assert_eq!(first["pass"]["report"], format!("pass {n}"), "{first}");
            let second = c.next().await.unwrap();
            assert_eq!(second["document"]["overview"], format!("a{n}"), "{second}");
        }
    }

    #[test]
    fn a_removed_folder_leaves_both_maps() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let fake = Arc::new(Fake::default());
            fake.document("/a", "a1");
            let mut c = Client::start(fake.clone(), CancellationToken::new());
            c.say(r#"{"add":"/a","as":"run"}"#).await;
            assert!(c.next().await.is_some());
            assert!(fake.report("/a", "pass 1"));
            assert_eq!(
                c.next().await.unwrap(),
                serde_json::json!({"pass": {"folder": "/a", "report": "pass 1"}})
            );
            c.say(r#"{"remove":"/a"}"#).await;
            // Its guard is dropped, and its streams with it.
            tokio::time::timeout(Duration::from_secs(1), async {
                while fake.alive.load(Ordering::SeqCst) != 0 {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
            assert!(!fake.report("/a", "pass 2"), "no stream holds its reports");
            fake.document("/a", "a2");
            assert_eq!(c.next().await, None);
        });
    }

    #[tokio::test(start_paused = true)]
    async fn an_add_of_a_held_folder_replaces_its_stream() {
        let fake = Arc::new(Fake::default());
        fake.document("/a", "a1");
        let mut c = Client::start(fake.clone(), CancellationToken::new());
        c.say(r#"{"add":"/a"}"#).await;
        assert!(c.next().await.is_some());
        c.say(r#"{"add":"/a"}"#).await;
        // The new stream gives the current document at once.
        assert_eq!(
            c.next().await.unwrap()["document"]["overview"],
            serde_json::json!("a1")
        );
        assert_eq!(fake.served.load(Ordering::SeqCst), 2);
        assert_eq!(fake.alive.load(Ordering::SeqCst), 1, "one guard is held");
        fake.document("/a", "a2");
        assert_eq!(
            c.next().await.unwrap()["document"]["overview"],
            serde_json::json!("a2")
        );
        assert_eq!(c.next().await, None, "one stream, one line");
    }

    #[test]
    fn a_cancelled_token_ends_the_connection() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let fake = Arc::new(Fake::default());
            let token = CancellationToken::new();
            let mut c = Client::start(fake.clone(), token.clone());
            c.say(r#"{"add":"/a"}"#).await;
            token.cancel();
            let ended = tokio::time::timeout(Duration::from_secs(1), &mut c.ended)
                .await
                .unwrap();
            assert_eq!(ended.unwrap(), Ok(()));
            assert_eq!(fake.alive.load(Ordering::SeqCst), 0);
        });
    }

    #[test]
    fn a_closed_client_drops_each_follower() {
        weir_resident::kit::run(crate::kit_setup(), |_kit| async move {
            let fake = Arc::new(Fake::default());
            fake.document("/a", "a1");
            fake.document("/b", "b1");
            let mut c = Client::start(fake.clone(), CancellationToken::new());
            c.say(r#"{"add":"/a"}"#).await;
            c.say(r#"{"add":"/b","as":"run"}"#).await;
            assert!(c.next().await.is_some());
            assert!(c.next().await.is_some());
            assert_eq!(fake.alive.load(Ordering::SeqCst), 2);
            c.write.shutdown().await.unwrap();
            let ended = tokio::time::timeout(Duration::from_secs(1), &mut c.ended)
                .await
                .unwrap();
            assert_eq!(ended.unwrap(), Ok(()));
            assert_eq!(fake.alive.load(Ordering::SeqCst), 0);
        });
    }

    /// A folder whose document ends it leaves the subscription, and the
    /// other folders stay served.
    #[tokio::test(start_paused = true)]
    async fn a_folder_that_ends_leaves_and_the_others_stay() {
        let fake = Arc::new(Fake::default());
        fake.document("/a", "a1");
        fake.document("/b", "b1");
        let mut c = Client::start(fake.clone(), CancellationToken::new());
        c.say(r#"{"add":"/a"}"#).await;
        c.say(r#"{"add":"/b"}"#).await;
        assert!(c.next().await.is_some());
        assert!(c.next().await.is_some());
        fake.document("/a", "gone");
        assert_eq!(
            c.next().await.unwrap()["document"]["overview"],
            serde_json::json!("gone")
        );
        fake.document("/a", "a3");
        fake.document("/b", "b2");
        assert_eq!(
            c.next().await.unwrap(),
            serde_json::json!({"document": {"folder": "/b", "overview": "b2"}})
        );
        // A folder that cannot be served gets its document and no stream.
        c.say(r#"{"add":"/gone"}"#).await;
        assert_eq!(
            c.next().await.unwrap()["document"]["overview"],
            serde_json::json!("gone")
        );
        assert_eq!(fake.alive.load(Ordering::SeqCst), 1);
    }

    /// A forecast asked on the subscription is sent once it is made, and
    /// a forecast still being made holds back no document and no other
    /// forecast. On a paused clock: the test waits for lines, never on
    /// the time.
    #[tokio::test(start_paused = true)]
    async fn a_forecast_is_sent_once_it_is_made_and_holds_nothing_back() {
        let fake = Arc::new(Fake::default());
        fake.document("/a", "a1");
        let mut c = Client::start(fake.clone(), CancellationToken::new());
        c.say(r#"{"add":"/a"}"#).await;
        assert!(c.next().await.is_some());
        c.say(r#"{"forecast":"/slow","branch":"main"}"#).await;
        c.say(r#"{"forecast":"/a","branch":"main"}"#).await;
        assert_eq!(
            c.next().await.unwrap(),
            serde_json::json!({"forecast": {"folder": "/a", "branch": "main", "forecast": "/a on main"}})
        );
        fake.document("/a", "a2");
        assert_eq!(
            c.next().await.unwrap()["document"]["overview"],
            serde_json::json!("a2")
        );
        fake.release.notify_one();
        assert_eq!(
            c.next().await.unwrap(),
            serde_json::json!({"forecast": {"folder": "/slow", "branch": "main", "forecast": "/slow on main"}})
        );
        assert_eq!(c.next().await, None, "one line for each forecast");
    }

    /// A worktree is followed on the subscription:
    /// `{"worktree":"<folder>"}` reads as the ask to follow it, and a
    /// `worktree` line is written as the resident's line itself. The line
    /// read when asked is sent, then each line that differs from the last
    /// one sent, and none that does not; a `remove` ends the follow, and a
    /// line that says the folder is in no repository is sent and ends
    /// it too.
    #[tokio::test(start_paused = true)]
    async fn a_worktree_ask_and_line_read_as_written() {
        let ask: Ask<Kind> = serde_json::from_str(r#"{"worktree":"/w/a"}"#).unwrap();
        assert!(
            matches!(&ask, Ask::Worktree { worktree } if worktree == std::path::Path::new("/w/a"))
        );
        let line: Sent<String, String, serde_json::Value> =
            Sent::Worktree(serde_json::json!({"folder": "/w/a", "head": "1"}));
        assert_eq!(
            serde_json::to_value(&line).unwrap(),
            serde_json::json!({"worktree": {"folder": "/w/a", "head": "1"}})
        );

        let fake = Arc::new(Fake::default());
        fake.worktree("/w/a", "a at 1");
        let mut c = Client::start(fake.clone(), CancellationToken::new());
        c.say(r#"{"worktree":"/w/a"}"#).await;
        assert_eq!(
            c.next().await.unwrap(),
            serde_json::json!({"worktree": "a at 1"})
        );
        fake.worktree("/w/a", "a at 1");
        assert_eq!(
            c.next().await,
            None,
            "a line that does not differ is not sent"
        );
        fake.worktree("/w/a", "a at 2");
        assert_eq!(
            c.next().await.unwrap(),
            serde_json::json!({"worktree": "a at 2"})
        );
        c.say(r#"{"remove":"/w/a"}"#).await;
        tokio::time::timeout(Duration::from_secs(1), async {
            while fake.alive.load(Ordering::SeqCst) != 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        fake.worktree("/w/a", "a at 3");
        assert_eq!(
            c.next().await,
            None,
            "a removed worktree is followed no more"
        );

        fake.worktree("/nowhere", "/nowhere in no repository");
        c.say(r#"{"worktree":"/nowhere"}"#).await;
        assert_eq!(
            c.next().await.unwrap(),
            serde_json::json!({"worktree": "/nowhere in no repository"})
        );
        fake.worktree("/nowhere", "/nowhere in no repository, again");
        assert_eq!(c.next().await, None, "the follow ended");
        assert_eq!(fake.alive.load(Ordering::SeqCst), 0);
    }

    /// A folder's worktree followed first and its documents added after,
    /// as the herdr plugin asks for a pane at its worktree's top: the
    /// `add` keeps the worktree's follow, and so does a document that ends
    /// the folder's documents. A `remove` ends both.
    #[tokio::test(start_paused = true)]
    async fn an_add_keeps_the_folders_worktree_followed() {
        let fake = Arc::new(Fake::default());
        fake.worktree("/w/a", "a at 1");
        fake.document("/w/a", "a1");
        let mut c = Client::start(fake.clone(), CancellationToken::new());
        c.say(r#"{"worktree":"/w/a"}"#).await;
        assert_eq!(
            c.next().await.unwrap(),
            serde_json::json!({"worktree": "a at 1"})
        );
        c.say(r#"{"add":"/w/a"}"#).await;
        assert_eq!(
            c.next().await.unwrap()["document"]["overview"],
            serde_json::json!("a1")
        );
        fake.worktree("/w/a", "a at 2");
        assert_eq!(
            c.next().await.unwrap(),
            serde_json::json!({"worktree": "a at 2"})
        );
        fake.document("/w/a", "gone");
        assert_eq!(
            c.next().await.unwrap()["document"]["overview"],
            serde_json::json!("gone")
        );
        fake.worktree("/w/a", "a at 3");
        assert_eq!(
            c.next().await.unwrap(),
            serde_json::json!({"worktree": "a at 3"})
        );
        c.say(r#"{"add":"/w/a"}"#).await;
        assert!(c.next().await.is_some());
        c.say(r#"{"remove":"/w/a"}"#).await;
        tokio::time::timeout(Duration::from_secs(1), async {
            while fake.alive.load(Ordering::SeqCst) != 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        fake.worktree("/w/a", "a at 4");
        fake.document("/w/a", "a4");
        assert_eq!(c.next().await, None, "a remove ends both follows");
    }
}
