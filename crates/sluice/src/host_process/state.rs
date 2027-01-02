//! The whole state of a repository, followed on a subscription: at the ask
//! each branch with its submissions, finished ones too, and the age of each
//! copy, then each change, and each outcome past the positions that the
//! subscriber gave, in its store's order. So a subscriber asks for nothing
//! that comes here
//! (`a-reader-keeps-its-own-position@7cb11001277a`).
//!
//! A follow reads as a client reads: the repository's document, which its
//! task sends at each change that stands, names the branches that changed,
//! and each of these is read as `sluice status <branch> --all --json` reads
//! it, and the outcomes as `sluice outcomes --json` reads them. What it read
//! last, by which it tells a change, goes with the connection. The
//! subscriber saves each position that a line gives, and gives it again when
//! it connects.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::sync::{mpsc, watch};
use tokio_util::sync::DropGuard;

use super::protocol::{FollowKind, Request};
use super::subscription::Stated;
use super::{reads, Hosting};

/// How long a follow waits for a change before it reads again, for an
/// outcome that no change of a branch told of.
const BACKSTOP: Duration = Duration::from_secs(60);

/// The drive whose outcomes a subscriber that names none gets: the host's
/// own.
const LOCAL: &str = sluice_core::deliveries::LOCAL;

/// What a follow reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum What {
    /// A branch with every submission, as its status gives it.
    Branch(String),
    /// Each outcome of the drive's store past the position.
    Outcomes { drive: String, after: u64 },
}

/// Where a follow reads: the document, or the words of a read that failed.
pub(crate) trait Reads: Sync {
    fn read(&self, what: What) -> impl Future<Output = Result<Value, String>> + Send;
}

/// Follow the state of the repository that holds `folder`, for a
/// subscription of `hosting`'s, its outcomes past each position of `after`
/// and for `works`, until the guard drops. A follow is a read: the
/// repository is noted in no index (`a-read-of-sluice-changes-nothing`).
pub(crate) fn follow(
    hosting: &Arc<Hosting>,
    folder: PathBuf,
    after: BTreeMap<String, u64>,
    works: Vec<String>,
) -> Stated<Value, DropGuard> {
    let token = hosting.connected.token().child_token();
    let ends = token.clone();
    // One line waits for a slow client, and the next is read after it goes.
    let (lines, rx) = mpsc::channel(1);
    let held = hosting.clone();
    hosting.connected.spawn(move |_| async move {
        tokio::select! {
            () = ends.cancelled() => {}
            () = followed(held, Follow::of(folder, after, works), lines) => {}
        }
    });
    Stated {
        lines: rx,
        stating: token.drop_guard(),
    }
}

/// Hold the repository as a watch's `add` holds it, and give its state to
/// `lines` until the follow ends.
async fn followed(hosting: Arc<Hosting>, follow: Follow, lines: mpsc::Sender<Value>) {
    let repository = match reads::resolved(&hosting, &follow.folder).await {
        Ok(repository) => repository,
        Err(words) => {
            let _ = lines.send(follow.ended(&words)).await;
            return;
        }
    };
    hosting.tasks.watched(&repository);
    super::watch_files(&hosting, &repository);
    let Some(documents) = hosting.tasks.documents(&repository) else {
        let _ = lines
            .send(follow.ended("sluice's host process stops"))
            .await;
        return;
    };
    let _held = hosting
        .tasks
        .handle(&repository)
        .following(FollowKind::Watch, false);
    // Where passes are taken only when asked, the first document is asked
    // now, as a watch's `add` asks it.
    if hosting.named.asked_only {
        hosting
            .tasks
            .read(&repository, super::READ_TICK, super::read_for(), true)
            .await;
    }
    let reads = Hosted {
        folder: follow.folder.clone(),
        hosting,
    };
    following(&reads, documents, follow, lines).await;
}

/// The reads of `sluice host`, each joined with the same read of a command.
struct Hosted {
    hosting: Arc<Hosting>,
    folder: PathBuf,
}

