//! What the store refused of this computer's events. Each waits by itself,
//! longer each time, and all else of the branch goes on.
//!
//! What a decision makes has a new id each time that it is decided, so an
//! event is known again by what it is of: a combination by its submissions,
//! and a run by its combination and its place among the runs.

use std::collections::BTreeSet;

use sluice_events::Event;
use sluice_seams::{Own, StoreRefused, Tries};

use super::still_waits;
use crate::line::Line;
use crate::machine::RunRef;

/// The branch as it was before a decision and as that leaves it, by which the
/// ids of the decision's events are read.
#[derive(Clone, Copy)]
pub struct Around<'l> {
    /// Before it.
    pub before: &'l Line,
    /// After it.
    pub after: &'l Line,
    /// Its events, of which a later one can end what an earlier one formed.
    pub said: &'l [Event],
}

impl Around<'_> {
    /// The combination or the ask `id`, by what it is of.
    fn owner(&self, id: &str) -> String {
        let named = |line: &Line| owner_in(line, id);
        let formed = || {
            self.said.iter().find_map(|event| match event {
                Event::CombinationFormed(e) if e.combination_id == id => {
                    Some(e.submission_ids.join(" "))
                }
                _ => None,
            })
        };
        let found = named(self.before).or_else(|| named(self.after));
        found.or_else(formed).unwrap_or_else(|| id.into())
    }

    /// The run `id`, by what it is of.
    fn run(&self, id: &str) -> String {
        let planned = |line: &Line| {
            let run = line.doc.named.runs.get(id)?;
            Some((run.combination.clone(), run.run))
        };
        match planned(self.after).or_else(|| planned(self.before)) {
            Some((of, run)) => format!("run {run} of {}", self.owner(&of)),
            None => id.into(),
        }
    }

    /// Whether `refused` is `event`, said again. One of several submissions
    /// is the same with more of them.
    pub fn is(&self, refused: &StoreRefused, event: &Event) -> bool {
        if refused.event != plain(event) {
            return false;
        }
        let of = self.things(event);
        refused.of.iter().all(|thing| of.contains(thing))
    }

    /// What `event` is of.
    fn things(&self, event: &Event) -> Vec<String> {
        match event {
            // A take of the base has a new id each time.
            Event::WorkSubmitted(e) => {
                let take = e.merges_base_branch.iter().chain([&e.head_revision]);
                take.cloned().collect()
            }
            Event::CombinationFormed(e) => e.submission_ids.clone(),
            // Its run is no run of the branch before it.
            Event::RunPlanned(e) => {
                let of = e.combination_id.iter().chain(&e.check_request_id);
                of.map(|id| self.owner(id)).collect()
            }
            Event::LandingStarted(e) => {
                let commits = e.commits.iter();
                commits.map(|c| c.submission_id.clone()).collect()
            }
            Event::ExternalCallStarted(e) => vec![format!("{:?} {}", e.call_type, e.target)],
            Event::ExternalCallFinished(e) => vec![e.call_id.clone()],
            Event::BranchProblemFound(e) => e.check.iter().cloned().collect(),
            event => {
                let args = event.args();
                let id = |field: &str| args.get(field).and_then(|id| id.as_str());
                let plain = ["submission_id", "landing_id", "problem_id"];
                let mut of: Vec<String> =
                    plain.iter().filter_map(|f| id(f)).map(Into::into).collect();
                let owners = ["combination_id", "check_request_id"];
                of.extend(owners.iter().filter_map(|f| id(f)).map(|id| self.owner(id)));
                of.extend(id("run_id").map(|id| self.run(id)));
                of
            }
        }
    }
}

/// The combination or the ask `id` of `line`, by what it is of: an ask keeps
/// its id.
fn owner_in(line: &Line, id: &str) -> Option<String> {
    let c = line.candidate(id)?;
    let names = c
        .submissions
        .iter()
        .map(|n| match line.doc.named.waiting.get(n) {
            Some(waiting) => waiting.id.clone(),
            None => n.to_string(),
        });
    Some(names.collect::<Vec<_>>().join(" "))
}

