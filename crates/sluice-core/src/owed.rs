//! What a folder's readers are owed, read from the stores of the drives
//! the host keeps with weir's `pending`, and each hand-over and
//! confirmation of it committed to its delivery's store, under the hold of
//! that store's deliveries. A round pushes a notice outside that hold, so
//! no read here waits for a push: one that runs during a push hands the
//! outcome over beside it
//! (`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`,
//! `sluices-outcomes-are-events-of-its-store`). A reader's position is one
//! number of each store's order, whatever the branch of the delivery its
//! confirmation names (`a-reader-keeps-its-own-position`).

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{anyhow, Result};
use sluice_seams::{Decided, Guard, Submitter};
use weir_delivery::{Numbered, Pending, PendingDelivery};

use crate::deliveries::{
    confirmed_line, drive_of, handed_line, one_repository, store_name, DriveStore, StoreKey,
    StoreReader,
};
use crate::line::Line;
use crate::ops::Unread;
use crate::overview::Here;
use crate::records::{KeyHold, State, Submission};
use crate::Sluice;

/// A drive's store that a read could not read, and why, in the store's own
/// words; every other store was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnreadStore {
    /// The store, `sluice_<drive>`.
    pub store: String,
    pub error: String,
}

impl UnreadStore {
    /// `drive`'s store, unread with `e`.
    pub fn of(drive: &str, e: &anyhow::Error) -> UnreadStore {
        UnreadStore {
            store: store_name(drive),
            error: format!("{e:#}"),
        }
    }
}

/// One outcome owed to a reader a folder reads as, as read under its
/// store's hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwedOutcome {
    pub branch: String,
    /// Its submission's record as read, live or finished.
    pub submission: Submission,
    pub decided: Decided,
    /// Its key as sluice prints it, `<id>:<outcome>`.
    pub key: String,
    /// The reader it is owed to, as sluice prints it: a worktree's branch,
    /// or a request's `pull/<n>`.
    pub reader: String,
    /// The drive whose store holds its delivery.
    pub drive: String,
    /// Its delivery, owed or expired, with its number in its store and its
    /// hand-overs to the reader, as weir's `pending` read it.
    pub owed: PendingDelivery,
    /// Whether any store knows the reader's name: whether a reader has ever
    /// confirmed under it.
    pub known: bool,
}

impl OwedOutcome {
    /// Its key in its store, `<repository>:<branch>:<id>:<outcome>`.
    fn store_key(&self) -> String {
        self.owed.delivery.key().to_string()
    }
}

/// Which of a folder's owed outcomes a read takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Collect {
    /// Every one owed or expired, in every store: `sluice inbox`.
    All,
    /// Only those no way has handed to their reader yet:
    /// `sluice inbox --new`.
    New,
    /// Submission `id` of `branch` alone, where it is owed: a wait's own.
    One { branch: String, id: u64 },
}

/// A folder's owed outcomes, with the hold of each store that holds one,
/// so no round decides or records a push of one of them while they are
/// handed over; a push already with its carrier runs on beside it.
/// [`Owed::hand`] records the hand-over; dropped without it, it records
/// nothing and lets the holds go, and each stays owed with no hand-over by
/// it, to be handed over again under the same key.
pub struct Owed<'s, 'a> {
    sluice: &'s Sluice<'a>,
    /// When they are handed over: what [`Owed::hand`] records.
    pub at: String,
    /// In the order of the stores' drives, then of each store's numbers.
    pub outcomes: Vec<OwedOutcome>,
    /// The branches whose records it could not read; every other was read
    /// (`a-branch-that-cannot-be-read-is-refused-alone`).
    pub unread: Vec<Unread>,
    /// The stores it could not read; every other was read.
    pub unread_stores: Vec<UnreadStore>,
    _holds: Vec<Box<dyn Guard + 'a>>,
}