impl Reads for Hosted {
    async fn read(&self, what: What) -> Result<Value, String> {
        let folder = self.folder.clone();
        let caller = BTreeMap::new();
        let request = match what {
            What::Branch(branch) => Request::Status {
                folder,
                caller,
                target: Some(branch),
                all: true,
                json: true,
                branch: None,
            },
            What::Outcomes { drive, after } => Request::Outcomes {
                folder,
                caller,
                drive: Some(drive),
                after: Some(after.to_string()),
                json: true,
            },
        };
        let output = reads::answer(&self.hosting, request).await;
        let doc: Value =
            serde_json::from_str(output.stdout.trim()).map_err(|_| output.stderr.join("\n"))?;
        match doc["error"]["message"].as_str() {
            Some(words) => Err(words.to_string()),
            None => Ok(doc),
        }
    }
}

/// Give `lines` the whole of `follow`'s state at the first of `documents`,
/// then each change, until the repository is gone or has no sluice, or the
/// subscriber leaves.
async fn following(
    reads: &impl Reads,
    mut documents: watch::Receiver<Option<Value>>,
    mut follow: Follow,
    lines: mpsc::Sender<Value>,
) {
    let mut due = true;
    loop {
        let document = documents.borrow_and_update().clone();
        // Before the repository's first reading there is none.
        if let Some(document) = document {
            if document["gone"] == true || crate::overview::no_sluice(&document) {
                let words = document["error"]["message"]
                    .as_str()
                    .unwrap_or("the repository has no sluice");
                let _ = lines.send(follow.ended(words)).await;
                return;
            }
            let Ok(moved) = follow.state(reads, &document, &lines).await else {
                return;
            };
            // An outcome's delivery is recorded before its branch's records
            // let it go, so the change of the branch tells of it.
            if (moved || due) && follow.outcomes(reads, &lines).await.is_err() {
                return;
            }
        }
        due = tokio::select! {
            changed = documents.changed() => match changed {
                Ok(()) => false,
                Err(_) => return,
            },
            () = lines.closed() => return,
            () = tokio::time::sleep(BACKSTOP) => true,
        };
    }
}

/// The subscriber left.
struct Left;

/// One follow of a repository's state, while its connection lives.
struct Follow {
    folder: PathBuf,
    /// The position after which each drive's outcomes are read next.
    after: BTreeMap<String, u64>,
    /// Whose outcomes the subscriber reads; everyone's where it names none.
    works: BTreeSet<String>,
    /// What the document said of each branch when it was last read.
    marks: BTreeMap<String, Value>,
    /// Each branch's submissions as last read, each by its digest.
    submissions: BTreeMap<String, BTreeMap<u64, u64>>,
    copies: Option<Value>,
    /// What could not be read, with its words, each said once.
    unread: BTreeMap<String, String>,
}

impl Follow {
    fn of(folder: PathBuf, after: BTreeMap<String, u64>, works: Vec<String>) -> Follow {
        let after = match after.is_empty() {
            true => [(LOCAL.to_string(), 0)].into(),
            false => after,
        };
        Follow {
            folder,
            after,
            works: works.into_iter().collect(),
            marks: BTreeMap::new(),
            submissions: BTreeMap::new(),
            copies: None,
            unread: BTreeMap::new(),
        }
    }

    /// The line of `part`, which names the folder.
    fn line(&self, part: &str, said: Value) -> Value {
        let mut line = json!({ "folder": self.folder });
        line[part] = said;
        line
    }

    /// The last line of a follow, which says why it ended.
    fn ended(&self, words: &str) -> Value {
        self.line("ended", words.into())
    }

