//! The connection of an open store to its object in the cloud, as weir gives
//! it: what a computer says of itself goes with each connect of the store's
//! sync, and the cloud is asked over the same store who else is connected.

use std::sync::{Arc, Weak};
use std::time::Duration;

use sluice_core::told::Words;
use tokio::sync::{watch, Notify};
use tokio::time::Instant;
use weir_attach::HostFacts;
use weir_resident::health::SyncHealth;
use weir_resident::hosts::OpeningFacts;
use weir_resident::store::OpenStore;
use weir_resident::tasks::Tasks;

use super::{Heard, Line, Link, Reading, WITHIN};

/// How often a refusal of the facts is looked for while one can come: the
/// store tells of none by itself.
const LOOKS: Duration = Duration::from_secs(1);

/// How long one can come after the facts were said.
const COMES: Duration = Duration::from_secs(30);

/// How often it is looked for at any other time.
const SELDOM: Duration = Duration::from_secs(60);

/// What the computer `name` says of itself as a store opens, before anything
/// here is known of its clones and its room. The store takes the facts that
/// come later only where it opened with some.
pub(crate) fn first(name: &str) -> OpeningFacts {
    OpeningFacts {
        labels: crate::drive::host_calls(),
        facts: HostFacts {
            host: name.into(),
            signer: None,
            signer_key_fingerprint: None,
            platforms: Vec::new(),
            free_cpu_cores: 0.0,
            free_memory_bytes: 0,
            is_draining: false,
            unpushable_repositories: Vec::new(),
        },
    }
}

struct Wire {
    store: Weak<OpenStore>,
    line: watch::Receiver<Line>,
    said: Arc<Notify>,
}

/// The link over `store`, which opened with facts. What follows its
/// connection is a task of `tasks`, and ends with the store.
pub(crate) fn over(store: &Arc<OpenStore>, tasks: &Tasks) -> Arc<dyn Link> {
    let (tells, line) = watch::channel(line_of(store));
    let said = Arc::<Notify>::default();
    let (of, hears) = (Arc::downgrade(store), said.clone());
    let mut connection = store.connection();
    tasks.spawn(move |stop| async move {
        let mut last = Instant::now();
        loop {
            connection.borrow_and_update();
            let Some(now) = of.upgrade().map(|store| line_of(&store)) else {
                return;
            };
            let stands = matches!(now, Line::Up(_));
            tells.send_if_modified(|line| {
                let moved = *line != now;
                *line = now;
                moved
            });
            let looks = match stands && last.elapsed() > COMES {
                true => SELDOM,
                false => LOOKS,
            };
            tokio::select! {
                () = stop.cancelled() => return,
                moved = connection.changed() => {
                    // The store is shut.
                    if moved.is_err() {
                        tells.send_replace(Line::Down);
                        return;
                    }
                }
                () = hears.notified() => last = Instant::now(),
                () = tokio::time::sleep(looks) => {}
            }
        }
    });
    Arc::new(Wire {
        store: Arc::downgrade(store),
        line,
        said,
    })
}

/// How the connection of `store` stands. A refusal of the facts comes before
/// a connection that stands, since the cloud then holds others than ours.
fn line_of(store: &OpenStore) -> Line {
    let refusal = match store.health() {
        SyncHealth::Cloud(sync) => sync.facts_refusal,
        SyncHealth::NoBackend => None,
    };
    let stands = *store.connection().borrow();
    match (refusal, stands) {
        (Some(refusal), _) => Line::Refused(Words::of(&refusal.words).to_string()),
        (None, Some(stands)) => Line::Up(stands.number),
        (None, None) => Line::Down,
    }
}

impl Link for Wire {
    fn say(&self, facts: &HostFacts) {
        if let Some(store) = self.store.upgrade() {
            store.change_facts(facts.clone());
            self.said.notify_one();
        }
    }

    fn read(&self) -> Reading<'_> {
        Box::pin(async move {
            let store = self.store.upgrade().ok_or("the store is shut")?;
            let heard = store.connected_hosts(WITHIN).await;
            let heard = heard.map_err(|why| why.to_string())?;
            Ok(Heard {
                asked: heard.asked,
                hosts: heard.hosts,
            })
        })
    }

    fn line(&self) -> watch::Receiver<Line> {
        self.line.clone()
    }
}