impl Owed<'_, '_> {
    /// Commit each outcome handed to its reader `by` a way, reaching `to`,
    /// with weir's `deliver`, one add for each store, and say each on the
    /// host's log with where it reached. A hand-over confirms nothing by
    /// itself (`a-hand-over-confirms-nothing-by-itself`): where `confirms`,
    /// each one handed over is confirmed, in the same add as the hand-overs,
    /// since a confirmation takes the earlier deliveries of its own writer
    /// alone (`a-reader-keeps-its-own-position`). One its reader's position passed since it was read, by another host,
    /// is left.
    pub fn hand(self, by: &str, to: &str, confirms: bool) -> Result<()> {
        let deliveries = self.sluice.seams.deliveries;
        let repository = self.sluice.peer.repository.as_str();
        let mut by_drive: BTreeMap<&str, Vec<&OwedOutcome>> = BTreeMap::new();
        for o in &self.outcomes {
            by_drive.entry(&o.drive).or_default().push(o);
        }
        for (drive, mut outcomes) in by_drive {
            outcomes.sort_by_key(|o| o.owed.number);
            let store = DriveStore::new(deliveries, drive);
            let events = store.events()?;
            let mut add = Vec::new();
            let mut said = Vec::new();
            let mut known = BTreeSet::new();
            for o in &outcomes {
                // As the clone that recorded it spells the repository.
                let key = o.store_key();
                let spelled = StoreKey::read(&key).map(|k| k.repository);
                let spelled = spelled.as_deref().unwrap_or(repository);
                let reader = StoreReader::of(spelled, &o.reader).to_string();
                let delivered =
                    weir_delivery::deliver(&events, &key, &reader, by, &self.at, confirms)
                        .map_err(|refused| {
                            anyhow!(
                                "handing {} of {} over to {} in {}: {refused}",
                                o.key,
                                o.branch,
                                o.reader,
                                store_name(drive)
                            )
                        })?;
                let weir_delivery::Delivered::Add(events) = delivered else {
                    continue;
                };
                // Each outcome is read against the store as it stood, so the
                // reader is made known once for all of them.
                add.extend(events.into_iter().filter(|event| match event {
                    weir_delivery::Event::Known(_) => known.insert(reader.clone()),
                    _ => true,
                }));
                let id = o.submission.id;
                said.push(handed_line(repository, &o.branch, id, &o.key, by, to));
                if confirms {
                    said.push(confirmed_line(
                        repository, &o.branch, id, &o.key, &o.reader, by,
                    ));
                }
            }
            store.commit(&add)?;
            for line in said {
                deliveries.say(&line);
            }
        }
        Ok(())
    }
}

/// The records of each branch a read reaches, read once: a branch that
/// could not be read is kept with its words.
#[derive(Default)]
struct Lines(BTreeMap<String, std::result::Result<Line, String>>);

impl Lines {
    /// `branch`'s records, read through `s` the first time it is asked.
    fn of(&mut self, s: &Sluice<'_>, branch: &str) -> std::result::Result<&Line, Unread> {
        let read = self
            .0
            .entry(branch.to_owned())
            .or_insert_with(|| s.read_line(branch).map_err(|e| format!("{e:#}")));
        read.as_ref().map_err(|error| Unread {
            branch: branch.to_owned(),
            error: error.clone(),
        })
    }
}