    /// Give each copy's age where it changed, and each branch that
    /// `document` gives otherwise than when it was last read, with those of
    /// its submissions that changed: each of them at the first read. Whether
    /// a branch changed.
    async fn state(
        &mut self,
        reads: &impl Reads,
        document: &Value,
        lines: &mpsc::Sender<Value>,
    ) -> Result<bool, Left> {
        let copies = &document["copies"];
        if copies.is_array() && self.copies.as_ref() != Some(copies) {
            self.copies = Some(copies.clone());
            give(lines, self.line("copies", copies.clone())).await?;
        }
        let mut moved = false;
        for view in document["branches"].as_array().into_iter().flatten() {
            let Some(branch) = view["branch"].as_str() else {
                continue;
            };
            let gone = view["gone"] == true;
            let mark = json!([view["version"], view["revision"], gone, view["unread"]]);
            if self.marks.get(branch) == Some(&mark) {
                continue;
            }
            // A branch that could not be read is given so, and hides no
            // other (`a-branch-that-cannot-be-read-is-refused-alone`).
            let read = match view["unread"].as_str() {
                Some(words) => Err(words.to_string()),
                None => reads.read(What::Branch(branch.to_string())).await,
            };
            let mut state = match read {
                Ok(state) => state,
                Err(words) => {
                    let said = json!({ "branch": branch, "unread": words });
                    self.say_unread(branch, words, "branch", said, lines)
                        .await?;
                    continue;
                }
            };
            self.unread.remove(branch);
            let known = self.submissions.entry(branch.to_string()).or_default();
            if let Some(submissions) = state["submissions"].as_array_mut() {
                submissions.retain(|submission| {
                    let Some(id) = submission["id"].as_u64() else {
                        return false;
                    };
                    let now = digest(submission);
                    known.insert(id, now) != Some(now)
                });
            }
            state["branch"] = branch.into();
            state["version"] = view["version"].clone();
            state["revision"] = view["revision"].clone();
            state["gone"] = gone.into();
            self.marks.insert(branch.to_string(), mark);
            moved = true;
            give(lines, self.line("branch", state)).await?;
        }
        Ok(moved)
    }

