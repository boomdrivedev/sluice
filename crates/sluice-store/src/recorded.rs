//! The records seam that commits each write's events to the drive's store,
//! around the one that writes the records (design D4 of the change
//! `sluice-keeps-a-store-for-each-drive-its-host-serves`).
//!
//! The branch's records stay the queue's records: they decide each round,
//! and the store does not. Every method but `write` asks the records held.
//! A write asks them first, and commits its events only once they took it,
//! in the order the write adds them to the branch's log. A store that fails
//! is said once on the host's log, and the write stands.

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::Result;
use sluice_seams::{
    Carried, Changes, Guard, ReadRefused, ResultAsk, Rev, Snapshot, State, TaskLog, TaskProgress,
    Written,
};

use crate::drive::{self, Drive, Stores};
use crate::written;

/// A branch's records, `records`, whose writes are committed to the store
/// of the drive that `repository` belongs to.
pub struct Recorded<R> {
    records: R,
    repository: String,
    drive: Drive,
    stores: Arc<Stores>,
}

impl<R: State> Recorded<R> {
    /// `records`, of the repository `repository` as sluice names it, its
    /// writes committed to its drive's store among `stores`.
    pub fn new(records: R, repository: &str, stores: Arc<Stores>) -> Recorded<R> {
        Recorded {
            records,
            repository: repository.to_owned(),
            drive: drive::of(repository),
            stores,
        }
    }

    /// The records it holds.
    pub fn records(&self) -> &R {
        &self.records
    }

    /// Commits `events`, of a write the records took, or says
    /// on the host's log why it could not.
    fn commit(&self, branch: &str, events: Result<Vec<written::Event>>) {
        let committed = events.and_then(|events| self.stores.commit(&self.drive, events));
        if let Err(error) = committed {
            tracing::warn!(
                store = self.drive.store(),
                repository = self.repository.as_str(),
                branch,
                "the store {} holds no events of this write of {}'s {branch}, which stands: {error:#}",
                self.drive.store(),
                self.repository,
            );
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

    fn refresh(&self) -> Result<()> {
        self.records.refresh()
    }

    fn read_held(&self, branch: &str) -> Result<Snapshot> {
        self.records.read_held(branch)
    }

    fn hold(&self) {
        self.records.hold()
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

    fn publish_head(&self, branch: &str, head: &Rev) -> Result<()> {
        self.records.publish_head(branch, head)
    }

    fn unpublish_head(&self, branch: &str, head: &Rev) -> Result<()> {
        self.records.unpublish_head(branch, head)
    }

    fn fetch_heads(&self, branch: &str) -> Result<()> {
        self.records.fetch_heads(branch)
    }

    fn publish_candidate(&self, branch: &str, id: &str, rev: &Rev) -> Result<()> {
        self.records.publish_candidate(branch, id, rev)
    }

    fn unpublish_candidate(&self, branch: &str, id: &str) -> Result<()> {
        self.records.unpublish_candidate(branch, id)
    }

    fn fetch_candidates(&self, branch: &str) -> Result<()> {
        self.records.fetch_candidates(branch)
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

    fn read_all_finished(&self, branch: &str) -> Result<BTreeMap<String, Vec<u8>>> {
        self.records.read_all_finished(branch)
    }

    /// The records' write, and, once they took it, its events committed to
    /// the drive's store. A write refused, or one that changes nothing,
    /// commits nothing.
    fn write(&self, branch: &str, read_at: u64, changes: Changes) -> Result<Written> {
        let events = match changes.is_empty() {
            true => None,
            false => Some(written::events(&self.repository, branch, &changes)),
        };
        let written = self.records.write(branch, read_at, changes)?;
        if let (Written::Written(_), Some(events)) = (written, events) {
            self.commit(branch, events);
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

    fn keep_logs(&self, branch: &str, candidate: &str, logs: &[TaskLog]) -> Result<Vec<TaskLog>> {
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
    use sluice_core::records::{submission_file, Event as Line, LogLine, LOG_FILE, LOG_SCHEMA};
    use sluice_fakes::Fakes;
    use tracing_subscriber::layer::{Context, SubscriberExt};
    use tracing_subscriber::Layer;

    use super::*;

    const HEAD: &str = "3f2a9c1e5b7d4f6a8c0e2b4d6f8a0c2e4b6d8f0a";

    /// A write that submits #`id` to `main`: its `submitted` line and its
    /// document.
    fn submit(id: u64) -> Changes {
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
        let doc = json!({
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
        host: tempfile::TempDir,
        runtime: tokio::runtime::Runtime,
    }

    fn harness() -> Harness {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let host = tempfile::tempdir().unwrap();
        let stores = Arc::new(Stores::new(host.path(), "deneb", runtime.handle().clone()));
        let fakes = Fakes::new();
        let records = Fakes::of(fakes.world.clone()).state;
        let recorded = Recorded::new(records, "o/r", stores.clone());
        Harness {
            fakes,
            recorded,
            stores,
            host,
            runtime,
        }
    }

    /// Writes `changes` to `main` from the version read, holding its lock.
    fn write(h: &Harness, changes: Changes) -> Written {
        let _lock = h.recorded.lock("main").unwrap().unwrap();
        let read = h.recorded.read("main").unwrap();
        h.recorded.write("main", read.version, changes).unwrap()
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
        h.host.path().join("stores/sluice_local").exists()
    }

    #[test]
    fn a_write_taken_commits_its_events() {
        let h = harness();
        assert!(matches!(write(&h, submit(4)), Written::Written(_)));
        assert!(h.fakes.world.files("main").contains_key(LOG_FILE));
        assert_eq!(submissions(&h), [4]);
        h.runtime.block_on(h.stores.shut());
    }

    #[test]
    fn a_refused_write_commits_nothing() {
        let h = harness();
        h.fakes.world.interfere_next_write();
        assert_eq!(write(&h, submit(4)), Written::Refused);
        assert!(!opened(&h), "a refused write opens no store");
        assert_eq!(submissions(&h), Vec::<i64>::new());
        h.runtime.block_on(h.stores.shut());
    }

    #[test]
    fn a_write_that_changes_nothing_commits_nothing() {
        let h = harness();
        write(&h, Changes::default());
        assert!(!opened(&h), "a write that changes nothing opens no store");
        h.runtime.block_on(h.stores.shut());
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
        let h = harness();
        std::fs::write(h.host.path().join("stores"), "not a folder").unwrap();
        let warnings = Warnings::default();
        let subscriber = tracing_subscriber::registry().with(warnings.clone());
        let written = tracing::subscriber::with_default(subscriber, || write(&h, submit(4)));
        assert!(matches!(written, Written::Written(_)));
        let log = String::from_utf8(h.fakes.world.files("main")[LOG_FILE].clone()).unwrap();
        assert!(log.contains("\"submitted\""), "{log}");
        let warnings = warnings.0.lock().unwrap().clone();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        for named in ["sluice_local", "o/r", "main"] {
            assert!(warnings[0].contains(named), "{named} in {}", warnings[0]);
        }
    }
}