impl<'a> Sluice<'a> {
    /// The outcomes `me`'s readers are owed in any store the host keeps, as
    /// `collect` takes them: each delivery of this repository weir's
    /// `pending` reads as owed or expired at this time to a reader the
    /// folder reads as, its branch or a request's opened from it, past that
    /// reader's position in that store, or every one where it holds none
    /// (`a-reader-keeps-its-own-position`), by [`Here::made`]'s reading of
    /// the submission's work; never one by name
    /// (`a-submission-by-name-is-the-branchs-own-work`), withdrawn or not
    /// decided. Read first with no hold, then again under the hold of each
    /// store holding one, taken in the drives' order so two collectors
    /// never wait on each other. A store it cannot read, and a branch whose
    /// records it cannot read, are among the unread and the others are read
    /// still (`a-branch-that-cannot-be-read-is-refused-alone`); for one
    /// submission, either unread fails the read. Nothing is committed until
    /// [`Owed::hand`].
    pub fn owed<'s>(&'s self, me: &Submitter, collect: Collect) -> Result<Owed<'s, 'a>> {
        let at = self.now();
        let here = Here::on(&me.worktree);
        let drives = match &collect {
            Collect::One { branch, id } => {
                let line = self.read_line(branch)?;
                let sub = match line.subs.get(id) {
                    Some(s) => Some(s.clone()),
                    None => self.reach(branch, *id)?,
                };
                sub.map(|s| vec![drive_of(&s).to_owned()])
                    .unwrap_or_default()
            }
            _ => {
                let mut kept = self.seams.deliveries.kept()?;
                kept.sort();
                kept.dedup();
                kept
            }
        };
        let one = matches!(collect, Collect::One { .. });
        let mut unread_stores = Vec::new();
        let mut holding = Vec::new();
        // The branches unread in each store, by drive: a store held is read
        // again under its hold, and what that read misses stands.
        let mut missed: BTreeMap<String, Vec<Unread>> = BTreeMap::new();
        let known = self.known_readers();
        for d in &drives {
            match self.owed_in(d, &here, &collect, &at, &known) {
                Ok((found, unread)) => {
                    if !found.is_empty() {
                        holding.push(d.clone());
                    }
                    missed.insert(d.clone(), unread);
                }
                Err(e) if one => return Err(e),
                Err(e) => unread_stores.push(UnreadStore::of(d, &e)),
            }
        }
        let mut holds = Vec::new();
        let mut outcomes = Vec::new();
        for d in holding {
            holds.push(self.seams.deliveries.hold(&d));
            let known = self.known_readers();
            match self.owed_in(&d, &here, &collect, &at, &known) {
                Ok((found, unread)) => {
                    outcomes.extend(found);
                    missed.insert(d.clone(), unread);
                }
                Err(e) if one => return Err(e),
                Err(e) => {
                    missed.remove(&d);
                    unread_stores.push(UnreadStore::of(&d, &e));
                }
            }
        }
        let mut unread: BTreeMap<String, Unread> = BTreeMap::new();
        for u in missed.into_values().flatten() {
            unread.entry(u.branch.clone()).or_insert(u);
        }
        if let Some(u) = unread.values().next().filter(|_| one) {
            return Err(anyhow!("reading {}'s records: {}", u.branch, u.error));
        }
        Ok(Owed {
            sluice: self,
            at,
            outcomes,
            unread: unread.into_values().collect(),
            unread_stores,
            _holds: holds,
        })
    }

    /// Every reader's name, as a store holds it, `<repository>:<work>`,
    /// that some store the host keeps knows: a store it cannot read is
    /// passed over.
    pub fn known_readers(&self) -> BTreeSet<String> {
        let deliveries = self.seams.deliveries;
        let Ok(drives) = deliveries.kept() else {
            return BTreeSet::new();
        };
        drives
            .iter()
            .filter_map(|d| DriveStore::new(deliveries, d).events().ok())
            .flatten()
            .filter_map(|n| match n.event {
                weir_delivery::Event::Known(k) => Some(k.reader.to_string()),
                _ => None,
            })
            .collect()
    }

    /// The outcomes in `drive`'s store owed to the folder `here`'s readers
    /// at `at`, as `collect` takes them, in the store's order, and each
    /// branch whose records it could not read.
    fn owed_in(
        &self,
        drive: &str,
        here: &Here<'_>,
        collect: &Collect,
        at: &str,
        known: &BTreeSet<String>,
    ) -> Result<(Vec<OwedOutcome>, Vec<Unread>)> {
        let repository = self.peer.repository.as_str();
        let events = DriveStore::new(self.seams.deliveries, drive).events()?;
        let owed = weir_delivery::pending(&events, at)
            .map_err(|refused| anyhow!("reading {}: {refused}", store_name(drive)))?;
        let mut lines = Lines::default();
        let mut found = Vec::new();
        let mut unread = Vec::new();
        for r in owed.readers {
            let Some(reader) = StoreReader::read(r.reader.as_str()) else {
                continue;
            };
            let work = reader.work.as_str();
            // Only this repository's, and a name a folder can read as: its
            // branch, or a request's.
            if !one_repository(&reader.repository, repository)
                || (work != here.branch() && !work.starts_with("pull/"))
            {
                continue;
            }
            for d in r.deliveries {
                let Some(key) = StoreKey::read(d.delivery.key().as_str()) else {
                    continue;
                };
                if !one_repository(&key.repository, repository) {
                    continue;
                }
                if let Collect::One { branch, id } = collect {
                    if key.branch != *branch || key.id != *id {
                        continue;
                    }
                }
                if *collect == Collect::New && !d.handovers.is_empty() {
                    continue;
                }
                let line = match lines.of(self, &key.branch) {
                    Ok(line) => line,
                    Err(u) => {
                        if !unread.contains(&u) {
                            unread.push(u);
                        }
                        continue;
                    }
                };
                // A finished submission, or one carried away, is read
                // where it is.
                let s = match line.subs.get(&key.id) {
                    Some(s) => s.clone(),
                    None => match self.reach(&key.branch, key.id)? {
                        Some(s) => s,
                        None => continue,
                    },
                };
                // A held landing's refusal is owed as an outcome is, and
                // handed over as one, deciding none
                // (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`).
                // So is the notice of a hold, while that hold keeps the
                // submission waiting, and never after
                // (`a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`).
                let printed = key.printed();
                let owed = match KeyHold::is_notice_key(&printed) {
                    true => standing_hold(line, s.id, &printed).is_some(),
                    false => matches!(
                        s.state,
                        State::Landed | State::Failed | State::Conflict | State::Refused
                    ),
                };
                // The submitter is held to its own worktree; another reader
                // is the one that the delivery names.
                let theirs = s.from.worktree != work || self.made(here, &s.from);
                if !owed || !theirs {
                    continue;
                }
                let Some(decided) = decided_of(line, &s, &printed) else {
                    continue;
                };
                found.push(OwedOutcome {
                    branch: key.branch.clone(),
                    submission: s,
                    decided,
                    key: printed,
                    reader: work.to_owned(),
                    drive: drive.to_owned(),
                    known: r.known || known.contains(r.reader.as_str()),
                    owed: d,
                });
            }
        }
        found.sort_by_key(|o| o.owed.number);
        Ok((found, unread))
    }
}

