//! A store open in this process (design D6 of the change
//! `sluice-keeps-a-store-for-each-drive-its-host-serves`): LiveStore's
//! store booted through its in-process adapter, over a leader whose
//! storage is the store's folder and that has no sync backend.

use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Context, Result};
use livestore::{create_store, EventInput, InMemoryAdapter, Store, StoreOptions};
use livestore_sync::{Leader, Storage};

use crate::tables;
use crate::written::Event;

/// A store open in this process: LiveStore's store, and its leader, which
/// keeps the store's event log and state in its folder.
pub struct OpenStore {
    store: Store,
    leader: Leader,
}

impl OpenStore {
    /// Opens the store `id` kept in `folder`, making the folder where it is
    /// missing, with `client` as the store's client: the host as its peers
    /// name it. It runs on the caller's tokio runtime.
    pub async fn open(folder: &Path, id: &str, client: &str) -> Result<OpenStore> {
        let booted: Arc<Mutex<Option<Leader>>> = Arc::default();
        let adapter = {
            let folder = folder.to_path_buf();
            let booted = booted.clone();
            InMemoryAdapter {
                client_id: client.to_owned(),
                session_id: "host".into(),
                leader_builder: Some(Arc::new(move |leader| {
                    leader.storage(Storage::Folder(folder.clone()))
                })),
                on_leader: Some(Arc::new(move |leader| {
                    *booted.lock().expect("no thread panics holding it") = Some(leader.clone());
                })),
                ..InMemoryAdapter::default()
            }
            .build()
        };
        let store = create_store(StoreOptions::new(tables::schema(), adapter, id))
            .await
            .with_context(|| format!("opening the store {id} in {}", folder.display()))?;
        let leader = booted
            .lock()
            .expect("no thread panics holding it")
            .take()
            .ok_or_else(|| anyhow!("the store {id} booted no leader"))?;
        Ok(OpenStore { store, leader })
    }

    /// Commits `events`, in order, and returns once the leader holds them
    /// in its event log on disk.
    pub async fn commit(&self, events: Vec<Event>) -> Result<()> {
        if events.is_empty() {
            return Ok(());
        }
        let inputs: Vec<EventInput> = events.into_iter().map(EventInput::from).collect();
        self.store.commit(inputs)?;
        let target = self.store.sync_processor().sync_state().local_head;
        let mut held = self.leader.sync_state();
        let mut stopped = self.leader.shutdown_cause();
        tokio::select! {
            reached = held.wait_for(|s| {
                (s.local_head.global, s.local_head.client) >= (target.global, target.client)
            }) => reached.map(|_| ()).map_err(|_| anyhow!("the store's leader ended before it held the events")),
            cause = stopped.wait_for(Option::is_some) => Err(match cause {
                Ok(cause) => anyhow!("the store's leader stopped: {}", cause.clone().expect("checked")),
                Err(_) => anyhow!("the store's leader ended before it held the events"),
            }),
        }
    }

    /// The rows `sql` reads from the store's state on disk.
    pub fn rows(&self, sql: &str) -> Result<Vec<serde_json::Map<String, serde_json::Value>>> {
        Ok(self.leader.query(sql)?)
    }

    /// The store's events, in its event log's order, each by its name and
    /// its arguments.
    pub fn events(&self) -> Result<Vec<(String, serde_json::Value)>> {
        let db = self
            .leader
            .db()
            .lock()
            .expect("no thread panics holding it");
        Ok(db
            .query_events(&Default::default())?
            .into_iter()
            .map(|event| (event.name, event.args))
            .collect())
    }

    /// Shuts the store: its session drains, and its leader stops and lets
    /// go of its folder.
    pub async fn shut(self) {
        self.store.shutdown(None).await;
        self.leader.shutdown().await;
    }
}
