//! A delivery as sluice's store holds it, and one drive's store of
//! deliveries as weir's calls take it. Each outcome of a submission is a
//! delivery, an event of the store of its submission's drive, numbered by
//! its place in that store's order
//! (`sluices-outcomes-are-events-of-its-store`,
//! `an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`).
//!
//! One store holds the deliveries of every repository and branch its host
//! serves, and a submission's number is its branch's, so in the store a
//! key names the repository and the branch beside the submission and its
//! outcome, `<repository>:<branch>:<id>:<outcome>`, and a reader names the
//! repository beside the work, `<repository>:<work>`. A git branch's name
//! holds no `:`, nor does a number, an outcome or a request's `pull/<n>`,
//! so each reads back from the right, whatever the repository's name
//! holds. What sluice prints keeps the key `<id>:<outcome>` and the work
//! alone.

use std::fmt;

use anyhow::{anyhow, Context, Result};
use sluice_seams::{Deliveries, StoreEvent};
use weir_delivery::{Event, Number, Numbered};

use crate::records::Submission;

/// The drive of a submission that names none: the host's own.
pub const LOCAL: &str = "local";

/// The drive whose store holds `sub`'s delivery: the one its submit named,
/// else `local` (`a-submissions-drive-is-the-one-its-caller-names`).
pub fn drive_of(sub: &Submission) -> &str {
    sub.drive.as_deref().unwrap_or(LOCAL)
}

/// The name of sluice's store of `drive`, as its host's log names it.
pub fn store_name(drive: &str) -> String {
    format!("sluice_{drive}")
}

/// A delivery's key in its store: the repository, the branch, the
/// submission's number and its outcome.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StoreKey {
    pub repository: String,
    pub branch: String,
    pub id: u64,
    pub outcome: String,
}

/// The name of a repository as every one of its clones has it, whatever
/// letters its origin is spelled with.
fn folded(repository: &str) -> String {
    repository.to_lowercase()
}

/// Whether two names, as clones spell them, are of one repository.
pub fn one_repository(a: &str, b: &str) -> bool {
    folded(a) == folded(b)
}

impl StoreKey {
    /// The key of `repository`'s outcome `printed`, `<id>:<outcome>` as a
    /// notice names it, on `branch`; none where `printed` is of no such
    /// form.
    pub fn of(repository: &str, branch: &str, printed: &str) -> Option<StoreKey> {
        let (id, outcome) = printed.split_once(':')?;
        Some(StoreKey {
            repository: repository.into(),
            branch: branch.into(),
            id: id.parse().ok()?,
            outcome: outcome.into(),
        })
        .filter(|k| !k.outcome.is_empty() && !k.outcome.contains(':'))
    }

    /// The key `text` holds, read from the right; none where it is of no
    /// such form.
    pub fn read(text: &str) -> Option<StoreKey> {
        let (rest, outcome) = text.rsplit_once(':')?;
        let (rest, id) = rest.rsplit_once(':')?;
        let (repository, branch) = rest.rsplit_once(':')?;
        if repository.is_empty() || branch.is_empty() || outcome.is_empty() {
            return None;
        }
        Some(StoreKey {
            repository: repository.into(),
            branch: branch.into(),
            id: id.parse().ok()?,
            outcome: outcome.into(),
        })
    }

    /// The key by which two spellings of one repository's name, as its
    /// clones have them, are one.
    pub fn folded(&self) -> String {
        StoreKey {
            repository: folded(&self.repository),
            ..self.clone()
        }
        .to_string()
    }

    /// The key as sluice prints it: `<id>:<outcome>`.
    pub fn printed(&self) -> String {
        format!("{}:{}", self.id, self.outcome)
    }
}

impl fmt::Display for StoreKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}:{}",
            self.repository, self.branch, self.id, self.outcome
        )
    }
}

/// A delivery's reader in its store: the repository and the work, a
/// worktree's branch or a request's `pull/<n>`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StoreReader {
    pub repository: String,
    pub work: String,
}

impl StoreReader {
    /// `repository`'s reader `work`.
    pub fn of(repository: &str, work: &str) -> StoreReader {
        StoreReader {
            repository: repository.into(),
            work: work.into(),
        }
    }

    /// The reader `text` holds, read from the right; none where it is of
    /// no such form.
    pub fn read(text: &str) -> Option<StoreReader> {
        let (repository, work) = text.rsplit_once(':')?;
        (!repository.is_empty() && !work.is_empty()).then(|| StoreReader::of(repository, work))
    }
}

impl fmt::Display for StoreReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.repository, self.work)
    }
}

/// The line `sluice host` says on its log for a hand-over: the
/// repository, the branch, the submission, the key as sluice prints it,
/// the way and where it reached, the pane, the request, the path or the
/// agent. The branch's log holds none, and no store holds where it reached
/// (`sluices-outcomes-are-events-of-its-store`).
pub fn handed_line(
    repository: &str,
    branch: &str,
    id: u64,
    key: &str,
    way: &str,
    to: &str,
) -> String {
    format!("{repository}: {branch} #{id} {key}: handed over by {way}, reaching {to}")
}

/// The line `sluice host` says on its log for an outcome whose push its
/// carrier refused, in the carrier's words: it waits in its inbox.
pub fn unhanded_line(repository: &str, branch: &str, id: u64, key: &str, why: &str) -> String {
    format!("{repository}: {branch} #{id} {key}: not handed over, so its inbox holds it: {why}")
}