/// What submission `s`'s outcome under `key`, `<id>:<outcome>`, decided,
/// as `line` holds it: its outbox item's while the round has it to push,
/// else its record's, else a refusal the round has pushed, read from the
/// landing that holds it, as its outbox item named it. A hold's notice is
/// read from its outbox item or from that hold while it stands, and from
/// nothing else: it is no outcome of the submission's.
fn decided_of(line: &Line, s: &Submission, key: &str) -> Option<Decided> {
    let item = line.doc.outbox.iter().find(|o| o.id == key);
    if KeyHold::is_notice_key(key) {
        return item
            .map(|o| o.outcome.to_decided())
            .or_else(|| standing_hold(line, s.id, key).map(|h| h.told_as().to_decided()));
    }
    let refused = || {
        line.refusal_of(s.id).map(|r| Decided::Refused {
            words: r.words.clone(),
        })
    };
    item.map(|o| o.outcome.to_decided())
        .or_else(|| s.decided())
        .or_else(refused)
}

/// The branch's hold on a key, where it keeps submission `id` waiting and
/// `key` is of its notice to it.
fn standing_hold<'a>(line: &'a Line, id: u64, key: &str) -> Option<&'a KeyHold> {
    line.doc
        .key_held
        .as_ref()
        .filter(|h| h.notice_key(id) == key && line.kept_by_hold().contains(&id))
}

/// Who confirms: the readers a folder reads as, or the operator, for each
/// of a delivery's own readers, as for an expired outcome whose worktree
/// is gone (`an-expired-outcome-stays-shown-until-its-reader-confirms`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfirmAs {
    /// The folder of the submitter a submit there would record.
    Folder(Submitter),
    /// The operator, for the delivery's own readers, wherever it runs.
    Operator,
}

/// What [`Sluice::confirm`] answers of one key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Confirmation {
    /// Confirmed by this call for `reader`, at `at`: submission `id`'s
    /// outcome on `branch`.
    Confirmed {
        key: String,
        branch: String,
        id: u64,
        reader: String,
        at: String,
    },
    /// The reader's position in the store lies at or past it, at the
    /// delivery under `position` on `position_branch`, numbered `number`,
    /// to which it moved at `at`; nothing written
    /// (`a-reader-keeps-its-own-position`).
    Before {
        key: String,
        branch: String,
        id: u64,
        reader: String,
        at: String,
        position: String,
        position_branch: String,
        number: u64,
    },
    /// No store read holds a delivery of this repository under it.
    NotFound { key: String },
    /// Owed to readers the folder does not read as, which it names.
    Another {
        key: String,
        branch: String,
        readers: Vec<String>,
    },
}

impl Confirmation {
    /// How far it went, of the answers one key can have in several
    /// stores and branches: confirmed over before over another's.
    fn rank(&self) -> u8 {
        match self {
            Confirmation::Confirmed { .. } => 3,
            Confirmation::Before { .. } => 2,
            Confirmation::Another { .. } => 1,
            Confirmation::NotFound { .. } => 0,
        }
    }
}

/// [`Sluice::confirm`]'s answers, one per key in the order given, the
/// branches whose records it could not read, and the stores it could not
/// read, where a key not found may be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Confirmations {
    pub answers: Vec<Confirmation>,
    pub unread: Vec<Unread>,
    pub unread_stores: Vec<UnreadStore>,
}

