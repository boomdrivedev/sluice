//! The deliveries of each drive's store that `sluice host` keeps: each
//! outcome of a submission, each hand-over, each confirmation and each
//! known name is an event of the store of its submission's drive, of
//! version 4, numbered by its place in the store's log
//! (`sluices-outcomes-are-events-of-its-store`,
//! `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`).
//! Only `sluice host` opens a drive's store
//! (`a-tool-opens-its-store-for-a-drive-through-weir-resident`), so a lock
//! of each drive in its process is enough to take a store's deliveries one
//! act at a time, and the round and a command never both hand one outcome
//! over (`the-round-pushes-an-outcome-at-most-once`). No table holds the
//! events: a read is the store's log narrowed to the four names, and a
//! store kept in `host/stores/` is read after a restart before any commit
//! opens it.

use std::collections::BTreeSet;
use std::sync::{Arc, Condvar, Mutex};

use anyhow::{anyhow, Context, Result};
use livestore_schema::Event as _;
use sluice_seams::{Deliveries, Guard, NumberedEvent, StoreEvent};

use crate::drive::{Drive, Stores, HOST, STORE};
use sluice_core::deliveries::StoreKey;
use sluice_events::{v4, Event};

/// The four events of a delivery, by their name in the seam and in the
/// store.
const NAMES: [(&str, &str); 4] = [
    ("Delivery", v4::Delivery::NAME),
    ("Handover", v4::Handover::NAME),
    ("Confirmation", v4::Confirmation::NAME),
    ("Known", v4::Known::NAME),
];

/// The deliveries of the stores `stores` keeps, held one act at a time by
/// the stores' holds, which every binding of the host process shares.
pub struct StoreDeliveries {
    stores: Arc<Stores>,
    /// The drives whose deliveries are held, and the wait for a hold to be
    /// let go: the stores' own.
    holds: Arc<(Mutex<BTreeSet<String>>, Condvar)>,
}

impl StoreDeliveries {
    pub fn new(stores: Arc<Stores>) -> StoreDeliveries {
        StoreDeliveries {
            holds: stores.holds.clone(),
            stores,
        }
    }
}

/// A hold of one drive's deliveries, let go when dropped.
struct Hold {
    holds: Arc<(Mutex<BTreeSet<String>>, Condvar)>,
    drive: String,
}

impl Guard for Hold {}

impl Drop for Hold {
    fn drop(&mut self) {
        let (held, let_go) = &*self.holds;
        held.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&self.drive);
        let_go.notify_all();
    }
}

/// `event` as the store's event of version 4 that its name gives.
fn written(event: &StoreEvent) -> Result<Event> {
    let args = event.args.clone();
    Ok(match event.name.as_str() {
        "Delivery" => Event::Delivery(serde_json::from_value(args)?),
        "Handover" => Event::Handover(serde_json::from_value(args)?),
        "Confirmation" => Event::Confirmation(serde_json::from_value(args)?),
        "Known" => Event::Known(serde_json::from_value(args)?),
        other => return Err(anyhow!("{other} is no event of a delivery")),
    })
}

