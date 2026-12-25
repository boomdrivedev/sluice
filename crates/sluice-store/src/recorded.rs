//! The records seam that commits each write's events to the stores of the
//! drives its submissions carry, around the one that writes the records.
//!
//! The branch's records stay the queue's records: they decide each round,
//! and the store does not. Every method but `write` asks the records held.
//! A write reads the drive of each submission its events name, then asks
//! the records, and commits its events only once they took it: to each
//! drive's store, in the order the write adds them to the branch's log. A
//! store that fails is said once on the host's log, and the write stands.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use anyhow::Result;
use serde::Deserialize;
use sluice_core::records::{finished_file, finished_name, submission_file, BRANCH_FILE};
use sluice_seams::{
    Carried, Changes, Guard, ReadRefused, ResultAsk, Rev, RunLogs, Snapshot, State, TaskProgress,
    Written,
};

use crate::drive::{Drive, Stores};
use crate::written::{self, Event};

/// A branch's records, `records`, whose writes are committed to the store
/// of each drive their submissions carry; or, with no store, the records
/// alone.
pub struct Recorded<R> {
    records: R,
    store: Option<Store>,
}

/// The stores a repository's writes are committed to.
struct Store {
    repository: String,
    stores: Arc<Stores>,
}

/// The events of a write, each beside the drives it goes to, in the log's
/// order.
type Routed = Vec<(Event, Vec<Drive>)>;

impl<R: State> Recorded<R> {
    /// `records`, of the repository `repository` as sluice names it, its
    /// writes committed to the store of each drive among `stores` that
    /// their submissions carry.
    pub fn new(records: R, repository: &str, stores: Arc<Stores>) -> Recorded<R> {
        Recorded {
            records,
            store: Some(Store {
                repository: repository.to_owned(),
                stores,
            }),
        }
    }

    /// `records` alone, committing to no store: a binding made outside the
    /// host process, which writes no records.
    pub fn alone(records: R) -> Recorded<R> {
        Recorded {
            records,
            store: None,
        }
    }

    /// The records it holds.
    pub fn records(&self) -> &R {
        &self.records
    }

    /// The records it holds as `change` makes them, committing to the same
    /// store.
    pub fn map(self, change: impl FnOnce(R) -> R) -> Recorded<R> {
        Recorded {
            records: change(self.records),
            store: self.store,
        }
    }

    /// The events of `changes`, a write of `branch`, each beside the drives
    /// it goes to: the drive of each submission it names, read before the
    /// write from the documents it puts, else the records as held, then
    /// the finished records; a result's submissions from its candidate in
    /// the `branch.json` it puts, else the one held. An event goes to each
    /// drive once, and to `local` where its submissions carry none. A
    /// submission or a candidate whose record cannot be read sends its
    /// event to `local`, which never syncs, so no event reaches a drive it
    /// was not named for, and the host's log says so once, naming the
    /// branch and the number.
    fn route(&self, store: &Store, branch: &str, changes: &Changes) -> Result<Routed> {
        let events = written::events(&store.repository, branch, changes)?;
        let mut held = None;
        let mut drives: BTreeMap<u64, Option<Drive>> = BTreeMap::new();
        let mut unread: BTreeSet<String> = BTreeSet::new();
        let mut routed = Vec::with_capacity(events.len());
        for (event, named) in events {
            let named = match (&event, named.is_empty()) {
                (Event::Judged(judged), true) => {
                    let combination = Rev::new(&judged.combination.0);
                    let found = self
                        .held(branch, &mut held)
                        .and_then(|snapshot| snapshot.files.get(BRANCH_FILE))
                        .and_then(|doc| written::candidate(branch, doc, &combination).ok())
                        .flatten();
                    match found {
                        Some(named) => named,
                        None => {
                            unread.insert(format!("the candidate of {}", combination.0));
                            Vec::new()
                        }
                    }
                }
                _ => named,
            };
            let mut to: Vec<Drive> = Vec::new();
            for id in named {
                let read = drives.entry(id).or_insert_with(|| {
                    let read = self.drive(branch, changes, id, &mut held);
                    if read.is_none() {
                        unread.insert(format!("#{id}"));
                    }
                    read
                });
                let drive = read.clone().unwrap_or_else(Drive::local);
                if !to.contains(&drive) {
                    to.push(drive);
                }
            }
            if to.is_empty() {
                to.push(Drive::local());
            }
            routed.push((event, to));
        }
        if !unread.is_empty() {
            store.stores.say(&format!(
                "the records of {}'s {branch} hold no record of {} that reads, so its events of \
                 this write go to the store {}",
                store.repository,
                unread.into_iter().collect::<Vec<_>>().join(", "),
                Drive::local().store(),
            ));
        }
        Ok(routed)
    }