impl Sluice<'_> {
    /// Confirm each of `keys`, `<id>:<outcome>` as a notice names it, in
    /// each store the host keeps that holds a delivery of this repository
    /// under it, whatever its branch, with weir's `confirm`, which moves the
    /// reader's position in that store forward to the delivery's number,
    /// passing the reader's earlier deliveries there
    /// (`a-reader-keeps-its-own-position`): for the reader the folder reads
    /// as, by [`Here::made`]'s reading of the submission's work, or, as the
    /// operator, for each of the delivery's readers that has not confirmed
    /// it; each committed under its store's hold and said on the host's log
    /// with who confirmed, `confirm` or `operator`. A key at or before the
    /// reader's position says where the position stands, its delivery's key,
    /// branch and number, and commits nothing; one owed to another reader
    /// is refused, naming it; one no store read holds is not found, and a
    /// store it could not read is named.
    pub fn confirm(&self, keys: &[String], who: &ConfirmAs) -> Result<Confirmations> {
        let deliveries = self.seams.deliveries;
        let repository = self.peer.repository.clone();
        let mut drives = deliveries.kept()?;
        drives.sort();
        drives.dedup();
        let mut unread_stores = Vec::new();
        let mut answered: BTreeMap<&str, Confirmation> = BTreeMap::new();
        let now = self.now();
        for drive in &drives {
            let _hold = deliveries.hold(drive);
            let store = DriveStore::new(deliveries, drive);
            let events = match store.events() {
                Ok(events) => events,
                Err(e) => {
                    unread_stores.push(UnreadStore::of(drive, &e));
                    continue;
                }
            };
            // Each delivery under a key given, confirmed in the store's
            // order, so a later one confirmed passes no earlier one before
            // that one's own confirmation.
            let held = weir_delivery::read_after(&events, 0, None)
                .map_err(|refused| anyhow!("reading {}: {refused}", store_name(drive)))?
                .deliveries;
            let under: Vec<(&String, StoreKey, &Numbered<weir_delivery::Delivery>)> = held
                .iter()
                .filter_map(|d| {
                    let k = StoreKey::read(d.event.key().as_str())?;
                    let key = keys.iter().find(|key| k.printed() == **key)?;
                    one_repository(&k.repository, &repository).then_some((key, k, d))
                })
                .collect();
            for (key, k, d) in under {
                let answer = self.confirm_one(&store, &k, &d.event, who, &now)?;
                match answered.get(key.as_str()) {
                    Some(was) if was.rank() >= answer.rank() => {}
                    _ => {
                        answered.insert(key, answer);
                    }
                }
            }
        }
        let answers = keys
            .iter()
            .map(|key| {
                answered
                    .remove(key.as_str())
                    .unwrap_or_else(|| Confirmation::NotFound { key: key.clone() })
            })
            .collect();
        Ok(Confirmations {
            answers,
            unread: Vec::new(),
            unread_stores,
        })
    }

    /// The confirmation by `who` at `now` of `delivery`, under `key` in
    /// `store`, committed there, said on the host's log.
    fn confirm_one<D: sluice_seams::Deliveries>(
        &self,
        store: &DriveStore<D>,
        key: &StoreKey,
        delivery: &weir_delivery::Delivery,
        who: &ConfirmAs,
        now: &str,
    ) -> Result<Confirmation> {
        let repository = self.peer.repository.as_str();
        let (branch, id, printed) = (key.branch.clone(), key.id, key.printed());
        let readers: Vec<StoreReader> = delivery
            .readers()
            .iter()
            .filter_map(|r| StoreReader::read(r.as_str()))
            .collect();
        let (mine, by): (Vec<&StoreReader>, &str) = match who {
            ConfirmAs::Operator => (readers.iter().collect(), "operator"),
            ConfirmAs::Folder(me) => {
                let here = Here::on(&me.worktree);
                let from = self
                    .read_line(&branch)
                    .ok()
                    .and_then(|l| match l.subs.get(&id) {
                        Some(s) => Some(s.from.clone()),
                        None => self
                            .finished_sub(&branch, id)
                            .ok()
                            .flatten()
                            .map(|s| s.from),
                    });
                let mine = readers
                    .iter()
                    .filter(|r| match &from {
                        Some(from) => from.worktree == r.work && self.made(&here, from),
                        None => r.work == me.worktree,
                    })
                    .collect();
                (mine, "confirm")
            }
        };
        if mine.is_empty() {
            return Ok(Confirmation::Another {
                key: printed,
                branch,
                readers: readers.iter().map(|r| r.work.clone()).collect(),
            });
        }
        let mut answer = None;
        for reader in mine {
            let events = store.events()?;
            let confirmed =
                weir_delivery::confirm(&events, &key.to_string(), &reader.to_string(), now)
                    .map_err(|refused| {
                        anyhow!(
                            "confirming {printed} of {branch} for {}: {refused}",
                            reader.work
                        )
                    })?;
            match confirmed {
                weir_delivery::Confirmed::Add(add) => {
                    store.commit(&add)?;
                    self.seams.deliveries.say(&confirmed_line(
                        repository,
                        &branch,
                        id,
                        &printed,
                        &reader.work,
                        by,
                    ));
                    answer = Some(Confirmation::Confirmed {
                        key: printed.clone(),
                        branch: branch.clone(),
                        id,
                        reader: reader.work.clone(),
                        at: now.into(),
                    });
                }
                weir_delivery::Confirmed::AlreadyConfirmed(position) => {
                    let at = StoreKey::read(position.key.as_str());
                    answer.get_or_insert(Confirmation::Before {
                        key: printed.clone(),
                        branch: branch.clone(),
                        id,
                        reader: reader.work.clone(),
                        at: position.at.to_string(),
                        position: at
                            .as_ref()
                            .map_or_else(|| position.key.to_string(), StoreKey::printed),
                        position_branch: at.map(|k| k.branch).unwrap_or_default(),
                        number: position.number.get(),
                    });
                }
            }
        }
        Ok(answer.expect("a reader confirmed or had"))
    }
}