/// The name of `event` with no version.
fn plain(event: &Event) -> &'static str {
    let name = event.name();
    name.split_once('.').map_or(name, |(_, name)| name)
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

/// The store refused `event`, which this process said of the branch, with
/// `words` at `now`. A run's end is said again with no result. Any other
/// waits, longer each time, and what does not rest on it goes on.
pub fn refuse(own: &mut Own, around: Around<'_>, event: &Event, words: &str, now: &str) {
    let end = match event {
        Event::RunFinished(e) => Some(&e.run_id),
        Event::RunResultSigned(e) => Some(&e.run_id),
        Event::CheckResultsRecorded(e) => Some(&e.run_id),
        Event::RunLost(e) => Some(&e.run_id),
        _ => None,
    };
    // One with no result that is refused too waits as any other.
    if end.is_some_and(|run| own.ends_refused.insert(run.clone())) {
        return;
    }
    let mut refused = own.refused.iter();
    let before = refused.position(|refused| around.is(refused, event));
    let before = before.map(|at| own.refused.remove(at).tries);
    own.refused.push(StoreRefused {
        event: plain(event).into(),
        of: around.things(event),
        words: words.into(),
        tries: Tries::again(before, now),
    });
}

/// The store took `events`, so none of them is refused any more.
pub fn take(own: &mut Own, around: Around<'_>, events: &[Event]) {
    let taken = |refused: &StoreRefused| events.iter().any(|event| around.is(refused, event));
    own.refused.retain(|refused| !taken(refused));
}

/// The events of this computer that the store refused and that still wait at
/// `now`.
pub fn refused_now<'l>(line: &'l Line, now: &str) -> impl Iterator<Item = &'l StoreRefused> {
    let refused = line.own.refused.iter();
    let now = now.to_string();
    refused.filter(move |refused| still_waits(&refused.tries, 0, &now))
}

/// Whether the store refused this computer's claim of `run`, and that waits at
/// `now`.
pub fn claim_waits(line: &Line, run: &RunRef, now: &str) -> bool {
    let of = owner_in(line, &run.owner).unwrap_or_else(|| run.owner.clone());
    let run = format!("run {} of {of}", run.run);
    refused_now(line, now).any(|refused| refused.event == "RunClaimed" && refused.of.contains(&run))
}

/// The submissions that nothing is formed of at `now`: the lead is to take
/// them out, or the store refused what it said of them. Of a combination that
/// is its last one alone, so that those ahead of it go on.
pub fn withheld(line: &Line, now: &str) -> BTreeSet<u64> {
    let named = &line.doc.named;
    let mut all: BTreeSet<u64> = named.owed().into_iter().collect();
    for refused in refused_now(line, now) {
        let of = match refused.event.as_str() {
            "CombinationFormed" => refused.of.last(),
            "MergeConflictFound" | "SubmissionAlreadyLanded" | "SubmissionRejected" => {
                refused.of.first()
            }
            _ => None,
        };
        all.extend(of.and_then(|id| named.number(id)));
    }
    all
}

/// What a host says for itself, whoever leads the branch.
const OF_A_HOST: [&str; 9] = [
    "CheckResultsRecorded",
    "LeadAcquired",
    "RunClaimed",
    "RunDeclined",
    "RunFinished",
    "RunLost",
    "RunResultSigned",
    "RunStarted",
    "WorkSubmitted",
];

/// What other computers said since can be what the store refused here, and
/// is then refused no more.
pub fn forget_moot(line: &mut Line) {
    let mut refused = std::mem::take(&mut line.own.refused);
    refused.retain(|refused| !is_moot(line, refused));
    line.own.refused = refused;
}