    /// `branch`'s records as held, with no fetch, read once at the first
    /// need and kept in `kept`; `None` where they do not read.
    fn held<'k>(
        &self,
        branch: &str,
        kept: &'k mut Option<Option<Snapshot>>,
    ) -> Option<&'k Snapshot> {
        kept.get_or_insert_with(|| self.records.read_held(branch).ok())
            .as_ref()
    }

    /// The drive submission `id`'s record names, read from the document the
    /// write `changes` puts, else from the records as held, kept in `held`,
    /// then the finished records: `local` where it names none, and `None`
    /// where no record of it reads.
    fn drive(
        &self,
        branch: &str,
        changes: &Changes,
        id: u64,
        held: &mut Option<Option<Snapshot>>,
    ) -> Option<Drive> {
        #[derive(Deserialize)]
        struct Record {
            #[serde(default)]
            drive: Option<String>,
        }
        let put = changes
            .put
            .get(&submission_file(id))
            .or_else(|| changes.put.get(&finished_file(id)))
            .cloned();
        let bytes = match put {
            Some(bytes) => Some(bytes),
            None => self
                .held(branch, held)
                .and_then(|snapshot| snapshot.files.get(&submission_file(id)).cloned())
                .or_else(|| {
                    self.records
                        .read_finished(branch, &finished_name(id))
                        .ok()
                        .flatten()
                }),
        }?;
        let record: Record = serde_json::from_slice(&bytes).ok()?;
        Some(
            record
                .drive
                .as_deref()
                .map_or_else(Drive::local, Drive::named),
        )
    }

    /// Commits `routed`, the events of a write the records took, to each
    /// drive's store, in the order each drive first appears, each store's
    /// events in the log's order; or says once for each store why it could
    /// not, naming the store, the repository and the branch. A store that
    /// fails holds back no other.
    fn commit(store: &Store, branch: &str, routed: Result<Routed>) {
        let routed = match routed {
            Ok(routed) => routed,
            Err(error) => {
                store.stores.say(&format!(
                    "no store holds events of this write of {}'s {branch}, which stands: \
                     {error:#}",
                    store.repository,
                ));
                return;
            }
        };
        let mut order: Vec<&Drive> = Vec::new();
        for (_, drives) in &routed {
            for drive in drives {
                if !order.contains(&drive) {
                    order.push(drive);
                }
            }
        }
        for drive in order {
            let events: Vec<Event> = routed
                .iter()
                .filter(|(_, drives)| drives.contains(drive))
                .map(|(event, _)| event.clone())
                .collect();
            if let Err(error) = store.stores.commit(drive, events) {
                store.stores.say(&format!(
                    "the store {} holds no events of this write of {}'s {branch}, which stands: \
                     {error:#}",
                    drive.store(),
                    store.repository,
                ));
            }
        }
    }
}

impl<R> std::ops::Deref for Recorded<R> {
    type Target = R;

    fn deref(&self) -> &R {
        &self.records
    }
}

