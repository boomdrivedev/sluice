//! What one process knows of its own lead of a branch. No event says any of
//! it, and it ends with the process.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sluice_events::Event;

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
    /// What it is of: the submissions, the combination or the run that it
    /// names.
    pub of: Vec<String>,
    /// The store's words.
    pub words: String,
    /// Each time that it did.
    pub tries: Tries,
}

impl StoreRefused {
    /// `event` is the one that was refused, said again, of more submissions
    /// perhaps.
    pub fn is(&self, event: &Event) -> bool {
        let of = things(event);
        self.event == plain(event) && self.of.iter().all(|id| of.contains(id))
    }

    /// `event` ends what the refused one is of, so nobody says that again.
    fn ends_by(&self, event: &Event) -> bool {
        let ends = matches!(
            event,
            Event::SubmissionWithdrawn(_)
                | Event::SubmissionRejected(_)
                | Event::SubmissionAlreadyLanded(_)
                | Event::MergeConflictFound(_)
                | Event::CombinationDiscarded(_)
                | Event::CombinationFailed(_)
                | Event::RunLost(_)
                | Event::RunFinished(_)
                | Event::BranchArchived(_)
                | Event::BranchDeleted(_)
        );
        let ended = things(event);
        ends && (ended.is_empty() || self.of.iter().any(|id| ended.contains(id)))
    }
}

/// The name of `event` with no version.
fn plain(event: &Event) -> &'static str {
    let name = event.name();
    name.split_once('.').map_or(name, |(_, name)| name)
}

/// What `event` is of, by the ids that the same event has when it is said
/// again. An id that the event itself gives is new each time.
fn things(event: &Event) -> Vec<String> {
    match event {
        Event::CombinationFormed(e) => e.submission_ids.clone(),
        Event::RunPlanned(e) => {
            let of = e.combination_id.iter().chain(&e.check_request_id);
            of.cloned().collect()
        }
        Event::LandingStarted(e) => {
            let commits = e.commits.iter();
            commits.map(|c| c.submission_id.clone()).collect()
        }
        Event::BranchProblemFound(e) => e.check.iter().cloned().collect(),
        event => {
            let args = event.args();
            let named = [
                "submission_id",
                "combination_id",
                "run_id",
                "landing_id",
                "check_request_id",
                "problem_id",
            ];
            let named = named.iter().filter_map(|field| args.get(field)?.as_str());
            named.map(str::to_string).collect()
        }
    }
}

/// Somebody asked for `event`, and is told that the store refused it.
pub fn is_asked(event: &Event) -> bool {
    match event {
        Event::WorkSubmitted(e) => e.merges_base_branch.is_none(),
        event => matches!(
            event,
            Event::WithdrawalRequested(_)
                | Event::ReorderRequested(_)
                | Event::MissingLandingAcceptRequested(_)
                | Event::CheckRequested(_)
                | Event::AgentRunFinished(_)
        ),
    }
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
    /// The events that the store refused, each of which waits.
    pub refused: Vec<StoreRefused>,
    /// The ids of the runs whose end the store refused: each ends with no
    /// result.
    pub ends_refused: BTreeSet<String>,
    /// The branch's own events that wait for their place in the store's order.
    pub waiting: Vec<Event>,
}

impl Own {
    /// The store refused `event`, which this process said of the branch, with
    /// `words` at `now`. A run's end is said again with no result. Any other
    /// waits, longer each time, and what does not rest on it goes on.
    pub fn refuses(&mut self, event: &Event, words: &str, now: &str) {
        let end = match event {
            Event::RunFinished(e) => Some(&e.run_id),
            Event::RunResultSigned(e) => Some(&e.run_id),
            Event::CheckResultsRecorded(e) => Some(&e.run_id),
            Event::RunLost(e) => Some(&e.run_id),
            _ => None,
        };
        // One with no result that is refused too waits as any other.
        if end.is_some_and(|run| self.ends_refused.insert(run.clone())) {
            return;
        }
        let before = self.refused.iter().position(|refused| refused.is(event));
        let before = before.map(|at| self.refused.remove(at).tries);
        self.refused.push(StoreRefused {
            event: plain(event).into(),
            of: things(event),
            words: words.into(),
            tries: Tries::again(before, now),
        });
    }

    /// The store took `events`, which this process said of the branch.
    pub fn takes(&mut self, events: &[Event]) {
        let over = |refused: &StoreRefused| {
            let mut events = events.iter();
            events.any(|event| refused.is(event) || refused.ends_by(event))
        };
        self.refused.retain(|refused| !over(refused));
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

#[cfg(test)]
mod tests {
    use sluice_events::v8;

    use super::*;

    const AT: &str = "2026-12-26T12:00:00Z";

    fn lost(run: &str, reason: v8::RunLostReason) -> Event {
        Event::RunLost(v8::RunLost {
            at: AT.into(),
            branch: "main".into(),
            branch_has_remote: true,
            cause: None,
            claim_event_id: "c".into(),
            error_message: None,
            event_id: "e".into(),
            failed_step: None,
            file_host: None,
            host: "one".into(),
            lead_term: None,
            output_sha256: None,
            pool_job_url: None,
            reason,
            repository: "o/r".into(),
            run_id: run.into(),
            settings_refused: false,
        })
    }

    fn claimed(run: &str) -> Event {
        Event::RunClaimed(v8::RunClaimed {
            at: AT.into(),
            branch: "main".into(),
            branch_has_remote: true,
            cause: None,
            event_id: "e".into(),
            host: "one".into(),
            pool: None,
            pool_job_number: None,
            repository: "o/r".into(),
            run_id: run.into(),
            runs_every_check: false,
        })
    }

    /// A refused event waits longer each time, whatever else the store takes,
    /// until it is taken or what it is of ends.
    #[test]
    fn a_refused_event_waits_until_it_is_taken_itself() {
        let mut own = Own::default();
        own.refuses(&claimed("1"), "too large", AT);
        own.takes(&[lost("2", v8::RunLostReason::NotStarted), claimed("2")]);
        own.refuses(&claimed("1"), "too large", "2026-12-26T12:00:05Z");
        let [refused] = &own.refused[..] else {
            panic!("{own:?}");
        };
        assert_eq!(
            (refused.event.as_str(), refused.tries.times),
            ("RunClaimed", 2)
        );
        assert_eq!(refused.tries.since, AT);
        let mut ended = own.clone();
        ended.takes(&[lost("1", v8::RunLostReason::HostWentSilent)]);
        own.takes(&[claimed("1")]);
        assert!(own.refused.is_empty() && ended.refused.is_empty());
    }

    /// A run's end that is refused is said again with no result, and where
    /// that is refused too, it waits as any other event.
    #[test]
    fn a_refused_loss_is_said_again_in_fewer_words() {
        let mut own = Own::default();
        own.refuses(&lost("1", v8::RunLostReason::NotStarted), "no", AT);
        assert!(own.ends_refused.contains("1") && own.refused.is_empty());
        own.refuses(&lost("1", v8::RunLostReason::ResultRefused), "no", AT);
        assert_eq!(own.refused[0].event, "RunLost");
    }
}