    /// Give the outcomes of each drive past the position read last, in the
    /// store's order, to the subscriber whose works are among their readers:
    /// whoever asked for it, a submission's submitter or another. The line
    /// gives the position that the subscriber saves with its act.
    async fn outcomes(
        &mut self,
        reads: &impl Reads,
        lines: &mpsc::Sender<Value>,
    ) -> Result<(), Left> {
        for (drive, after) in self.after.clone() {
            let what = What::Outcomes {
                drive: drive.clone(),
                after,
            };
            let key = format!("drive {drive}");
            let read = match reads.read(what).await {
                Ok(read) => read,
                Err(words) => {
                    let said = json!({
                        "drive": drive,
                        "outcomes": [],
                        "position": after,
                        "unread": [{ "error": words }],
                    });
                    self.say_unread(&key, words, "outcomes", said, lines)
                        .await?;
                    continue;
                }
            };
            let position = read["position"].as_u64().unwrap_or(after).max(after);
            // Where a branch could not be read, the position stands before
            // its first outcome: what lies past it is read again with it, so
            // none comes before an earlier one.
            let theirs: Vec<Value> = read["outcomes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|o| {
                    o["delivery"]["number"]
                        .as_u64()
                        .is_some_and(|n| n <= position)
                })
                .filter(|o| self.reads(o))
                .cloned()
                .collect();
            self.after.insert(drive.clone(), position);
            let mut said = json!({
                "drive": drive,
                "outcomes": theirs,
                "position": position,
            });
            let some = !theirs.is_empty();
            match read["unread"]
                .as_array()
                .filter(|unread| !unread.is_empty())
            {
                Some(unread) => {
                    let words = Value::Array(unread.clone()).to_string();
                    said["unread"] = Value::Array(unread.clone());
                    if some {
                        self.unread.insert(key, words);
                        give(lines, self.line("outcomes", said)).await?;
                    } else {
                        self.say_unread(&key, words, "outcomes", said, lines)
                            .await?;
                    }
                }
                None => {
                    self.unread.remove(&key);
                    if some {
                        give(lines, self.line("outcomes", said)).await?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Whether the subscriber reads `outcome`: one of its works is among
    /// the readers that the outcome is owed to.
    fn reads(&self, outcome: &Value) -> bool {
        self.works.is_empty()
            || outcome["delivery"]["readers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .any(|reader| self.works.contains(reader))
    }

    /// Give `said`, that `key` could not be read, once for each `words`; it
    /// is read again at each change and at the backstop.
    async fn say_unread(
        &mut self,
        key: &str,
        words: String,
        part: &str,
        said: Value,
        lines: &mpsc::Sender<Value>,
    ) -> Result<(), Left> {
        if self.unread.get(key) == Some(&words) {
            return Ok(());
        }
        super::log_again(&format!(
            "sluice host: {}: {key} could not be read: {words}",
            self.folder.display()
        ));
        self.unread.insert(key.to_string(), words);
        give(lines, self.line(part, said)).await
    }
}

async fn give(lines: &mpsc::Sender<Value>, line: Value) -> Result<(), Left> {
    lines.send(line).await.map_err(|_| Left)
}

/// What tells a submission's document from one that differs.
fn digest(document: &Value) -> u64 {
    let mut hasher = DefaultHasher::new();
    document.to_string().hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// A repository's records as a test sets them, and each read of them.
    #[derive(Default)]
    struct Fake {
        /// Each branch's submissions, or why it cannot be read.
        branches: Mutex<BTreeMap<String, Result<Vec<Value>, String>>>,
        /// The outcomes of the drive `local`, in its order.
        outcomes: Mutex<Vec<Value>>,
        read: Mutex<Vec<What>>,
    }

    impl Fake {
        fn branch(&self, name: &str, submissions: Vec<Value>) {
            let mut branches = self.branches.lock().unwrap();
            branches.insert(name.into(), Ok(submissions));
        }

        /// The outcome of `id`, numbered `number` and owed to `readers`.
        fn outcome(&self, id: u64, number: u64, readers: &[&str]) {
            self.outcomes.lock().unwrap().push(json!({
                "id": id,
                "delivery": { "number": number, "readers": readers },
            }));
        }

        fn taken(&self) -> Vec<What> {
            std::mem::take(&mut *self.read.lock().unwrap())
        }
    }

    impl Reads for Fake {
        async fn read(&self, what: What) -> Result<Value, String> {
            self.read.lock().unwrap().push(what.clone());
            match what {
                What::Branch(branch) => self.branches.lock().unwrap()[&branch]
                    .clone()
                    .map(|submissions| json!({ "depth": 0, "submissions": submissions })),
                What::Outcomes { drive, after } => {
                    assert_eq!(drive, LOCAL);
                    let past: Vec<Value> = self
                        .outcomes
                        .lock()
                        .unwrap()
                        .iter()
                        .filter(|o| o["delivery"]["number"].as_u64() > Some(after))
                        .cloned()
                        .collect();
                    let last = past.last().and_then(|o| o["delivery"]["number"].as_u64());
                    Ok(json!({ "outcomes": past, "position": last.unwrap_or(after) }))
                }
            }
        }
    }

    /// The repository's document, each branch at its version.
    fn document(branches: &[(&str, u64)]) -> Option<Value> {
        let branches: Vec<Value> = branches
            .iter()
            .map(|(name, version)| json!({ "branch": name, "version": version }))
            .collect();
        Some(json!({ "branches": branches, "copies": [] }))
    }

    fn submission(id: u64, state: &str) -> Value {
        json!({ "id": id, "state": state })
    }

    /// A subscriber of `fake`'s state, past `after` and reading for `works`.
    fn subscriber(
        fake: &Arc<Fake>,
        documents: &watch::Sender<Option<Value>>,
        after: u64,
        works: &[&str],
    ) -> mpsc::Receiver<Value> {
        let follow = Follow::of(
            "/r".into(),
            [(LOCAL.to_string(), after)].into(),
            works.iter().map(|w| w.to_string()).collect(),
        );
        let (tx, rx) = mpsc::channel(1);
        let (fake, documents) = (fake.clone(), documents.subscribe());
        tokio::spawn(async move { following(&*fake, documents, follow, tx).await });
        rx
    }

    /// Each line that comes within a second.
    async fn lines(rx: &mut mpsc::Receiver<Value>) -> Vec<Value> {
        let mut lines = Vec::new();
        while let Ok(Some(line)) = tokio::time::timeout(Duration::from_secs(1), rx.recv()).await {
            assert_eq!(line["folder"], "/r", "{line}");
            lines.push(line);
        }
        lines
    }

    /// The numbers of the submissions that each branch line of `lines`
    /// gives, by its branch.
    fn given(lines: &[Value]) -> Vec<(String, Vec<u64>)> {
        lines
            .iter()
            .filter(|l| l["branch"].is_object())
            .map(|l| {
                let ids = l["branch"]["submissions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|s| s["id"].as_u64())
                    .collect();
                (l["branch"]["branch"].as_str().unwrap().to_string(), ids)
            })
            .collect()
    }

    /// The numbers of the submissions whose outcomes `lines` give, and the
    /// last position.
    fn heard(lines: &[Value]) -> (Vec<u64>, Option<u64>) {
        let told: Vec<&Value> = lines
            .iter()
            .map(|l| &l["outcomes"])
            .filter(|o| o.is_object())
            .collect();
        let ids = told
            .iter()
            .flat_map(|o| o["outcomes"].as_array().unwrap())
            .filter_map(|o| o["id"].as_u64())
            .collect();
        (ids, told.last().and_then(|o| o["position"].as_u64()))
    }

    /// listener-feed's "A connection made again": the first lines give each
    /// branch whole, its finished submissions too; a change gives the
    /// branch that changed with what changed in it alone; and a connection
    /// made again gives the whole as it then stands.
    #[tokio::test(start_paused = true)]
    async fn a_connection_gives_the_whole_then_each_change() {
        let fake = Arc::new(Fake::default());
        fake.branch(
            "main",
            vec![submission(1, "landed"), submission(2, "queued")],
        );
        fake.branch("bolt/x", vec![submission(3, "testing")]);
        let documents = watch::Sender::new(None);
        let mut rx = subscriber(&fake, &documents, 0, &[]);
        assert!(lines(&mut rx).await.is_empty(), "nothing is read yet");

        documents.send_replace(document(&[("main", 1), ("bolt/x", 1)]));
        let whole = lines(&mut rx).await;
        assert_eq!(
            given(&whole),
            [
                ("main".to_string(), vec![1, 2]),
                ("bolt/x".to_string(), vec![3])
            ]
        );
        assert_eq!(whole[1]["branch"]["version"], 1, "{whole:?}");

        fake.branch(
            "main",
            vec![submission(1, "landed"), submission(2, "failed")],
        );
        documents.send_replace(document(&[("main", 2), ("bolt/x", 1)]));
        let change = lines(&mut rx).await;
        assert_eq!(given(&change), [("main".to_string(), vec![2])]);
        assert_eq!(change[0]["branch"]["submissions"][0]["state"], "failed");
        assert_eq!(change[0]["branch"]["version"], 2);

        drop(rx);
        let mut again = subscriber(&fake, &documents, 0, &[]);
        assert_eq!(
            given(&lines(&mut again).await),
            [
                ("main".to_string(), vec![1, 2]),
                ("bolt/x".to_string(), vec![3])
            ]
        );
    }

    /// Each outcome past the subscriber's position comes in the store's
    /// order, after the state it is of, with the position to save.
    #[tokio::test(start_paused = true)]
    async fn an_outcome_comes_after_the_position_given() {
        let fake = Arc::new(Fake::default());
        fake.branch(
            "main",
            vec![submission(1, "landed"), submission(2, "landed")],
        );
        fake.outcome(1, 4, &["unit/a"]);
        fake.outcome(2, 6, &["unit/b"]);
        let documents = watch::Sender::new(document(&[("main", 1)]));
        let mut rx = subscriber(&fake, &documents, 4, &[]);
        let first = lines(&mut rx).await;
        assert_eq!(heard(&first), (vec![2], Some(6)));
        assert!(first.last().unwrap()["outcomes"].is_object(), "{first:?}");

        fake.outcome(3, 9, &["unit/a"]);
        documents.send_replace(document(&[("main", 2)]));
        assert_eq!(heard(&lines(&mut rx).await), (vec![3], Some(9)));
    }

    /// An outcome is heard by whoever it is owed to, whoever asked for it:
    /// each of its readers, and no other. No submitter is named anywhere.
    #[tokio::test(start_paused = true)]
    async fn an_outcome_is_heard_by_each_reader_it_is_owed_to() {
        let fake = Arc::new(Fake::default());
        fake.branch("main", Vec::new());
        fake.outcome(1, 1, &["unit/a", "unit/b"]);
        fake.outcome(2, 2, &["unit/a"]);
        fake.outcome(3, 3, &["pull/7"]);
        let documents = watch::Sender::new(document(&[("main", 1)]));
        for (works, ids) in [
            (vec!["unit/a"], vec![1, 2]),
            (vec!["unit/b"], vec![1]),
            (vec!["unit/b", "pull/7"], vec![1, 3]),
            (vec!["unit/c"], vec![]),
            (vec![], vec![1, 2, 3]),
        ] {
            let mut rx = subscriber(&fake, &documents, 0, &works);
            assert_eq!(heard(&lines(&mut rx).await).0, ids, "{works:?}");
        }
    }

    /// listener-feed's "sluice host starts again": the subscriber connects
    /// again with the position that it saved, and gets nothing twice and
    /// misses nothing; one that saved none gets it again, by the same
    /// number.
    #[tokio::test(start_paused = true)]
    async fn sluice_host_keeps_no_position_of_a_subscriber() {
        let fake = Arc::new(Fake::default());
        fake.branch("main", Vec::new());
        fake.outcome(1, 5, &["unit/a"]);
        let documents = watch::Sender::new(document(&[("main", 1)]));
        let mut rx = subscriber(&fake, &documents, 0, &["unit/a"]);
        let (ids, saved) = heard(&lines(&mut rx).await);
        assert_eq!((ids, saved), (vec![1], Some(5)));
        drop(rx);
        fake.outcome(2, 8, &["unit/a"]);

        let mut rx = subscriber(&fake, &documents, saved.unwrap(), &["unit/a"]);
        assert_eq!(heard(&lines(&mut rx).await), (vec![2], Some(8)));
        let mut rx = subscriber(&fake, &documents, 0, &["unit/a"]);
        assert_eq!(heard(&lines(&mut rx).await).0, [1, 2]);
    }

    /// While no branch changes, no branch is read and no line comes; an
    /// outcome that no change told of, such as one that another host
    /// recorded, comes within the minute.
    #[tokio::test(start_paused = true)]
    async fn a_quiet_repository_reads_no_branch() {
        let fake = Arc::new(Fake::default());
        fake.branch("main", vec![submission(1, "landed")]);
        let documents = watch::Sender::new(document(&[("main", 1)]));
        let mut rx = subscriber(&fake, &documents, 0, &[]);
        lines(&mut rx).await;
        fake.taken();
        let quiet = tokio::time::timeout(Duration::from_secs(3600), rx.recv()).await;
        assert!(quiet.is_err(), "{quiet:?}");
        let read = fake.taken();
        assert!(
            !read.iter().any(|w| matches!(w, What::Branch(_))),
            "{read:?}"
        );

        fake.outcome(1, 2, &["unit/a"]);
        let line = tokio::time::timeout(BACKSTOP, rx.recv())
            .await
            .expect("within the minute")
            .unwrap();
        assert_eq!(heard(&[line]), (vec![1], Some(2)));
    }

    /// A branch that cannot be read is said once, hides no other, and is
    /// given whole once it reads.
    #[tokio::test(start_paused = true)]
    async fn a_branch_that_cannot_be_read_is_said_once_and_given_once_it_reads() {
        let fake = Arc::new(Fake::default());
        let refused = Err("no such object".to_string());
        fake.branches.lock().unwrap().insert("main".into(), refused);
        fake.branch("bolt/x", vec![submission(3, "queued")]);
        let documents = watch::Sender::new(document(&[("main", 1), ("bolt/x", 1)]));
        let mut rx = subscriber(&fake, &documents, 0, &[]);
        let first = lines(&mut rx).await;
        assert!(
            first
                .iter()
                .any(|l| l["branch"]["unread"] == "no such object"),
            "{first:?}"
        );
        assert!(first.iter().any(|l| l["branch"]["branch"] == "bolt/x"));
        documents.send_replace(document(&[("main", 1), ("bolt/x", 1)]));
        assert!(lines(&mut rx).await.is_empty(), "said once");

        fake.branch("main", vec![submission(1, "landed")]);
        documents.send_replace(document(&[("main", 1), ("bolt/x", 1)]));
        assert_eq!(
            given(&lines(&mut rx).await),
            [("main".to_string(), vec![1])]
        );
    }

    /// A repository gone ends the follow, in the words of its document.
    #[tokio::test(start_paused = true)]
    async fn a_repository_gone_ends_the_follow() {
        let fake = Arc::new(Fake::default());
        let documents = watch::Sender::new(document(&[]));
        let mut rx = subscriber(&fake, &documents, 0, &[]);
        lines(&mut rx).await;
        documents.send_replace(Some(
            json!({ "gone": true, "error": { "message": "/r is gone" } }),
        ));
        let last = lines(&mut rx).await;
        assert_eq!(last, [json!({ "folder": "/r", "ended": "/r is gone" })]);
        assert!(rx.recv().await.is_none());
    }
}