impl<R: State> State for Recorded<R> {
    fn lock<'a>(&'a self, branch: &str) -> Result<Option<Box<dyn Guard + 'a>>> {
        self.records.lock(branch)
    }

    fn wait_lock<'a>(&'a self, branch: &str) -> Result<Box<dyn Guard + 'a>> {
        self.records.wait_lock(branch)
    }

    fn read(&self, branch: &str) -> Result<Snapshot> {
        self.records.read(branch)
    }

    fn read_held(&self, branch: &str) -> Result<Snapshot> {
        self.records.read_held(branch)
    }

    fn stale(&self, branch: &str) -> Option<ReadRefused> {
        self.records.stale(branch)
    }

    fn refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        self.records.refusal(branch)
    }

    fn keep_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        self.records.keep_refusal(branch, doc)
    }

    fn intake_refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        self.records.intake_refusal(branch)
    }

    fn keep_intake_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        self.records.keep_intake_refusal(branch, doc)
    }

    fn pool_refusal(&self, branch: &str) -> Result<Option<Vec<u8>>> {
        self.records.pool_refusal(branch)
    }

    fn keep_pool_refusal(&self, branch: &str, doc: Option<&[u8]>) -> Result<()> {
        self.records.keep_pool_refusal(branch, doc)
    }

    fn beat(&self, host: &str, beat: &[u8]) -> Result<()> {
        self.records.beat(host, beat)
    }

    fn beats(&self) -> Result<BTreeMap<String, (String, Vec<u8>)>> {
        self.records.beats()
    }

    fn observed_beat(&self, host: &str) -> Result<Option<(String, String)>> {
        self.records.observed_beat(host)
    }

    fn observe_beat(&self, host: &str, marker: &str, at: &str) -> Result<()> {
        self.records.observe_beat(host, marker, at)
    }

    fn observed(&self, branch: &str) -> Result<Option<(u64, String)>> {
        self.records.observed(branch)
    }

    fn observe(&self, branch: &str, version: u64, at: &str) -> Result<()> {
        self.records.observe(branch, version, at)
    }

    fn held_pushed(&self, branch: &str) -> Result<Option<String>> {
        self.records.held_pushed(branch)
    }

    fn note_held_pushed(&self, branch: &str, at: &str) -> Result<()> {
        self.records.note_held_pushed(branch, at)
    }

    fn pool_waits(&self, branch: &str) -> Result<BTreeMap<String, String>> {
        self.records.pool_waits(branch)
    }

    fn keep_pool_waits(&self, branch: &str, waits: &BTreeMap<String, String>) -> Result<()> {
        self.records.keep_pool_waits(branch, waits)
    }

    fn publish_head(&self, branch: &str, head: &Rev) -> Result<()> {
        self.records.publish_head(branch, head)
    }

    fn unpublish_head(&self, branch: &str, head: &Rev) -> Result<()> {
        self.records.unpublish_head(branch, head)
    }

    fn publish_candidate(&self, branch: &str, id: &str, rev: &Rev) -> Result<()> {
        self.records.publish_candidate(branch, id, rev)
    }

    fn unpublish_candidate(&self, branch: &str, id: &str) -> Result<()> {
        self.records.unpublish_candidate(branch, id)
    }

    fn fetch_work(&self, branch: &str) -> Result<()> {
        self.records.fetch_work(branch)
    }

    fn fetch_candidate(&self, branch: &str, id: &str) -> Result<()> {
        self.records.fetch_candidate(branch, id)
    }

    fn carry(&self, branch: &str) -> Result<Carried> {
        self.records.carry(branch)
    }

    fn closed_homes(&self, branch: &str) -> Result<Vec<String>> {
        self.records.closed_homes(branch)
    }

    fn read_in(&self, branch: &str, home: &str) -> Result<Snapshot> {
        self.records.read_in(branch, home)
    }

    fn read_finished_in(&self, branch: &str, home: &str, name: &str) -> Result<Option<Vec<u8>>> {
        self.records.read_finished_in(branch, home, name)
    }

    fn read_finished(&self, branch: &str, name: &str) -> Result<Option<Vec<u8>>> {
        self.records.read_finished(branch, name)
    }

    fn read_finished_held(&self, branch: &str, name: &str) -> Result<Option<Vec<u8>>> {
        self.records.read_finished_held(branch, name)
    }

    fn read_all_finished(&self, branch: &str) -> Result<BTreeMap<String, Vec<u8>>> {
        self.records.read_all_finished(branch)
    }

    /// The records' write, and, once they took it, its events committed to
    /// the store of each drive their submissions carry, read before the
    /// write, so a landing that moves its submissions to the finished
    /// records in the same write still finds them. A write refused, or one
    /// that changes nothing, commits nothing.
    fn write(&self, branch: &str, read_at: u64, changes: Changes) -> Result<Written> {
        let Some(store) = &self.store else {
            return self.records.write(branch, read_at, changes);
        };
        let events = match changes.is_empty() {
            true => None,
            false => Some(self.route(store, branch, &changes)),
        };
        let written = self.records.write(branch, read_at, changes)?;
        if let (Written::Written(_), Some(events)) = (written, events) {
            Recorded::<R>::commit(store, branch, events);
        }
        Ok(written)
    }

    fn branches(&self) -> Result<Vec<String>> {
        self.records.branches()
    }

    fn allocate_id(&self, branch: &str) -> Result<u64> {
        self.records.allocate_id(branch)
    }

    fn results_for(&self, branch: &str, ask: &ResultAsk) -> Result<Vec<u8>> {
        self.records.results_for(branch, ask)
    }

    fn verifies_own(&self, branch: &str, at: &Rev) -> Result<bool> {
        self.records.verifies_own(branch, at)
    }

    fn record_results(&self, lines: &[u8]) -> Result<()> {
        self.records.record_results(lines)
    }

    fn add_signed(&self, branch: &str, signer: &str, path: &str, record: &[u8]) -> Result<()> {
        self.records.add_signed(branch, signer, path, record)
    }

    fn keep_logs(&self, branch: &str, candidate: &str, logs: &RunLogs) -> Result<RunLogs> {
        self.records.keep_logs(branch, candidate, logs)
    }

    fn progress(&self, branch: &str) -> Result<BTreeMap<String, Vec<TaskProgress>>> {
        self.records.progress(branch)
    }

    fn put_progress(
        &self,
        branch: &str,
        candidate: &str,
        tasks: Option<&[TaskProgress]>,
    ) -> Result<()> {
        self.records.put_progress(branch, candidate, tasks)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use serde_json::json;
    use sluice_core::records::{Event as Line, LogLine, LOG_FILE, LOG_SCHEMA};
    use sluice_fakes::Fakes;
    use tracing_subscriber::layer::{Context, SubscriberExt};
    use tracing_subscriber::Layer;
    use weir_resident::kit::{self, Setup};

    use super::*;

    const HEAD: &str = "3f2a9c1e5b7d4f6a8c0e2b4d6f8a0c2e4b6d8f0a";

    const COMBINATION: &str = "9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d";
    const TO: &str = "5c4b3a2f1e0d9e8d7c6b5a4f3e2d1c0b9a8f7e6d";

    /// A write that submits #`id` to `main`: its `submitted` line and its
    /// document, which names no drive.
    fn submit(id: u64) -> Changes {
        submit_to(id, None)
    }

    /// A write that appends `lines` to `main`'s log and puts `put`.
    fn appended(lines: &[Line], put: &[(String, serde_json::Value)]) -> Changes {
        let mut log = Vec::new();
        for event in lines {
            let line = LogLine {
                schema: LOG_SCHEMA.into(),
                at: "2026-11-30T09:20:00Z".into(),
                event: event.clone(),
            };
            log.extend(serde_json::to_vec(&line).unwrap());
            log.push(b'\n');
        }
        let mut changes = Changes::default();
        changes.append.insert(LOG_FILE.into(), log);
        for (path, doc) in put {
            changes
                .put
                .insert(path.clone(), serde_json::to_vec(doc).unwrap());
        }
        changes
    }

    /// `main`'s `branch.json`, its one candidate the combination
    /// [`COMBINATION`] of `submissions`.
    fn branch(submissions: &[u64]) -> (String, serde_json::Value) {
        (
            BRANCH_FILE.to_string(),
            json!({
                "schema": "sluice/branch@1",
                "branch": "main",
                "log": LOG_FILE,
                "candidates": [{
                    "id": "c1",
                    "on": TO,
                    "submissions": submissions,
                    "revision": COMBINATION,
                    "state": "testing",
                }],
            }),
        )
    }

    fn testing(submissions: &[u64]) -> Line {
        Line::Testing {
            combination: Rev::new(COMBINATION),
            submissions: submissions.to_vec(),
            place: "p".into(),
        }
    }

    fn passed() -> Line {
        Line::Result {
            combination: Rev::new(COMBINATION),
            result: "passed".into(),
            failed: vec![],
        }
    }

    /// A write that submits #`id` to `main`, its document naming `drive`.
    fn submit_to(id: u64, drive: Option<&str>) -> Changes {
        let line = LogLine {
            schema: LOG_SCHEMA.into(),
            at: "2026-11-30T09:15:00Z".into(),
            event: Line::Submitted {
                id,
                head: Rev::new(HEAD),
            },
        };
        let mut log = serde_json::to_vec(&line).unwrap();
        log.push(b'\n');
        let mut doc = json!({
            "schema": "sluice/submission@1",
            "id": id,
            "branch": "main",
            "head": HEAD,
            "from": { "agent": "claude", "worktree": "feature" },
            "submitted": "2026-11-30T09:15:00Z",
            "after": [],
            "priority": 0,
            "attempt": 1,
            "state": "queued",
        });
        if let Some(drive) = drive {
            doc["drive"] = json!(drive);
        }
        let mut changes = Changes::default();
        changes.append.insert(LOG_FILE.into(), log);
        changes
            .put
            .insert(submission_file(id), serde_json::to_vec(&doc).unwrap());
        changes
    }

    struct Harness {
        fakes: Fakes,
        recorded: Recorded<sluice_fakes::FakeState>,
        stores: Arc<Stores>,
        host: std::path::PathBuf,
    }

    /// `test` run in the kit, off its runtime as sluice's core runs, over
    /// the records of `o/r` in the fakes, with the stores of a host folder
    /// in the kit's state folder on the kit's tasks, shut at its end.
    fn in_harness(test: impl FnOnce(&Harness) + Send + 'static) {
        kit::run(Setup::default(), |kit| async move {
            let host = kit.state().join("host");
            std::fs::create_dir_all(&host).unwrap();
            let stores = Arc::new(Stores::new(
                &host,
                kit.tasks(),
                crate::drive::SPOKEN,
                crate::drive::tests::build(),
            ));
            let fakes = Fakes::new();
            let records = Fakes::of(fakes.world.clone()).state;
            let recorded = Recorded::new(records, "o/r", stores.clone());
            let h = Harness {
                fakes,
                recorded,
                stores: stores.clone(),
                host,
            };
            kit.tasks().core(move |_| test(&h)).await;
            stores.shut().await;
        });
    }

    /// Writes `changes` to `main` from the version read, holding its lock.
    fn write(h: &Harness, changes: Changes) -> Written {
        write_to(&h.recorded, changes)
    }

    /// Writes `changes` to `recorded`'s `main` from the version read,
    /// holding its lock.
    fn write_to(recorded: &Recorded<sluice_fakes::FakeState>, changes: Changes) -> Written {
        let _lock = recorded.lock("main").unwrap().unwrap();
        let read = recorded.read("main").unwrap();
        recorded.write("main", read.version, changes).unwrap()
    }

    fn submissions(h: &Harness) -> Vec<i64> {
        h.stores
            .rows(&Drive::local(), "select submission from submissions")
            .unwrap()
            .iter()
            .map(|row| row["submission"].as_i64().unwrap())
            .collect()
    }

    fn opened(h: &Harness) -> bool {
        h.host.join("stores/sluice_local").exists()
    }

    #[test]
    fn a_write_taken_commits_its_events() {
        in_harness(|h| {
            assert!(matches!(write(h, submit(4)), Written::Written(_)));
            assert!(h.fakes.world.files("main").contains_key(LOG_FILE));
            assert_eq!(submissions(h), [4]);
        });
    }

    #[test]
    fn a_refused_write_commits_nothing() {
        in_harness(|h| {
            h.fakes.world.interfere_next_write();
            assert_eq!(write(h, submit(4)), Written::Refused);
            assert!(!opened(h), "a refused write opens no store");
            assert_eq!(submissions(h), Vec::<i64>::new());
        });
    }

    #[test]
    fn a_write_that_changes_nothing_commits_nothing() {
        in_harness(|h| {
            write(h, Changes::default());
            assert!(!opened(h), "a write that changes nothing opens no store");
        });
    }

    /// Each event a warning carries, as its message and its fields.
    #[derive(Clone, Default)]
    struct Warnings(Arc<Mutex<Vec<String>>>);

    impl<S: tracing::Subscriber> Layer<S> for Warnings {
        fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
            if *event.metadata().level() != tracing::Level::WARN {
                return;
            }
            struct Text(String);
            impl tracing::field::Visit for Text {
                fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn fmt::Debug) {
                    self.0.push_str(&format!(" {}={value:?}", field.name()));
                }
            }
            use std::fmt;
            let mut text = Text(String::new());
            event.record(&mut text);
            self.0.lock().unwrap().push(text.0);
        }
    }

    #[test]
    fn a_failing_store_leaves_the_write_standing() {
        in_harness(|h| {
            std::fs::write(h.host.join("stores"), "not a folder").unwrap();
            let warnings = Warnings::default();
            let subscriber = tracing_subscriber::registry().with(warnings.clone());
            let written = tracing::subscriber::with_default(subscriber, || write(h, submit(4)));
            assert!(matches!(written, Written::Written(_)));
            let log = String::from_utf8(h.fakes.world.files("main")[LOG_FILE].clone()).unwrap();
            assert!(log.contains("\"submitted\""), "{log}");
            let warnings = warnings.0.lock().unwrap().clone();
            assert_eq!(warnings.len(), 1, "{warnings:?}");
            for named in ["sluice_local", "o/r", "main"] {
                assert!(warnings[0].contains(named), "{named} in {}", warnings[0]);
            }
        });
    }

    /// A submission whose record names the drive `host`, as one carried
    /// from another home keeps its drive, leaves its write standing: no
    /// store opens, since `sluice_host` is the store of the host and no
    /// drive's, and the one warning names it and the branch.
    #[test]
    fn a_submission_to_the_drive_host_leaves_its_write_standing() {
        in_harness(|h| {
            let warnings = Warnings::default();
            let subscriber = tracing_subscriber::registry().with(warnings.clone());
            let written = tracing::subscriber::with_default(subscriber, || {
                write(h, submit_to(4, Some("host")))
            });
            assert!(matches!(written, Written::Written(_)));
            let log = String::from_utf8(h.fakes.world.files("main")[LOG_FILE].clone()).unwrap();
            assert!(log.contains("\"submitted\""), "{log}");
            assert!(!folder(h, "host"), "no store of the drive host opened");
            let warnings = warnings.0.lock().unwrap().clone();
            assert_eq!(warnings.len(), 1, "{warnings:?}");
            for named in ["sluice_host", "main"] {
                assert!(warnings[0].contains(named), "{named} in {}", warnings[0]);
            }
        });
    }

    /// The events of `drive`'s store, by name, each with the submissions
    /// it names: its own, or its combination's.
    fn held(h: &Harness, drive: &str) -> Vec<(String, serde_json::Value)> {
        h.stores
            .events(&Drive::named(drive))
            .unwrap()
            .into_iter()
            .map(|(name, args)| {
                let named = args
                    .get("submissions")
                    .or_else(|| args.get("submission"))
                    .cloned()
                    .unwrap_or_default();
                (name, named)
            })
            .collect()
    }

    fn folder(h: &Harness, drive: &str) -> bool {
        h.host.join(format!("stores/sluice_{drive}")).exists()
    }

    /// A submission's events go to the store of the drive its record
    /// names, read from the write's document or, where it puts none, the
    /// records held; and no other store opens.
    #[test]
    fn a_submissions_events_go_to_its_drive() {
        in_harness(|h| {
            write(h, submit_to(4, Some("d1")));
            write(h, appended(&[testing(&[4])], &[]));
            assert_eq!(
                held(h, "d1"),
                [
                    ("v1.Submitted".to_string(), json!(4)),
                    ("v1.Combined".to_string(), json!([4])),
                ]
            );
            assert!(!folder(h, "local"), "no event of the write is local's");
        });
    }

    /// A combination of two drives' submissions puts its events once in
    /// each drive's store, each submission's own in its own: a result
    /// read from the candidate the records hold where its write puts no
    /// `branch.json`, and a landing from the finished records it puts.
    #[test]
    fn a_combination_of_two_drives_goes_to_both() {
        in_harness(|h| {
            write(h, submit_to(4, Some("d1")));
            write(h, submit_to(5, None));
            write(h, appended(&[testing(&[4, 5])], &[branch(&[4, 5])]));
            write(h, appended(&[passed()], &[]));
            let finished = |id: u64, drive: Option<&str>| {
                let doc: serde_json::Value =
                    serde_json::from_slice(&submit_to(id, drive).put[&submission_file(id)])
                        .unwrap();
                (finished_file(id), doc)
            };
            write(
                h,
                appended(
                    &[Line::Landed {
                        ids: vec![4, 5],
                        to: Rev::new(TO),
                        beside: false,
                    }],
                    &[finished(4, Some("d1")), finished(5, None)],
                ),
            );
            let shared = [
                ("v1.Combined".to_string(), json!([4, 5])),
                ("v1.Judged".to_string(), json!(null)),
                ("v1.Landed".to_string(), json!([4, 5])),
            ];
            for (drive, own) in [("d1", 4), ("local", 5)] {
                let mut expected = vec![("v1.Submitted".to_string(), json!(own))];
                expected.extend(shared.iter().cloned());
                assert_eq!(held(h, drive), expected, "{drive}");
            }
        });
    }

    /// Two repositories of one host, their writes taking turns, each submit to
    /// `main`, combine, pass and land there. The host's one store of `local`
    /// holds each one's submission, its combination, its result and its
    /// landing, in that order, each event naming its own repository and its
    /// own submission.
    #[test]
    fn two_repositories_landings_go_to_one_store_each_naming_its_own() {
        in_harness(|h| {
            let other = Fakes::new();
            let theirs = Recorded::new(
                Fakes::of(other.world.clone()).state,
                "o/b",
                h.stores.clone(),
            );
            let both = [(&h.recorded, 4), (&theirs, 7)];
            for (recorded, id) in both {
                write_to(recorded, submit(id));
            }
            for (recorded, id) in both {
                write_to(recorded, appended(&[testing(&[id])], &[branch(&[id])]));
            }
            for (recorded, _) in both {
                write_to(recorded, appended(&[passed()], &[]));
            }
            for (recorded, id) in both {
                let doc: serde_json::Value =
                    serde_json::from_slice(&submit(id).put[&submission_file(id)]).unwrap();
                let landed = Line::Landed {
                    ids: vec![id],
                    to: Rev::new(TO),
                    beside: false,
                };
                write_to(recorded, appended(&[landed], &[(finished_file(id), doc)]));
            }
            let events = h.stores.events(&Drive::local()).unwrap();
            assert_eq!(events.len(), 8, "{events:?}");
            for (repository, id) in [("o/r", 4), ("o/b", 7)] {
                let named: Vec<&(String, serde_json::Value)> = events
                    .iter()
                    .filter(|(_, args)| args["repository"] == repository)
                    .collect();
                let names: Vec<&str> = named.iter().map(|(name, _)| name.as_str()).collect();
                assert_eq!(
                    names,
                    ["v1.Submitted", "v1.Combined", "v1.Judged", "v1.Landed"],
                    "{repository}: {events:?}"
                );
                assert_eq!(named[0].1["submission"], json!(id), "{repository}");
                assert_eq!(named[1].1["submissions"], json!([id]), "{repository}");
                assert_eq!(named[3].1["submissions"], json!([id]), "{repository}");
            }
        });
    }

    /// A submission whose record names no drive goes to the drive `local`.
    #[test]
    fn a_submission_with_no_drive_goes_to_local() {
        in_harness(|h| {
            write(h, submit(4));
            write(h, appended(&[testing(&[4])], &[]));
            assert_eq!(
                held(h, "local"),
                [
                    ("v1.Submitted".to_string(), json!(4)),
                    ("v1.Combined".to_string(), json!([4])),
                ]
            );
            let stores: Vec<String> = std::fs::read_dir(h.host.join("stores"))
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            assert_eq!(stores, ["sluice_local"]);
        });
    }

    /// A submission or a candidate whose record cannot be read sends its
    /// event to `local`, beside the drives the others name, and the host's
    /// log says so once, naming the branch and the number.
    #[test]
    fn a_record_that_cannot_be_read_goes_to_local() {
        in_harness(|h| {
            write(h, submit_to(4, Some("d1")));
            let warnings = Warnings::default();
            let subscriber = tracing_subscriber::registry().with(warnings.clone());
            tracing::subscriber::with_default(subscriber, || {
                write(h, appended(&[testing(&[4, 9]), testing(&[9])], &[]));
                write(h, appended(&[passed()], &[]));
            });
            assert_eq!(
                held(h, "d1"),
                [
                    ("v1.Submitted".to_string(), json!(4)),
                    ("v1.Combined".to_string(), json!([4, 9])),
                ]
            );
            assert_eq!(
                held(h, "local"),
                [
                    ("v1.Combined".to_string(), json!([4, 9])),
                    ("v1.Combined".to_string(), json!([9])),
                    ("v1.Judged".to_string(), json!(null)),
                ]
            );
            let warnings = warnings.0.lock().unwrap().clone();
            assert_eq!(warnings.len(), 2, "{warnings:?}");
            for named in ["main", "#9", "sluice_local"] {
                assert!(warnings[0].contains(named), "{named} in {}", warnings[0]);
            }
            assert_eq!(warnings[0].matches("#9").count(), 1, "{}", warnings[0]);
            assert!(warnings[1].contains(COMBINATION), "{}", warnings[1]);
        });
    }

    /// A drive whose store fails holds back no other drive's commit of the
    /// same write, and is said once, naming its store.
    #[test]
    fn a_failing_drive_holds_back_no_other() {
        in_harness(|h| {
            std::fs::create_dir_all(h.host.join("stores")).unwrap();
            std::fs::write(h.host.join("stores/sluice_d1"), "not a folder").unwrap();
            write(h, submit(5));
            let warnings = Warnings::default();
            let subscriber = tracing_subscriber::registry().with(warnings.clone());
            tracing::subscriber::with_default(subscriber, || {
                let mut changes = submit_to(4, Some("d1"));
                let both = appended(&[testing(&[4, 5])], &[]);
                changes
                    .append
                    .get_mut(LOG_FILE)
                    .unwrap()
                    .extend(&both.append[LOG_FILE]);
                write(h, changes);
            });
            assert_eq!(
                held(h, "local"),
                [
                    ("v1.Submitted".to_string(), json!(5)),
                    ("v1.Combined".to_string(), json!([4, 5])),
                ]
            );
            let warnings = warnings.0.lock().unwrap().clone();
            assert_eq!(warnings.len(), 1, "{warnings:?}");
            assert!(warnings[0].contains("sluice_d1"), "{}", warnings[0]);
        });
    }
}