/// Where a decided submission's delivery stands, as a document gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeliveryView {
    /// As its store holds it.
    Kept {
        /// Its key as sluice prints it, `<id>:<outcome>`.
        key: String,
        /// Its number in its store's order
        /// (`sluices-outcomes-are-events-of-its-store`).
        number: u64,
        /// Its reader as sluice prints it: a worktree's branch, or a
        /// request's `pull/<n>`.
        reader: String,
        /// Each reader that it is owed to, as sluice prints them: whoever
        /// asked for the outcome, the submission's submitter first.
        readers: Vec<String>,
        /// `owed`, `expired` or `done`.
        state: &'static str,
        recorded_at: String,
        expires_at: String,
        /// Each hand-over to the reader, its way and when, in order.
        handed: Vec<(String, String)>,
        /// When the reader confirmed it, once it has.
        confirmed: Option<String>,
        /// Whether any reader has confirmed under the reader's name.
        known: bool,
    },
}

impl DeliveryView {
    /// The document's `delivery`.
    pub fn to_json(&self) -> serde_json::Value {
        match self {
            DeliveryView::Kept {
                key,
                number,
                reader,
                readers,
                state,
                recorded_at,
                expires_at,
                handed,
                confirmed,
                known,
            } => serde_json::json!({
                "key": key,
                "number": number,
                "reader": reader,
                "readers": readers,
                "state": state,
                "recorded_at": recorded_at,
                "expires_at": expires_at,
                "handed": handed
                    .iter()
                    .map(|(by, at)| serde_json::json!({ "by": by, "at": at }))
                    .collect::<Vec<_>>(),
                "confirmed": confirmed,
                "known": known,
            }),
        }
    }
}

/// One reader with what it is owed on a branch, as the branch's status
/// shows it, expired or not
/// (`an-expired-outcome-stays-shown-until-its-reader-confirms`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReaderView {
    /// As sluice prints it: a worktree's branch, or a request's
    /// `pull/<n>`.
    pub reader: String,
    /// Whether any reader has confirmed under its name, in any store.
    pub known: bool,
    pub deliveries: Vec<OwedView>,
}

/// One delivery a reader has not confirmed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwedView {
    /// As sluice prints it, `<id>:<outcome>`.
    pub key: String,
    /// The submission its key names.
    pub id: Option<u64>,
    pub expired: bool,
    pub expires_at: String,
    /// Each hand-over to the reader, its way and when, in order.
    pub handed: Vec<(String, String)>,
}

impl OwedOutcome {
    /// Its delivery as a hand-over `by` a way at `at` leaves it, confirmed
    /// with it where `confirms`.
    pub fn left(&self, by: &str, at: &str, confirms: bool) -> DeliveryView {
        let d = &self.owed.delivery;
        let mut handed = handovers(&self.owed);
        handed.push((by.into(), at.into()));
        DeliveryView::Kept {
            key: self.key.clone(),
            number: self.owed.number.get(),
            reader: self.reader.clone(),
            readers: readers_of(d),
            state: match (confirms, self.owed.expired) {
                (true, _) => "done",
                (false, true) => "expired",
                (false, false) => "owed",
            },
            recorded_at: d.recorded_at().to_string(),
            expires_at: d.expires_at().to_string(),
            handed,
            confirmed: confirms.then(|| at.to_string()),
            known: self.known || confirms,
        }
    }
}

/// Each reader that `d` is owed to, as sluice prints them.
fn readers_of(d: &weir_delivery::Delivery) -> Vec<String> {
    d.readers()
        .iter()
        .map(|r| r.to_string())
        .map(|r| StoreReader::read(&r).map_or(r, |r| r.work))
        .collect()
}

fn handovers(owed: &PendingDelivery) -> Vec<(String, String)> {
    owed.handovers
        .iter()
        .map(|h| (h.by.to_string(), h.at.to_string()))
        .collect()
}