/// Whether nobody says `refused` again, by what the events of every computer
/// made of the branch: another host leads, or what it is of went on or is
/// gone.
fn is_moot(line: &Line, refused: &StoreRefused) -> bool {
    let named = &line.doc.named;
    let lead = named.lead.as_ref().map(|lead| lead.term);
    let event = refused.event.as_str();
    if !OF_A_HOST.contains(&event) && lead != line.own.term {
        return true;
    }
    let of = &refused.of;
    // The submissions that a combination is of.
    let left = |of: &String| of.split(' ').any(|id| named.number(id).is_none());
    let run_gone = |of: &String| match of.split_once(" of ") {
        Some((_, of)) => line.doc.asked.iter().all(|a| a.id != of) && left(&of.to_string()),
        None => !named.runs.contains_key(of),
    };
    match event {
        "CombinationFormed" => {
            let numbers: Option<Vec<u64>> = of.iter().map(|id| named.number(id)).collect();
            let formed = |numbers: Vec<u64>| {
                let mut all = line.doc.candidates.iter();
                all.any(|c| Some(&c.on) == line.doc.base.as_ref() && c.submissions == numbers)
            };
            numbers.is_none_or(formed)
        }
        "LandingStarted"
        | "MergeConflictFound"
        | "SubmissionAlreadyLanded"
        | "SubmissionReordered"
        | "SubmissionWithdrawn" => of.iter().any(left),
        "SubmissionRejected" => of.first().is_some_and(left),
        "LandingCancelled" | "LandingCompleted" | "LandingPushRejected" => {
            named.landing.as_ref() != of.first()
        }
        // Refused with the event that formed it, it is of no combination yet.
        "CombinationDiscarded" | "CombinationFailed" => of.iter().any(left),
        "RunClaimed" => {
            let mut claimed = named.runs.values().filter(|run| run.claim.is_some());
            let name = |run: &super::Planned| {
                let owner = owner_in(line, &run.combination);
                let owner = owner.unwrap_or_else(|| run.combination.clone());
                format!("run {} of {owner}", run.run)
            };
            of.iter().any(run_gone) || claimed.any(|run| of.contains(&name(run)))
        }
        "RunDeclined" | "RunFinished" | "RunLost" | "RunStarted" => of.iter().any(run_gone),
        _ => false,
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

    fn call(target: &str) -> Event {
        Event::ExternalCallStarted(v8::ExternalCallStarted {
            at: AT.into(),
            branch: "main".into(),
            branch_has_remote: true,
            call_id: "call".into(),
            call_type: v8::ExternalCallStartedCallType::PushRef,
            cause: None,
            event_id: "e".into(),
            from_revision: None,
            host: "one".into(),
            lead_term: 1,
            moved_to_ref: None,
            repository: "o/r".into(),
            run_id: None,
            target: target.into(),
            to_revision: None,
        })
    }

    /// A refused event waits longer each time, whatever else of its kind the
    /// store takes, until it is taken itself.
    #[test]
    fn a_refused_event_waits_until_it_is_taken_itself() {
        let line = Line::load("main", Default::default()).unwrap();
        let around = Around {
            before: &line,
            after: &line,
            said: &[],
        };
        let mut own = Own::default();
        refuse(&mut own, around, &call("a"), "too large", AT);
        take(
            &mut own,
            around,
            &[call("b"), lost("2", v8::RunLostReason::NotStarted)],
        );
        refuse(
            &mut own,
            around,
            &call("a"),
            "too large",
            "2026-12-26T12:00:05Z",
        );
        let [refused] = &own.refused[..] else {
            panic!("{own:?}");
        };
        assert_eq!((refused.tries.times, refused.tries.since.as_str()), (2, AT));
        assert_eq!(refused.event, "ExternalCallStarted");
        take(&mut own, around, &[call("a")]);
        assert!(own.refused.is_empty());
    }

    /// A run's end that is refused is said again with no result, and where
    /// that is refused too, it waits as any other event.
    #[test]
    fn a_refused_loss_is_said_again_in_fewer_words() {
        let line = Line::load("main", Default::default()).unwrap();
        let around = Around {
            before: &line,
            after: &line,
            said: &[],
        };
        let mut own = Own::default();
        let not_started = lost("1", v8::RunLostReason::NotStarted);
        refuse(&mut own, around, &not_started, "no", AT);
        assert!(own.ends_refused.contains("1") && own.refused.is_empty());
        let again = lost("1", v8::RunLostReason::ResultRefused);
        refuse(&mut own, around, &again, "no", AT);
        assert_eq!(own.refused[0].event, "RunLost");
    }
}
