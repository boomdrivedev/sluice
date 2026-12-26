//! The log of a branch: its events, each named for the one thing that
//! happened (`each-thing-that-happens-on-a-branch-is-one-event@3c31686ac9bd`),
//! and which of them count.
//!
//! An event is written before the store has its order, so it can come after
//! an event that its writer had not seen. Each copy of the store then reads
//! the same events in the same order, and passes over the same ones: a
//! decision of a host that does not lead any more, a second claim of a run, a
//! second end of a claim, a landing whose work had left before it began.
//! What is passed over changes nothing.
//!
//! [`read`] is the one reader of an event, [`write`] says what a decision
//! changes as events, and [`Named`] is what the reader keeps of the ids
//! beside the branch's records.

pub mod read;
pub mod write;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sluice_events::Event;

use super::RunRef;
use crate::line::Line;

/// The host that decides for the branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lead {
    /// Its copy of the store. A computer that starts again has the same.
    pub client: String,
    /// Its term, higher than each before it.
    pub term: u64,
}

/// A submission that waits, by what the events name it with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    /// Its id.
    pub id: String,
    /// The lease that it was submitted under; none for work without a
    /// launch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease: Option<u64>,
    /// Who asked to take it out of the queue first, and by which event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_out: Option<AskedOut>,
    /// The submission from the same branch that replaces it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<u64>,
}

/// A request to take a submission out of the queue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskedOut {
    /// The request's event.
    pub event: String,
    /// Who asked.
    pub by: String,
}

impl Waiting {
    /// The lead owes it an answer: somebody asked it out, or newer work of
    /// its branch came.
    pub fn owed(&self) -> bool {
        self.asked_out.is_some() || self.replaced_by.is_some()
    }
}

/// The claim of a run that counts: its first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claimed {
    /// The claim's event, which each later event of the run names.
    pub event: String,
    /// The copy of the store that wrote it.
    pub client: String,
}

/// A run of a combination, by its place among the combination's runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Planned {
    /// The combination.
    pub combination: String,
    /// The run's place among its runs, from 0.
    pub run: usize,
    /// Its claim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claim: Option<Claimed>,
}

/// What the events name by ids of their own, for what still waits.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Named {
    /// The host that leads.
    pub lead: Option<Lead>,
    /// Each submission that waits, by its number.
    pub waiting: BTreeMap<u64, Waiting>,
    /// Each run of a combination that stands, by its id.
    pub runs: BTreeMap<String, Planned>,
    /// How many runs each of those combinations has planned.
    pub planned: BTreeMap<String, usize>,
    /// The landing that began and has no end.
    pub landing: Option<String>,
}

impl Named {
    /// Nothing was named yet.
    pub fn is_empty(&self) -> bool {
        *self == Named::default()
    }

    /// The number of the submission `id`, while it waits.
    pub fn number(&self, id: &str) -> Option<u64> {
        let found = self.waiting.iter().find(|(_, w)| w.id == id);
        found.map(|(number, _)| *number)
    }

    /// The id of `run`.
    pub fn run_id(&self, run: &RunRef) -> Option<&str> {
        let same = |p: &Planned| p.combination == run.owner && p.run == run.run;
        let found = self.runs.iter().find(|(_, p)| same(p));
        found.map(|(id, _)| id.as_str())
    }

    /// Whether a decision of the copy `client` in `term` counts.
    pub fn leads(&self, client: &str, term: u64) -> bool {
        let lead = self.lead.as_ref();
        lead.is_some_and(|lead| lead.client == client && lead.term == term)
    }

    /// The submissions that the lead owes an answer, in order.
    pub fn owed(&self) -> Vec<u64> {
        let owed = self.waiting.iter().filter(|(_, w)| w.owed());
        owed.map(|(number, _)| *number).collect()
    }

    /// The submission `number` came as `id`, from the branch that the
    /// submissions `earlier` came from. It replaces each of them, but for one
    /// of a higher lease, which replaces it.
    pub(super) fn submitted(&mut self, number: u64, id: &str, lease: Option<u64>, earlier: &[u64]) {
        let mut replaced_by = None;
        for n in earlier {
            let Some(before) = self.waiting.get_mut(n) else {
                continue;
            };
            let lower = lease.zip(before.lease).is_some_and(|(new, old)| new < old);
            match lower {
                true => replaced_by = Some(*n),
                false => before.replaced_by = Some(number),
            }
        }
        let waiting = Waiting {
            id: id.into(),
            lease,
            asked_out: None,
            replaced_by,
        };
        self.waiting.insert(number, waiting);
    }

    /// The first request to take the submission `number` out is the one that
    /// is answered.
    pub(super) fn asked_out(&mut self, number: u64, event: &str, by: &str) {
        if let Some(waiting) = self.waiting.get_mut(&number) {
            waiting.asked_out.get_or_insert_with(|| AskedOut {
                event: event.into(),
                by: by.into(),
            });
        }
    }
}

/// The submissions of the branch `work` that wait in `line`.
pub(super) fn of_work(line: &Line, work: &str) -> Vec<u64> {
    let named = &line.doc.named;
    let same = |n: &&u64| line.subs.get(n).is_some_and(|s| s.from.worktree == work);
    named.waiting.keys().filter(same).copied().collect()
}

/// The numbers of the submissions of one repository, which the store counts
/// over all its branches in the order of the log.
#[derive(Clone, Debug, Default)]
pub struct Numbers {
    first: Option<u64>,
    by_id: BTreeMap<String, u64>,
}

impl Numbers {
    /// The number that the submission `id` has; none for one that is new.
    pub fn known(&self, id: &str) -> Option<u64> {
        self.by_id.get(id).copied()
    }

    /// The number that the next submission gets.
    pub fn next(&self) -> u64 {
        self.first.unwrap_or(1) + self.by_id.len() as u64
    }

    /// Counts `event`. The first event that starts the numbers counts, and
    /// only before any submission.
    pub fn read(&mut self, event: &Event) {
        match event {
            Event::SubmissionNumberingStarted(e)
                if self.first.is_none() && self.by_id.is_empty() =>
            {
                self.first = u64::try_from(e.first_submission_number).ok();
            }
            Event::WorkSubmitted(e) if !self.by_id.contains_key(&e.submission_id) => {
                self.by_id.insert(e.submission_id.clone(), self.next());
            }
            _ => {}
        }
    }
}

/// The combinations whose runs `events` say something of, as `line` names
/// them.
pub(super) fn combinations_of(line: &Line, events: &[Event]) -> BTreeSet<String> {
    let run = |event: &Event| match event {
        Event::RunClaimed(e) => Some(e.run_id.clone()),
        Event::RunFinished(e) => Some(e.run_id.clone()),
        Event::RunLost(e) => Some(e.run_id.clone()),
        _ => None,
    };
    let runs = events.iter().filter_map(run);
    let named = &line.doc.named;
    runs.filter_map(|id| named.runs.get(&id).map(|p| p.combination.clone()))
        .collect()
}