impl Sluice<'_> {
    /// Where `sub`'s delivery stands, read from the store of its drive at
    /// this time, with its number there: none for a submission by name, a
    /// withdrawn one or one not decided, nor for one whose delivery the
    /// store does not hold, such as one decided before its outcomes were
    /// events of the store, or whose outbox item the round has still to
    /// record. One whose landing the forge refused gives the refusal's,
    /// which is owed though it decides nothing.
    pub fn delivery_of(&self, sub: &Submission) -> Result<Option<DeliveryView>> {
        if sub.from.by_name()
            || !matches!(
                sub.state,
                State::Landed | State::Failed | State::Conflict | State::Refused
            )
        {
            return Ok(None);
        }
        let Some(printed) = sub.notification() else {
            return Ok(None);
        };
        let Some(key) = StoreKey::of(&self.peer.repository, &sub.branch, &printed) else {
            return Ok(None);
        };
        let drive = drive_of(sub);
        let events = DriveStore::new(self.seams.deliveries, drive).events()?;
        let same = |d: &weir_delivery::Delivery| {
            StoreKey::read(d.key().as_str()).is_some_and(|k| k.folded() == key.folded())
        };
        let held = weir_delivery::read_after(&events, 0, None)
            .map_err(|refused| anyhow!("reading {}: {refused}", store_name(drive)))?;
        let Some(delivery) = held.deliveries.iter().find(|d| same(&d.event)) else {
            return Ok(None);
        };
        let pending = weir_delivery::pending(&events, &self.now())
            .map_err(|refused| anyhow!("reading {}: {refused}", store_name(drive)))?;
        Ok(Some(kept(
            &events,
            &pending,
            delivery,
            &self.known_readers(),
        )))
    }

    /// `sluice-outcomes-reads-every-delivery-after-a-position`: every
    /// delivery of this repository in `drive`'s store numbered after
    /// `after`, each with its submission and where it stands, in the
    /// store's order, read through weir's `read_after`. It takes no hold,
    /// records nothing and holds no position. `position` is the number of
    /// the last of the store's delivery events read, or `after` where none
    /// lies past it; or, where a delivery's branch could not be read, the
    /// number just before the first such delivery, so a later read gives it
    /// again, that branch among the `unread`
    /// (`a-reader-keeps-its-own-position`,
    /// `a-branch-that-cannot-be-read-is-refused-alone`). A drive whose store
    /// the host does not keep reads as empty; one whose store cannot be
    /// read gives nothing, its position `after`, and is among the unread
    /// stores.
    pub fn outcomes_after(&self, drive: &str, after: u64) -> Result<OutcomesRead> {
        let repository = self.peer.repository.as_str();
        let mut read = OutcomesRead {
            outcomes: Vec::new(),
            position: after,
            unread: Vec::new(),
            unread_stores: Vec::new(),
        };
        let (events, settled) = match DriveStore::new(self.seams.deliveries, drive).settling() {
            Ok(read) => read,
            Err(e) => {
                read.unread_stores.push(UnreadStore::of(drive, &e));
                return Ok(read);
            }
        };
        // A number that is not settled may be another outcome's yet, which a
        // reader that saved it would miss.
        let past = weir_delivery::read_after(&events[..settled], after, None)
            .map_err(|refused| anyhow!("reading {}: {refused}", store_name(drive)))?;
        let pending = weir_delivery::pending(&events, &self.now())
            .map_err(|refused| anyhow!("reading {}: {refused}", store_name(drive)))?;
        let known = self.known_readers();
        let mut lines = Lines::default();
        let mut first_unread: Option<u64> = None;
        for d in &past.deliveries {
            let Some(key) = StoreKey::read(d.event.key().as_str()) else {
                continue;
            };
            if !one_repository(&key.repository, repository) {
                continue;
            }
            let line = match lines.of(self, &key.branch) {
                Ok(line) => line,
                Err(u) => {
                    first_unread.get_or_insert(d.number.get());
                    if !read.unread.contains(&u) {
                        read.unread.push(u);
                    }
                    continue;
                }
            };
            let sub = match line.subs.get(&key.id) {
                Some(s) => s.clone(),
                None => match self.reach(&key.branch, key.id)? {
                    Some(s) => s,
                    None => continue,
                },
            };
            let printed = key.printed();
            read.outcomes.push(ReadOutcome {
                branch: key.branch.clone(),
                decided: decided_of(line, &sub, &printed),
                notice: d.event.message().to_string(),
                delivery: kept(&events, &pending, d, &known),
                submission: sub,
            });
        }
        read.position = match first_unread {
            Some(n) => (n - 1).max(after),
            None => past.last,
        };
        Ok(read)
    }

    /// Each reader owed something on `branch` at this time, in any store
    /// the host keeps, owed or expired, with its deliveries and their
    /// hand-overs, in the order weir's `pending` gives them, store by
    /// store; a reader known where any store knows its name
    /// (`an-expired-outcome-stays-shown-until-its-reader-confirms`).
    pub fn owed_on_branch(&self, branch: &str) -> Result<Vec<ReaderView>> {
        let deliveries = self.seams.deliveries;
        let repository = self.peer.repository.as_str();
        let mut drives = deliveries.kept()?;
        drives.sort();
        let known = self.known_readers();
        let mut views: Vec<ReaderView> = Vec::new();
        for drive in &drives {
            let events = DriveStore::new(deliveries, drive).events()?;
            let owed = weir_delivery::pending(&events, &self.now())
                .map_err(|refused| anyhow!("reading {}: {refused}", store_name(drive)))?;
            for r in owed.readers {
                let Some(reader) = StoreReader::read(r.reader.as_str()) else {
                    continue;
                };
                if !one_repository(&reader.repository, repository) {
                    continue;
                }
                let owed: Vec<OwedView> =
                    r.deliveries
                        .iter()
                        .filter_map(|d| {
                            let key = StoreKey::read(d.delivery.key().as_str())?;
                            (one_repository(&key.repository, repository) && key.branch == branch)
                                .then(|| OwedView {
                                    key: key.printed(),
                                    id: Some(key.id),
                                    expired: d.expired,
                                    expires_at: d.delivery.expires_at().to_string(),
                                    handed: handovers(d),
                                })
                        })
                        .collect();
                if owed.is_empty() {
                    continue;
                }
                let known = r.known || known.contains(r.reader.as_str());
                match views.iter_mut().find(|v| v.reader == reader.work) {
                    Some(view) => {
                        view.known |= known;
                        view.deliveries.extend(owed);
                    }
                    None => views.push(ReaderView {
                        reader: reader.work,
                        known,
                        deliveries: owed,
                    }),
                }
            }
        }
        Ok(views)
    }
}