/// Each drive whose folder `host/stores/sluice_<drive>/` is there, by
/// its id, whether or not its store is open. The folder `sluice_host`
/// is the store of the host, which is no drive's
/// (`a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`),
/// so it is left out.
pub(crate) fn kept(stores: &Stores) -> Result<Vec<String>> {
    let folder = stores.folder(&Drive::local());
    let all = folder.parent().expect("a store's folder is in the stores'");
    let entries = match std::fs::read_dir(all) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => {
            return Err(e).with_context(|| format!("listing the stores in {}", all.display()))
        }
    };
    let prefix = format!("{STORE}_");
    let mut kept = Vec::new();
    for entry in entries {
        let entry = entry.with_context(|| format!("listing the stores in {}", all.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        match name.strip_prefix(&prefix) {
            Some(drive) if entry.path().is_dir() && !drive.is_empty() && drive != HOST => {
                kept.push(drive.to_owned());
            }
            _ => {}
        }
    }
    kept.sort();
    Ok(kept)
}

/// The highest number of a submission that a delivery of the repository
/// `name` in the store of `drive` is of, on any branch and with the name in
/// any case; 0 where it holds none.
pub(crate) fn highest_number(stores: &Stores, drive: &Drive, name: &str) -> Result<u64> {
    if !stores.folder(drive).is_dir() {
        return Ok(0);
    }
    let log = stores
        .log(drive, Some(&[v4::Delivery::NAME]))
        .with_context(|| format!("{} could not be read", drive.store()))?;
    let keys = log.iter().filter_map(|logged| logged.args["key"].as_str());
    let of = keys.filter_map(StoreKey::read);
    let of = of.filter(|key| key.repository.eq_ignore_ascii_case(name));
    Ok(of.map(|key| key.id).max().unwrap_or(0))
}

impl Deliveries for StoreDeliveries {
    fn kept(&self) -> Result<Vec<String>> {
        kept(&self.stores)
    }

    /// The store's log narrowed to the four events of version 4, in its
    /// order, each with its sequence number in the leader's log; none for a
    /// drive whose folder holds no store, which a read opens no store for.
    fn read(&self, drive: &str) -> Result<Vec<NumberedEvent>> {
        let d = Drive::named(drive);
        if !self.stores.folder(&d).is_dir() {
            return Ok(Vec::new());
        }
        let names: Vec<&str> = NAMES.iter().map(|(_, stored)| *stored).collect();
        let log = self
            .stores
            .log(&d, Some(&names))
            .with_context(|| format!("{} could not be read", d.store()))?;
        Ok(log
            .into_iter()
            .filter_map(|logged| {
                let (seam, _) = NAMES.iter().find(|(_, stored)| *stored == logged.name)?;
                Some(NumberedEvent {
                    number: logged.number,
                    client: logged.client,
                    settled: logged.settled,
                    event: StoreEvent {
                        name: (*seam).to_owned(),
                        args: logged.args,
                    },
                })
            })
            .collect())
    }

    /// The events committed to the store in one commit, the store opened
    /// at its first.
    fn add(&self, drive: &str, events: &[StoreEvent]) -> Result<()> {
        let d = Drive::named(drive);
        let events = events
            .iter()
            .map(written)
            .collect::<Result<Vec<_>>>()
            .with_context(|| format!("{} could not be written", d.store()))?;
        self.stores
            .commit(&d, events)
            .with_context(|| format!("{} could not be written", d.store()))
    }

    fn hold<'a>(&'a self, drive: &str) -> Box<dyn Guard + 'a> {
        {
            let (held, let_go) = &*self.holds;
            let mut held = held
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            while held.contains(drive) {
                held = let_go
                    .wait(held)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            held.insert(drive.to_owned());
        }
        Box::new(Hold {
            holds: self.holds.clone(),
            drive: drive.to_owned(),
        })
    }

    /// Said where the stores say a store's failure: the host's log.
    fn say(&self, line: &str) {
        self.stores.say(line);
    }

    fn failed_at(&self, drive: &str, key: &str) -> Option<String> {
        self.stores.memory.delivery_failed(drive, key)
    }

    fn note_failed(&self, drive: &str, key: &str, at: Option<&str>) {
        self.stores.memory.note_delivery(drive, key, at);
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;
    use weir_resident::kit::Kit;

    use super::*;
    use sluice_events::v1;

    fn host(kit: &Kit) -> PathBuf {
        let host = kit.state().join("host");
        std::fs::create_dir_all(&host).unwrap();
        host
    }

    fn delivery(key: &str) -> StoreEvent {
        StoreEvent {
            name: "Delivery".into(),
            args: json!({
                "format": "weir-delivery/3",
                "key": key,
                "readers": ["o/r:unit-a"],
                "message": "[sluice] #12 landed on main as abc1234.",
                "recorded_at": "2026-12-08T10:00:00Z",
                "expires_at": "2026-12-15T10:00:00Z",
            }),
        }
    }

    fn handover(key: &str) -> StoreEvent {
        StoreEvent {
            name: "Handover".into(),
            args: json!({
                "format": "weir-handover/1",
                "key": key,
                "reader": "o/r:unit-a",
                "by": "notice",
                "at": "2026-12-08T10:00:02Z",
            }),
        }
    }

    fn landed() -> Event {
        Event::Landed(v1::Landed {
            repository: v1::Repository("o/r".into()),
            branch: v1::Branch("main".into()),
            submissions: vec![v1::Submission(12)],
            revision: v1::Revision("9e8d7c6b5a4f3e2d1c0b9a8f7e6d5c4b3a2f1e0d".into()),
            how: v1::LandedHow::Tested,
            landed_at: "2026-12-08T09:59:58Z".into(),
        })
    }

    /// Each event read by its name in the seam and its number.
    fn named(read: &[NumberedEvent]) -> Vec<(u64, String)> {
        read.iter()
            .map(|e| (e.number, e.event.name.clone()))
            .collect()
    }

    /// A drive's delivery events read back in its log's order, each with
    /// the number its leader gives it, among the store's other events.
    #[test]
    fn a_drives_deliveries_read_back_with_the_stores_numbers() {
        crate::drive::tests::run(|kit| async move {
            let stores = Arc::new(Stores::new(
                &host(&kit),
                kit.tasks(),
                crate::drive::SPOKEN,
                crate::drive::tests::build(),
            ));
            let d = StoreDeliveries::new(stores.clone());
            let read = kit
                .tasks()
                .core(move |_| {
                    let none = d.read("local")?;
                    d.stores.commit(&Drive::local(), vec![landed()])?;
                    let key = "o/r:main:12:landed";
                    d.add("local", &[delivery(key), handover(key)])?;
                    Ok::<_, anyhow::Error>((none, d.read("local")?))
                })
                .await
                .unwrap();
            assert!(read.0.is_empty());
            assert_eq!(
                named(&read.1),
                [(2, "Delivery".into()), (3, "Handover".into())]
            );
            assert_eq!(read.1[0].event, delivery("o/r:main:12:landed"));
            stores.shut().await;
        });
    }

    /// The numbers a read gives stand after the store is shut and opened
    /// again.
    #[test]
    fn the_numbers_stand_after_the_store_opens_again() {
        crate::drive::tests::run(|kit| async move {
            let host = host(&kit);
            let stores = Arc::new(Stores::new(
                &host,
                kit.tasks(),
                crate::drive::SPOKEN,
                crate::drive::tests::build(),
            ));
            let d = StoreDeliveries::new(stores.clone());
            let first = kit
                .tasks()
                .core(move |_| {
                    d.add("local", &[delivery("o/r:main:12:landed")])?;
                    d.add("local", &[delivery("o/r:bolt/x:14:failed")])?;
                    d.read("local")
                })
                .await
                .unwrap();
            stores.shut().await;
            drop(stores);

            let stores = Arc::new(Stores::new(
                &host,
                kit.tasks(),
                crate::drive::SPOKEN,
                crate::drive::tests::build(),
            ));
            let d = StoreDeliveries::new(stores.clone());
            let again = kit.tasks().core(move |_| d.read("local")).await.unwrap();
            assert_eq!(
                named(&first),
                [(1, "Delivery".into()), (2, "Delivery".into())]
            );
            assert_eq!(again, first);
            stores.shut().await;
        });
    }

    /// Each store in the host's folder is kept and read once the stores
    /// open again, before any commit opens it.
    #[test]
    fn each_kept_store_is_read_after_the_stores_open_again() {
        crate::drive::tests::run(|kit| async move {
            let host = host(&kit);
            let stores = Arc::new(Stores::new(
                &host,
                kit.tasks(),
                crate::drive::SPOKEN,
                crate::drive::tests::build(),
            ));
            let d = StoreDeliveries::new(stores.clone());
            kit.tasks()
                .core(move |_| {
                    d.add("d1", &[delivery("o/r:main:15:landed")])?;
                    d.add("local", &[delivery("o/r:main:12:landed")])
                })
                .await
                .unwrap();
            stores.shut().await;
            drop(stores);

            let stores = Arc::new(Stores::new(
                &host,
                kit.tasks(),
                crate::drive::SPOKEN,
                crate::drive::tests::build(),
            ));
            let d = StoreDeliveries::new(stores.clone());
            let (kept, d1) = kit
                .tasks()
                .core(move |_| Ok::<_, anyhow::Error>((d.kept()?, d.read("d1")?)))
                .await
                .unwrap();
            assert_eq!(kept, ["d1", "local"]);
            assert_eq!(d1.len(), 1);
            assert_eq!(d1[0].event.args["key"], "o/r:main:15:landed");
            stores.shut().await;
        });
    }

    /// The store of the host is kept for no drive: beside `sluice_local`
    /// and `sluice_d1`, the folder `sluice_host` is no drive's.
    #[test]
    fn the_store_of_the_host_is_kept_for_no_drive() {
        crate::drive::tests::run(|kit| async move {
            let host = host(&kit);
            for store in ["sluice_host", "sluice_local", "sluice_d1"] {
                std::fs::create_dir_all(host.join("stores").join(store)).unwrap();
            }
            let stores = Arc::new(Stores::new(
                &host,
                kit.tasks(),
                crate::drive::SPOKEN,
                crate::drive::tests::build(),
            ));
            let d = StoreDeliveries::new(stores.clone());
            let kept = kit.tasks().core(move |_| d.kept()).await.unwrap();
            assert_eq!(kept, ["d1", "local"]);
            stores.shut().await;
        });
    }

    /// An add to a store that cannot be written fails naming the store and
    /// adds none of its events.
    #[test]
    fn an_add_to_a_store_that_cannot_be_written_adds_nothing() {
        crate::drive::tests::run(|kit| async move {
            let host = host(&kit);
            let stores = Arc::new(Stores::new(
                &host,
                kit.tasks(),
                crate::drive::SPOKEN,
                crate::drive::tests::build(),
            ));
            let folder = stores.folder(&Drive::named("d1"));
            std::fs::create_dir_all(folder.parent().unwrap()).unwrap();
            std::fs::write(&folder, "no folder").unwrap();
            let d = StoreDeliveries::new(stores.clone());
            let (refused, read) = kit
                .tasks()
                .core(move |_| {
                    let key = "o/r:main:12:landed";
                    let refused = d.add("d1", &[delivery(key), handover(key)]).unwrap_err();
                    std::fs::remove_file(&folder)?;
                    Ok::<_, anyhow::Error>((format!("{refused:#}"), d.read("d1")?))
                })
                .await
                .unwrap();
            assert!(refused.contains("sluice_d1"), "{refused}");
            assert!(read.is_empty());
            stores.shut().await;
        });
    }

    /// The deliveries of a fresh drive's store, in its own folder for each
    /// case, pass every delivery case of weir's pack through `sluice-core`'s
    /// adapter, as `sluice host` opens the store.
    #[test]
    fn a_drives_store_passes_weirs_pack() {
        crate::drive::tests::run(|kit| async move {
            let tasks = kit.tasks().clone();
            let state = kit.state().to_path_buf();
            let verdicts = kit
                .tasks()
                .core(move |_| {
                    let mut case = 0;
                    Ok::<_, anyhow::Error>(weir_pack::conform_deliveries(
                        &weir_pack::Pack::embedded(),
                        || {
                            case += 1;
                            let host = state.join(format!("case-{case}"));
                            std::fs::create_dir_all(&host).unwrap();
                            let stores = Arc::new(Stores::new(
                                &host,
                                &tasks,
                                crate::drive::SPOKEN,
                                crate::drive::tests::build(),
                            ));
                            sluice_core::deliveries::DriveStore::new(
                                StoreDeliveries::new(stores),
                                "local",
                            )
                        },
                    ))
                })
                .await
                .unwrap();
            assert!(!verdicts.is_empty(), "the pack holds delivery cases");
            let failed: Vec<_> = verdicts.iter().filter(|(_, v)| v.is_err()).collect();
            assert!(failed.is_empty(), "{failed:#?}");
        });
    }
}
