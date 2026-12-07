//! What a folder's readers are owed, read from the branches' deliveries
//! with weir's `pending`, and each hand-over of it recorded, one write per
//! branch under its lock
//! (`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`).

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{anyhow, Result};
use sluice_seams::{Decided, Guard, Submitter};

use crate::line::{submission_of, Line};
use crate::ops::Unread;
use crate::overview::Here;
use crate::records::{State, Submission};
use crate::Sluice;

/// One outcome owed to a reader a folder reads as, as read under its
/// branch's lock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwedOutcome {
    pub branch: String,
    /// Its submission's record as read, live or finished.
    pub submission: Submission,
    pub decided: Decided,
    /// Its key, `<id>:<outcome>`.
    pub key: String,
    /// The reader it is owed to, as its delivery names it: a worktree's
    /// branch, or a request's `pull/<n>`.
    pub reader: String,
    /// Its delivery, owed or expired, with its hand-overs to the reader,
    /// as weir's `pending` read it.
    pub owed: weir_delivery::PendingDelivery,
    /// Whether any branch's store knows the reader's name: whether a reader
    /// has ever confirmed under it.
    pub known: bool,
}

/// Which of a folder's owed outcomes a read takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Collect {
    /// Every one owed or expired, on every branch: `sluice inbox`.
    All,
    /// Only those no way has handed to their reader yet:
    /// `sluice inbox --new`.
    New,
    /// Submission `id` of `branch` alone, where it is owed: a wait's own.
    One { branch: String, id: u64 },
}

/// A folder's owed outcomes, with the lock of each branch that holds one,
/// so no round pushes one of them while they are handed over.
/// [`Owed::hand`] records the hand-over; dropped without it, it records
/// nothing and lets the locks go, and each stays owed with no hand-over by
/// it, to be handed over again under the same key.
pub struct Owed<'s, 'a> {
    sluice: &'s Sluice<'a>,
    /// When they are handed over: what [`Owed::hand`] records.
    pub at: String,
    /// In branch, then number, order: the order of each branch's feed.
    pub outcomes: Vec<OwedOutcome>,
    /// The branches it could not read; every other was read
    /// (`a-branch-that-cannot-be-read-is-refused-alone`).
    pub unread: Vec<Unread>,
    _locks: Vec<Box<dyn Guard + 'a>>,
}