/// One delivery read after a position, as `sluice outcomes` gives it
/// (`sluice-outcomes-reads-every-delivery-after-a-position`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadOutcome {
    pub branch: String,
    /// Its submission's record as read, live or finished.
    pub submission: Submission,
    /// What the outcome decided, where its submission's record still says.
    pub decided: Option<Decided>,
    /// Its notice, the delivery's message, as the round recorded it.
    pub notice: String,
    /// Where its delivery stands, with its number.
    pub delivery: DeliveryView,
}

/// What [`Sluice::outcomes_after`] read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutcomesRead {
    /// In the store's order.
    pub outcomes: Vec<ReadOutcome>,
    /// The number to read after next.
    pub position: u64,
    /// The branches whose records it could not read.
    pub unread: Vec<Unread>,
    /// The store, where it could not be read.
    pub unread_stores: Vec<UnreadStore>,
}

/// Where `delivery` stands among `events`, as `pending` reads them:
/// `owed`, `expired`, or `done` once its reader's position reaches it, at
/// the time that position moved there, with its hand-overs to the reader
/// and whether the reader's name is known, here or in `known`
/// (`a-reader-keeps-its-own-position`).
fn kept(
    events: &[Numbered],
    pending: &Pending,
    delivery: &Numbered<weir_delivery::Delivery>,
    known: &BTreeSet<String>,
) -> DeliveryView {
    let d = &delivery.event;
    let key = d.key().to_string();
    let reader = d
        .readers()
        .first()
        .map(|r| r.to_string())
        .unwrap_or_default();
    let mine = pending.readers.iter().find(|o| o.reader.as_str() == reader);
    let standing = mine.and_then(|o| {
        o.deliveries
            .iter()
            .find(|p| p.delivery.key().as_str() == key)
    });
    // Confirmed once the reader's position among its writer's deliveries
    // reaches it, by this delivery's confirmation or a later one's. One of
    // two writers' is confirmed alone, and shows no time.
    let confirmed = pending
        .positions
        .iter()
        .find(|p| {
            p.reader.as_str() == reader
                && p.writer == delivery.writer
                && p.number >= delivery.number
        })
        .map(|p| p.at.to_string());
    let handed = events
        .iter()
        .filter_map(|n| match &n.event {
            weir_delivery::Event::Handover(h)
                if h.key.as_str() == key && h.reader.as_str() == reader =>
            {
                Some((h.by.to_string(), h.at.to_string()))
            }
            _ => None,
        })
        .collect();
    let known = confirmed.is_some() || mine.is_some_and(|o| o.known) || known.contains(&reader);
    DeliveryView::Kept {
        state: match standing {
            None => "done",
            Some(p) if p.expired => "expired",
            Some(_) => "owed",
        },
        recorded_at: d.recorded_at().to_string(),
        expires_at: d.expires_at().to_string(),
        number: delivery.number.get(),
        key: StoreKey::read(&key).map_or(key, |k| k.printed()),
        reader: StoreReader::read(&reader).map_or(reader, |r| r.work),
        readers: readers_of(d),
        handed,
        confirmed,
        known,
    }
}
