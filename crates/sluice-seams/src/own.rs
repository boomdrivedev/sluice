//! What one process knows of its own lead of a branch. No event says any of
//! it, and it ends with the process.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sluice_events::{v8, Event};

/// How often something went wrong in a row. No event says it, and what comes
/// after waits longer each time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tries {
    /// How many times.
    pub times: u32,
    /// When it was so first, and last.
    pub since: String,
    pub last: String,
}

impl Tries {
    /// It went wrong at `now`, once more after `before`.
    pub fn again(before: Option<Tries>, now: &str) -> Tries {
        let before = before.map(|b| (b.times, b.since));
        let (times, since) = before.unwrap_or_else(|| (0, now.into()));
        let last = now.into();
        Tries {
            times: times + 1,
            since,
            last,
        }
    }
}

/// The store refused an event of the lead.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreRefused {
    /// The store's words.
    pub words: String,
    /// Each time that it did.
    pub tries: Tries,
}

/// What a process knows of the pushes of the branch's open landing, in its own
/// term. No event says it: a push that another process began can change
/// nothing once the lead ref names a later term.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pushing {
    /// It did not read the branch since it took its term, so an earlier push
    /// can have landed.
    #[default]
    Unread,
    /// Its own push is on its way, from its ask to its end.
    Out,
    /// No push is on its way, and the branch does not hold the landing.
    Free,
}

/// What this process knows of its own lead of a branch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Own {
    /// The branch is on a remote, and not on this computer alone.
    pub on_remote: bool,
    /// The term that this process leads the branch in, from its own take of
    /// the lead; none where it took none. A computer that starts again takes
    /// a new one.
    pub term: Option<u64>,
    /// The branch's lead ref names that term, or the branch has no remote.
    /// Until then the lead decides nothing: a push of the lead before it can
    /// still move the branch.
    pub moved: bool,
    /// What it knows of the pushes of the open landing.
    pub push: Pushing,
    /// Its last pushes of landings, where none of them had an end that is
    /// known.
    pub unanswered: Option<Tries>,
    /// The store refused an event of the lead, each time that it tried since.
    pub refused: Option<StoreRefused>,
    /// The ids of the runs whose end the store refused: each ends with no
    /// result.
    pub ends_refused: BTreeSet<String>,
    /// The branch's own events that wait for their place in the store's order.
    pub waiting: Vec<Event>,
}

impl Own {
    /// The store refused `event`, which this process said of the branch, with
    /// `words` at `now`. A run's end is said again with no result, and the
    /// lead's decisions wait, longer each time. What was asked for is told to
    /// who asked, and nothing is kept of it here.
    pub fn refuses(&mut self, event: &Event, words: &str, now: &str) {
        match event {
            Event::RunFinished(v8::RunFinished { run_id, .. })
            | Event::RunResultSigned(v8::RunResultSigned { run_id, .. }) => {
                self.ends_refused.insert(run_id.clone());
            }
            event if is_leads(event) => {
                let before = self.refused.take().map(|refused| refused.tries);
                self.refused = Some(StoreRefused {
                    words: words.into(),
                    tries: Tries::again(before, now),
                });
            }
            _ => {}
        }
    }

    /// The store took `events`, which this process said of the branch.
    pub fn takes(&mut self, events: &[Event]) {
        if events.iter().any(is_leads) {
            self.refused = None;
        }
        events.iter().for_each(|event| self.says(event));
    }

    /// This process says `event` of the branch.
    pub fn says(&mut self, event: &Event) {
        match event {
            Event::LeadAcquired(e) => {
                self.term = u64::try_from(e.lead_term).ok();
                (self.moved, self.push) = (!self.on_remote, Pushing::Unread);
            }
            // Nothing of a landing that begins now was pushed.
            Event::LandingStarted(_) => self.push = Pushing::Free,
            _ => {}
        }
    }
}

/// Whether the lead alone says `event`: it names the lead's term.
fn is_leads(event: &Event) -> bool {
    event.args().get("lead_term").is_some()
}