impl Owed<'_, '_> {
    /// Record each outcome handed to its reader `by` a way, reaching `to`,
    /// with weir's `deliver`, one write per branch, each logged `handed`.
    /// A hand-over confirms nothing by itself
    /// (`a-hand-over-confirms-nothing-by-itself`): where `confirms`, each
    /// reader's position on each branch moves forward to the last delivery
    /// handed to it there, in the same write as the hand-overs, which
    /// passes the earlier ones, logged `confirmed`
    /// (`a-reader-keeps-its-own-position`). One its reader's position
    /// passed since it was read, by another host, is left.
    pub fn hand(self, by: &str, to: &str, confirms: bool) -> Result<()> {
        let mut by_branch: BTreeMap<&str, Vec<&OwedOutcome>> = BTreeMap::new();
        for o in &self.outcomes {
            by_branch.entry(&o.branch).or_default().push(o);
        }
        for (branch, mut outcomes) in by_branch {
            outcomes.sort_by_key(|o| o.owed.delivery.number());
            let last: BTreeMap<&str, weir_delivery::Number> = outcomes
                .iter()
                .map(|o| (o.reader.as_str(), o.owed.delivery.number()))
                .collect();
            self.sluice.update(branch, |l| {
                for o in &outcomes {
                    let confirming =
                        confirms && last.get(o.reader.as_str()) == Some(&o.owed.delivery.number());
                    l.hand(
                        o.submission.id,
                        &o.key,
                        &o.reader,
                        by,
                        to,
                        confirming,
                        &self.at,
                    )?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }
}

impl<'a> Sluice<'a> {
    /// The outcomes `me`'s readers are owed on any branch, as `collect`
    /// takes them: each delivery weir's `pending` reads as owed or expired
    /// at this time, live or finished, to a reader the folder reads as, its
    /// branch or a request's opened from it, that lies past the position
    /// sluice holds for that reader on its branch, or every one where it
    /// holds none (`a-reader-keeps-its-own-position`), by
    /// [`Here::made`]'s reading of the submission's work; never one by
    /// name (`a-submission-by-name-is-the-branchs-own-work`), withdrawn or
    /// not decided. Read first with no lock, then again under the lock of
    /// each branch holding one, taken in the branches' order so two
    /// collectors never wait on each other. A branch it cannot read is
    /// among the unread and the others are read still
    /// (`a-branch-that-cannot-be-read-is-refused-alone`); for one
    /// submission, its branch unread fails the read. Nothing is written
    /// until [`Owed::hand`].
    pub fn owed<'s>(&'s self, me: &Submitter, collect: Collect) -> Result<Owed<'s, 'a>> {
        let at = self.now();
        let here = Here::on(&me.worktree);
        let branches = match &collect {
            Collect::One { branch, .. } => vec![branch.clone()],
            _ => {
                let mut all = self.seams.state.branches()?;
                all.sort();
                all.dedup();
                all
            }
        };
        let mut unread = Vec::new();
        let mut holding = Vec::new();
        let mut known = self.known_readers();
        for b in branches {
            let found = self
                .read_line(&b)
                .and_then(|line| self.owed_on(&line, &here, &collect, &at, &known));
            match found {
                Ok(found) if found.is_empty() => {}
                Ok(_) => holding.push(b),
                Err(e) if matches!(collect, Collect::One { .. }) => return Err(e),
                Err(e) => unread.push(Unread::of(&b, &e)),
            }
        }
        let state = self.seams.state;
        let mut locks = Vec::new();
        let mut outcomes = Vec::new();
        for b in holding {
            locks.push(state.wait_lock(&b)?);
            let found = self.read_line(&b).and_then(|line| {
                known.extend(known_in(&line));
                self.owed_on(&line, &here, &collect, &at, &known)
            });
            match found {
                Ok(found) => outcomes.extend(found),
                Err(e) if matches!(collect, Collect::One { .. }) => return Err(e),
                Err(e) => unread.push(Unread::of(&b, &e)),
            }
        }
        unread.sort_by(|x, y| x.branch.cmp(&y.branch));
        Ok(Owed {
            sluice: self,
            at,
            outcomes,
            unread,
            _locks: locks,
        })
    }

    /// Every reader's name some branch's store knows, from the branches'
    /// records as the host holds them, a branch it cannot read passed over.
    pub fn known_readers(&self) -> BTreeSet<String> {
        let Ok(branches) = self.seams.state.branches() else {
            return BTreeSet::new();
        };
        branches
            .iter()
            .filter_map(|b| {
                let snapshot = self.seams.state.read_held(b).ok()?;
                Line::load(b, snapshot).ok()
            })
            .flat_map(|line| known_in(&line))
            .collect()
    }

    /// The outcomes on `line`'s branch owed to the folder `here`'s readers
    /// at `at`, as `collect` takes them, in the order of the branch's feed.
    fn owed_on(
        &self,
        line: &Line,
        here: &Here<'_>,
        collect: &Collect,
        at: &str,
        known: &BTreeSet<String>,
    ) -> Result<Vec<OwedOutcome>> {
        let branch = line.branch.as_str();
        let owed = weir_delivery::pending(line.deliveries(), at)
            .map_err(|refused| anyhow!("reading {branch}'s deliveries: {refused}"))?;
        let mut found = Vec::new();
        for r in owed.readers {
            let reader = r.reader.as_str();
            // Only a name a folder can read as: its branch, or a request's.
            if reader != here.branch() && !reader.starts_with("pull/") {
                continue;
            }
            for d in r.deliveries {
                let key = d.delivery.key().as_str();
                let Some(id) = submission_of(key) else {
                    continue;
                };
                if let Collect::One { id: only, .. } = collect {
                    if id != *only {
                        continue;
                    }
                }
                if *collect == Collect::New && !d.handovers.is_empty() {
                    continue;
                }
                // A finished delivery a carry brought names a submission
                // that finished in the home it came from.
                let s = match line.subs.get(&id) {
                    Some(s) => s.clone(),
                    None => match self.reach(branch, id)? {
                        Some(s) => s,
                        None => continue,
                    },
                };
                // A held landing's refusal is owed as an outcome is, and
                // handed over as one, deciding none
                // (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`).
                if !matches!(
                    s.state,
                    State::Landed | State::Failed | State::Conflict | State::Refused
                ) || s.from.worktree != reader
                    || !self.made(here, &s.from)
                {
                    continue;
                }
                let Some(decided) = decided_of(line, &s, key) else {
                    continue;
                };
                found.push(OwedOutcome {
                    branch: branch.into(),
                    submission: s,
                    decided,
                    key: key.into(),
                    reader: reader.into(),
                    known: r.known || known.contains(reader),
                    owed: d,
                });
            }
        }
        found.sort_by_key(|o| o.owed.delivery.number());
        Ok(found)
    }
}

/// What submission `s`'s outcome under `key` decided, as `line` holds it:
/// its outbox item's while the round has it to push, else its record's,
/// else a refusal the round has pushed, read from the landing that holds
/// it, as its outbox item named it.
fn decided_of(line: &Line, s: &Submission, key: &str) -> Option<Decided> {
    let item = line.doc.outbox.iter().find(|o| o.id == key);
    let refused = || {
        line.refusal_of(s.id).map(|r| Decided::Refused {
            words: r.words.clone(),
        })
    };
    item.map(|o| o.outcome.to_decided())
        .or_else(|| s.decided())
        .or_else(refused)
}

/// The readers' names `line`'s deliveries know.
fn known_in(line: &Line) -> Vec<String> {
    line.deliveries()
        .iter()
        .filter_map(|r| match r {
            weir_delivery::Record::Known(k) => Some(k.reader.to_string()),
            _ => None,
        })
        .collect()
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
    /// The reader's position on `branch` lies at or past it, at the
    /// delivery under `position`, numbered `number`, to which it moved at
    /// `at`; nothing written (`a-reader-keeps-its-own-position`).
    Before {
        key: String,
        branch: String,
        id: u64,
        reader: String,
        at: String,
        position: String,
        number: u64,
    },
    /// No branch read holds a delivery under it.
    NotFound { key: String },
    /// Owed to readers the folder does not read as, which it names.
    Another {
        key: String,
        branch: String,
        readers: Vec<String>,
    },
}

/// [`Sluice::confirm`]'s answers, one per key in the order given, and
/// the branches it could not read, where a key not found may be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Confirmations {
    pub answers: Vec<Confirmation>,
    pub unread: Vec<Unread>,
}

impl Sluice<'_> {
    /// Confirm each of `keys` on whichever branch holds a delivery under
    /// it, live or finished, with weir's `confirm`, which moves the
    /// reader's position on that branch forward to the delivery's number,
    /// passing the reader's earlier deliveries there
    /// (`a-reader-keeps-its-own-position`): for the reader the folder reads
    /// as, by [`Here::made`]'s reading of the submission's work, or, as
    /// the operator, for each of the delivery's readers that has not
    /// confirmed it; each confirmation written under the branch's lock,
    /// one write per branch, and logged `confirmed`, `by` `confirm` or
    /// `operator`. A key at or before the reader's position says where the
    /// position stands, its delivery's key and number, and writes nothing;
    /// one owed to another reader is refused, naming it; one no branch
    /// read holds is not found, and a branch it could not read is named
    /// (`a-branch-that-cannot-be-read-is-refused-alone`).
    pub fn confirm(&self, keys: &[String], who: &ConfirmAs) -> Result<Confirmations> {
        let mut branches = self.seams.state.branches()?;
        branches.sort();
        branches.dedup();
        let mut unread = Vec::new();
        let mut at_branch: BTreeMap<&str, String> = BTreeMap::new();
        for b in &branches {
            match self.read_line(b) {
                Ok(line) => {
                    for key in keys {
                        if !at_branch.contains_key(key.as_str()) && line.delivery(key)?.is_some() {
                            at_branch.insert(key, b.clone());
                        }
                    }
                }
                Err(e) => unread.push(Unread::of(b, &e)),
            }
        }
        let mut answered: BTreeMap<&str, Confirmation> = BTreeMap::new();
        let mut by_branch: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (key, branch) in &at_branch {
            by_branch.entry(branch).or_default().push(key);
        }
        let now = self.now();
        for (branch, keyed) in by_branch {
            let _lock = self.seams.state.wait_lock(branch)?;
            let mut got = Vec::new();
            self.update(branch, |l| {
                got = keyed
                    .iter()
                    .map(|key| self.confirm_on(l, key, who, &now))
                    .collect::<Result<Vec<_>>>()?;
                Ok(())
            })?;
            for (key, answer) in keyed.into_iter().zip(got) {
                answered.insert(key, answer);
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
        unread.sort_by(|x, y| x.branch.cmp(&y.branch));
        Ok(Confirmations { answers, unread })
    }

    /// The confirmation of `key` on `l` by `who` at `now`, added to `l`
    /// with its `confirmed` lines.
    fn confirm_on(
        &self,
        l: &mut Line,
        key: &str,
        who: &ConfirmAs,
        now: &str,
    ) -> Result<Confirmation> {
        let branch = l.branch.clone();
        let id = submission_of(key).unwrap_or_default();
        let Some(readers) = readers_of(l, key)? else {
            return Ok(Confirmation::NotFound { key: key.into() });
        };
        let (mine, by): (Vec<String>, &str) = match who {
            ConfirmAs::Operator => (readers.clone(), "operator"),
            ConfirmAs::Folder(me) => {
                let here = Here::on(&me.worktree);
                let from = match l.subs.get(&id) {
                    Some(s) => Some(s.from.clone()),
                    None => self.finished_sub(&branch, id)?.map(|s| s.from),
                };
                let mine = readers
                    .iter()
                    .filter(|r| match &from {
                        Some(from) => from.worktree == **r && self.made(&here, from),
                        None => **r == me.worktree,
                    })
                    .cloned()
                    .collect();
                (mine, "confirm")
            }
        };
        if mine.is_empty() {
            return Ok(Confirmation::Another {
                key: key.into(),
                branch,
                readers,
            });
        }
        let mut answer = None;
        for reader in &mine {
            let confirmed = weir_delivery::confirm(l.deliveries(), key, reader, now)
                .map_err(|refused| anyhow!("confirming {key} on {branch}: {refused}"))?;
            match confirmed {
                weir_delivery::Confirmed::Add(add) => {
                    l.add_deliveries(&add);
                    l.log(
                        now,
                        crate::records::Event::Confirmed {
                            id,
                            key: key.into(),
                            reader: reader.clone(),
                            by: by.into(),
                        },
                    );
                    answer = Some(Confirmation::Confirmed {
                        key: key.into(),
                        branch: branch.clone(),
                        id,
                        reader: reader.clone(),
                        at: now.into(),
                    });
                }
                weir_delivery::Confirmed::AlreadyConfirmed(position) => {
                    answer.get_or_insert(Confirmation::Before {
                        key: key.into(),
                        branch: branch.clone(),
                        id,
                        reader: reader.clone(),
                        at: position.at.to_string(),
                        position: position.key.to_string(),
                        number: position.number.get(),
                    });
                }
            }
        }
        Ok(answer.expect("a reader confirmed or had"))
    }
}

/// The readers of the delivery `line` holds under `key`, the first under
/// it, which stands.
fn readers_of(line: &Line, key: &str) -> Result<Option<Vec<String>>> {
    Ok(line
        .delivery(key)?
        .map(|d| d.readers().iter().map(|r| r.to_string()).collect()))
}

/// Where a decided submission's delivery stands, as a document gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeliveryView {
    /// As the branch's deliveries hold it.
    Kept {
        key: String,
        /// Its number in its branch's feed
        /// (`each-branchs-deliveries-are-one-feed`).
        number: u64,
        reader: String,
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
    /// Done and let go of before deliveries moved to the finished records
    /// with their submissions: nothing else of it is kept.
    LetGo { key: String },
}

impl DeliveryView {
    /// The document's `delivery`.
    pub fn to_json(&self) -> serde_json::Value {
        match self {
            DeliveryView::LetGo { key } => serde_json::json!({ "key": key, "state": "done" }),
            DeliveryView::Kept {
                key,
                number,
                reader,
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
    pub reader: String,
    /// Whether any reader has confirmed under its name, on any branch.
    pub known: bool,
    pub deliveries: Vec<OwedView>,
}

/// One delivery a reader has not confirmed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwedView {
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
            number: d.number().get(),
            reader: self.reader.clone(),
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

fn handovers(owed: &weir_delivery::PendingDelivery) -> Vec<(String, String)> {
    owed.handovers
        .iter()
        .map(|h| (h.by.to_string(), h.at.to_string()))
        .collect()
}

impl Sluice<'_> {
    /// Where `sub`'s delivery stands, read from its branch's records at
    /// this time, live or finished, with its number: none for a submission
    /// by name, a withdrawn one or one not decided, nor for one decided
    /// before deliveries were recorded that is live still; one finished
    /// whose delivery the records no longer hold was done and let go of
    /// before deliveries moved with their submissions
    /// (`a-delivery-moves-to-the-finished-records-with-its-submission`).
    /// One whose landing the forge refused gives the refusal's, which is
    /// owed though it decides nothing.
    pub fn delivery_of(&self, sub: &Submission) -> Result<Option<DeliveryView>> {
        if sub.from.by_name()
            || !matches!(
                sub.state,
                State::Landed | State::Failed | State::Conflict | State::Refused
            )
        {
            return Ok(None);
        }
        let Some(key) = sub.notification() else {
            return Ok(None);
        };
        let line = self.read_line(&sub.branch)?;
        let records = line.deliveries();
        let Some(delivery) = line.delivery(&key)? else {
            return Ok((!line.subs.contains_key(&sub.id)).then_some(DeliveryView::LetGo { key }));
        };
        let pending = weir_delivery::pending(records, &self.now())
            .map_err(|refused| anyhow!("reading {}'s deliveries: {refused}", sub.branch))?;
        Ok(Some(kept(
            records,
            &pending,
            &delivery,
            &self.known_readers(),
        )))
    }

    /// `each-branchs-deliveries-are-one-feed`,
    /// `sluice-outcomes-reads-every-delivery-after-a-position`: every
    /// delivery of every branch numbered after `after`'s number for that
    /// branch, or from the first where it names none, each with its
    /// submission and where it stands, in branch then number order, read
    /// through weir's `read_after` from the records as this sluice reads
    /// them, live and finished. It takes no lock, records nothing and holds
    /// no position. `position` gives each branch with the number of the last
    /// delivery read, never before the number `after` gave it, and keeps
    /// the number `after` gave a branch it could not read, or no longer
    /// finds; a branch it could not read is among the `unread`
    /// (`a-reader-keeps-its-own-position`,
    /// `a-branch-that-cannot-be-read-is-refused-alone`).
    pub fn outcomes_after(&self, after: &BTreeMap<String, u64>) -> Result<OutcomesRead> {
        let mut branches = self.seams.state.branches()?;
        branches.sort();
        branches.dedup();
        let known = self.known_readers();
        let now = self.now();
        let mut read = OutcomesRead {
            outcomes: Vec::new(),
            position: after.clone(),
            unread: Vec::new(),
        };
        for b in &branches {
            let from = after.get(b).copied().unwrap_or(0);
            let found = self.read_line(b).and_then(|line| {
                let past = weir_delivery::read_after(line.deliveries(), from, None)
                    .map_err(|refused| anyhow!("reading {b}'s deliveries: {refused}"))?;
                let pending = weir_delivery::pending(line.deliveries(), &now)
                    .map_err(|refused| anyhow!("reading {b}'s deliveries: {refused}"))?;
                let mut outcomes = Vec::new();
                for d in &past.deliveries {
                    let Some(id) = submission_of(d.key().as_str()) else {
                        continue;
                    };
                    let sub = match line.subs.get(&id) {
                        Some(s) => s.clone(),
                        None => match self.reach(b, id)? {
                            Some(s) => s,
                            None => continue,
                        },
                    };
                    outcomes.push(ReadOutcome {
                        branch: b.clone(),
                        decided: decided_of(&line, &sub, d.key().as_str()),
                        notice: d.message().to_string(),
                        delivery: kept(line.deliveries(), &pending, d, &known),
                        submission: sub,
                    });
                }
                Ok((outcomes, past.last))
            });
            match found {
                Ok((outcomes, last)) => {
                    read.outcomes.extend(outcomes);
                    let number = last.max(from);
                    if number > 0 {
                        read.position.insert(b.clone(), number);
                    }
                }
                Err(e) => read.unread.push(Unread::of(b, &e)),
            }
        }
        Ok(read)
    }

    /// Each reader owed something on `branch` at this time, owed or
    /// expired, with its deliveries and their hand-overs, in the order
    /// weir's `pending` gives them; a reader known where any branch's store
    /// knows its name (`an-expired-outcome-stays-shown-until-its-reader-confirms`).
    pub fn owed_on_branch(&self, branch: &str) -> Result<Vec<ReaderView>> {
        let line = self.read_line(branch)?;
        let owed = weir_delivery::pending(line.deliveries(), &self.now())
            .map_err(|refused| anyhow!("reading {branch}'s deliveries: {refused}"))?;
        if owed.readers.is_empty() {
            return Ok(Vec::new());
        }
        let known = self.known_readers();
        Ok(owed
            .readers
            .into_iter()
            .map(|r| ReaderView {
                known: r.known || known.contains(r.reader.as_str()),
                reader: r.reader.to_string(),
                deliveries: r
                    .deliveries
                    .iter()
                    .map(|d| OwedView {
                        key: d.delivery.key().to_string(),
                        id: submission_of(d.delivery.key().as_str()),
                        expired: d.expired,
                        expires_at: d.delivery.expires_at().to_string(),
                        handed: handovers(d),
                    })
                    .collect(),
            })
            .collect())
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
    /// In branch, then number, order.
    pub outcomes: Vec<ReadOutcome>,
    /// Each branch with the number of the last delivery read.
    pub position: BTreeMap<String, u64>,
    /// The branches it could not read; every other was read.
    pub unread: Vec<Unread>,
}

/// Where `delivery` stands among `records`, as `pending` reads them:
/// `owed`, `expired`, or `done` once its reader's position reaches it, at
/// the time that position moved there, with its hand-overs to the reader
/// and whether the reader's name is known, here or in `known`
/// (`a-reader-keeps-its-own-position`).
fn kept(
    records: &[weir_delivery::Record],
    pending: &weir_delivery::Pending,
    delivery: &weir_delivery::Delivery,
    known: &BTreeSet<String>,
) -> DeliveryView {
    let key = delivery.key().to_string();
    let reader = delivery
        .readers()
        .first()
        .map(|r| r.to_string())
        .unwrap_or_default();
    let mine = pending.readers.iter().find(|o| o.reader.as_str() == reader);
    let standing = mine.and_then(|o| {
        o.deliveries
            .iter()
            .find(|d| d.delivery.key().as_str() == key)
    });
    // Confirmed once the reader's position reaches it, by this delivery's
    // confirmation or a later one's.
    let confirmed = pending
        .positions
        .iter()
        .find(|p| p.reader.as_str() == reader && p.number >= delivery.number())
        .map(|p| p.at.to_string());
    let handed = records
        .iter()
        .filter_map(|r| match r {
            weir_delivery::Record::Handover(h)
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
            Some(d) if d.expired => "expired",
            Some(_) => "owed",
        },
        recorded_at: delivery.recorded_at().to_string(),
        expires_at: delivery.expires_at().to_string(),
        number: delivery.number().get(),
        key,
        reader,
        handed,
        confirmed,
        known,
    }
}