/// The line `sluice host` says on its log for a confirmation: the
/// repository, the branch, the submission, the key as sluice prints it,
/// the reader's work and who confirmed it: `confirm`, `operator`,
/// `resubmission`, a wait or a post.
pub fn confirmed_line(
    repository: &str,
    branch: &str,
    id: u64,
    key: &str,
    reader: &str,
    by: &str,
) -> String {
    format!("{repository}: {branch} #{id} {key}: confirmed for {reader} by {by}")
}

/// One drive's store of deliveries, through the seam, as weir's calls and
/// its pack take it: each event read through `weir_delivery::json` from its
/// arguments, with the number its store gives it, and each added spelled
/// through it (`weir-delivery-alone-spells-a-deliverys-records`).
pub struct DriveStore<D> {
    deliveries: D,
    drive: String,
}

impl<D: Deliveries> DriveStore<D> {
    /// `drive`'s store, through `deliveries`.
    pub fn new(deliveries: D, drive: &str) -> DriveStore<D> {
        DriveStore {
            deliveries,
            drive: drive.into(),
        }
    }

    /// The drive.
    pub fn drive(&self) -> &str {
        &self.drive
    }

    /// Every delivery event of the store, in its order, with its number.
    pub fn events(&self) -> Result<Vec<Numbered>> {
        Ok(self.settling()?.0)
    }

    /// Every delivery event of the store, in its order, with its number, and
    /// how many of them are settled. An event after those may take another
    /// number yet, as another computer's reaches the store.
    pub fn settling(&self) -> Result<(Vec<Numbered>, usize)> {
        let store = store_name(&self.drive);
        let read = self.deliveries.read(&self.drive)?;
        let settled = read.iter().take_while(|e| e.settled).count();
        let events =
            read.into_iter()
                .map(|numbered| {
                    let number = Number::new(numbered.number)
                        .map_err(|refused| anyhow!("{store} gives an event {refused}"))?;
                    let event = weir_delivery::json::read(&numbered.event.args.to_string())
                        .map_err(|refused| {
                            anyhow!(
                                "{store}'s event {} numbered {number} does not read: {refused}",
                                numbered.event.name
                            )
                        })?;
                    Ok(Numbered {
                        number,
                        writer: numbered.client.clone(),
                        event,
                    })
                })
                .collect::<Result<Vec<_>>>()?;
        Ok((events, settled))
    }

    /// How many of the store's delivery events are settled: those after them
    /// may take another place in its order.
    pub fn settled(&self) -> Result<Option<u64>> {
        let events = self.deliveries.read(&self.drive)?;
        let settled = events.iter().take_while(|e| e.settled).last();
        Ok(settled.map(|e| e.number))
    }

    /// Commit `events` after every event the store holds, all or none.
    pub fn commit(&self, events: &[Event]) -> Result<()> {
        if events.is_empty() {
            return Ok(());
        }
        let spelled = events
            .iter()
            .map(|event| {
                let args = serde_json::from_str(&weir_delivery::json::write(event))
                    .context("weir's spelling of an event is JSON")?;
                Ok(StoreEvent {
                    name: event.name().into(),
                    args,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        self.deliveries.add(&self.drive, &spelled)
    }
}

impl<D: Deliveries> weir_delivery::Store for DriveStore<D> {
    type Error = anyhow::Error;

    fn read(&self) -> Result<Vec<Numbered>> {
        self.events()
    }

    fn add(&mut self, events: &[Event]) -> Result<()> {
        self.commit(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A key reads back from the right, whatever its repository's name
    /// holds, and prints as `<id>:<outcome>`.
    #[test]
    fn a_key_reads_back_from_the_right() {
        let key = StoreKey::of("o/r", "bolt/x", "12:landed").unwrap();
        assert_eq!(key.to_string(), "o/r:bolt/x:12:landed");
        assert_eq!(StoreKey::read("o/r:bolt/x:12:landed"), Some(key.clone()));
        assert_eq!(key.printed(), "12:landed");
        let odd = StoreKey::read("host:8080/o/r:main:7:failed").unwrap();
        assert_eq!(
            (odd.repository.as_str(), odd.branch.as_str(), odd.id),
            ("host:8080/o/r", "main", 7)
        );
        assert_eq!(odd.outcome, "failed");
        for text in [
            "12:landed",
            "main:12:landed",
            "o/r:main:x:landed",
            ":main:1:landed",
        ] {
            assert_eq!(StoreKey::read(text), None, "{text}");
        }
        assert_eq!(StoreKey::of("o/r", "main", "landed"), None);
    }

    /// A reader reads back from the right, a request's `pull/<n>` among the
    /// works.
    #[test]
    fn a_reader_reads_back_from_the_right() {
        let reader = StoreReader::of("o/r", "unit-a");
        assert_eq!(reader.to_string(), "o/r:unit-a");
        assert_eq!(StoreReader::read("o/r:unit-a"), Some(reader));
        assert_eq!(
            StoreReader::read("host:8080/o/r:pull/41"),
            Some(StoreReader::of("host:8080/o/r", "pull/41"))
        );
        assert_eq!(StoreReader::read("unit-a"), None);
        assert_eq!(StoreReader::read("o/r:"), None);
    }

    /// The deliveries of a fresh store of the fakes pass every delivery
    /// case of weir's pack, through the adapter.
    #[test]
    fn a_drives_deliveries_pass_weirs_pack() {
        let verdicts = weir_pack::conform_deliveries(&weir_pack::Pack::embedded(), || {
            DriveStore::new(sluice_fakes::Fakes::new().deliveries, LOCAL)
        });
        assert!(!verdicts.is_empty(), "the pack holds delivery cases");
        let failed: Vec<_> = verdicts.iter().filter(|(_, v)| v.is_err()).collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
