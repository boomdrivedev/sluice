//! What one process knows of its own lead of a branch. No event says any of
//! it, and it ends with the process.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sluice_events::Event;

use crate::Rev;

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

/// The store refused an event, and what says it waits, longer each time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreRefused {
    /// The event's name, with no version.
    pub event: String,
    /// What it is of, in words that are the same when it is said again: an id
    /// that the event itself gives is new each time.
    pub of: Vec<String>,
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

/// What the lead read of a branch's list of checks after a merge. A reading
/// of the same commit and list gives the same again, so it is kept in memory
/// alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListRead {
    /// The merged commit whose tasks were read.
    pub merged: Rev,
    /// The names of the list, in its order.
    pub list: Vec<String>,
    /// When it was read.
    pub at: String,
    /// Each name with nothing to run there, with the tasks that the runner
    /// keeps out of its CI mode, empty where no task has the name; `None`
    /// where the runner could not list the tasks.
    pub nothing: Option<BTreeMap<String, Vec<String>>>,
}

impl ListRead {
    /// Whether no name of the list has a task to run there.
    pub fn has_no_check(&self) -> bool {
        let nothing = self.nothing.as_ref();
        nothing.is_some_and(|names| self.list.iter().all(|name| names.contains_key(name)))
    }
}

/// Another host leads the branch, and the policy does not accept it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unfit {
    /// The term that it leads in.
    pub term: u64,
    /// When this computer first saw that, since its own connect.
    pub since: Duration,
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
    /// The events that the store refused, each of which waits.
    pub refused: Vec<StoreRefused>,
    /// The ids of the runs whose end the store refused: each ends with no
    /// result.
    pub ends_refused: BTreeSet<String>,
    /// The open runs that no live executor may take, as the lead last looked:
    /// each by the combination or the ask that has it, and its place there.
    pub unplaceable: BTreeSet<(String, usize)>,
    /// The pools that take none of an open run, since it holds a check that
    /// makes files and the policy that the pool's workflow runs from names no
    /// push, each by the run and the pool, with why, as the lead last looked.
    pub unpushing: BTreeMap<(String, usize, String), String>,
    /// The keys of the outcomes whose push to a session its carrier refused:
    /// each waits in its inbox, and is pushed no more.
    pub unhanded: BTreeSet<String>,
    /// The submissions that git could not merge at all, each with when it was
    /// last tried: they wait outside the queue, and hold nobody else.
    pub unmerged: BTreeMap<u64, String>,
    /// The combinations that git failed to merge with the work landed beside
    /// them, each with since when.
    pub uncarried: BTreeMap<String, String>,
    /// What the lead last read of the branch's list of checks after a merge,
    /// for its newest merged commit.
    pub list_read: Option<ListRead>,
    /// The merged commit where the branch's list has yet to be asked for by
    /// another host that leads the branch, as this one last looked in a round.
    pub list_left_to_lead: Option<Rev>,
    /// The policy does not let the lead lead, though it is connected.
    pub unfit: Option<Unfit>,
    /// The branch's own events that wait for their place in the store's order.
    pub waiting: Vec<Event>,
}

impl Own {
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
