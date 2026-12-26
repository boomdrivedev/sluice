//! What made sluice write an event: the id of the request that asked for it,
//! or of the event that it follows. Where neither did, such as a host that
//! starts to lead or a change that is found at the remote, there is none, and
//! no id is made up.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sluice_events::{v8, Event};

use super::Named;

/// A thing of the log that later events follow.
#[derive(Clone, Copy, Debug)]
enum Thing<'a> {
    /// A submission, by its own event.
    Work(&'a str),
    /// The first request to take a submission out.
    Out(&'a str),
    /// The requests to change the order of a submission.
    Order(&'a str),
    Combination(&'a str),
    /// The ends of a combination's runs.
    Ends(&'a str),
    Run(&'a str),
    Landing(&'a str),
    Ask(&'a str),
    Call(&'a str),
    /// The person's word on a lost landing.
    Accept,
}

impl Thing<'_> {
    fn key(self) -> String {
        match self {
            Thing::Work(id) => format!("work {id}"),
            Thing::Out(id) => format!("out {id}"),
            Thing::Order(id) => format!("order {id}"),
            Thing::Combination(id) => format!("combination {id}"),
            Thing::Ends(id) => format!("ends {id}"),
            Thing::Run(id) => format!("run {id}"),
            Thing::Landing(id) => format!("landing {id}"),
            Thing::Ask(id) => format!("ask {id}"),
            Thing::Call(id) => format!("call {id}"),
            Thing::Accept => "accept".into(),
        }
    }
}

/// The last event of each thing that still waits. The requests to change an
/// order are answered one by one, so each of them is here.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Causes(BTreeMap<String, Vec<String>>);

impl Causes {
    /// Nothing is known yet.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn last(&self, thing: Thing<'_>) -> Option<String> {
        self.0.get(&thing.key())?.last().cloned()
    }

    fn is(&mut self, thing: Thing<'_>, event: &str) {
        self.0.insert(thing.key(), vec![event.into()]);
    }

    /// Takes in `event`, which counts. `combination` is that of the run that
    /// it names, where it names one.
    pub fn read(&mut self, event: &Event, combination: Option<&str>) {
        match event {
            Event::WorkSubmitted(e) => self.is(Thing::Work(&e.submission_id), &e.event_id),
            Event::WithdrawalRequested(e) => {
                let key = Thing::Out(&e.submission_id).key();
                self.0
                    .entry(key)
                    .or_insert_with(|| vec![e.event_id.clone()]);
            }
            Event::ReorderRequested(e) => {
                let key = Thing::Order(&e.submission_id).key();
                self.0.entry(key).or_default().push(e.event_id.clone());
            }
            Event::SubmissionReordered(v8::SubmissionReordered { submission_id, .. })
            | Event::ReorderRefused(v8::ReorderRefused { submission_id, .. }) => {
                let asked = self.0.get_mut(&Thing::Order(submission_id).key());
                if let Some(asked) = asked.filter(|asked| !asked.is_empty()) {
                    asked.remove(0);
                }
            }
            Event::CombinationFormed(e) => {
                self.is(Thing::Combination(&e.combination_id), &e.event_id);
            }
            Event::CombinationFailed(e) => {
                self.is(Thing::Combination(&e.combination_id), &e.event_id);
            }
            Event::RunPlanned(e) => self.is(Thing::Run(&e.run_id), &e.event_id),
            Event::RunClaimed(e) => self.is(Thing::Run(&e.run_id), &e.event_id),
            Event::RunFinished(v8::RunFinished {
                run_id, event_id, ..
            })
            | Event::RunLost(v8::RunLost {
                run_id, event_id, ..
            }) => {
                self.is(Thing::Run(run_id), event_id);
                if let Some(combination) = combination {
                    self.is(Thing::Ends(combination), event_id);
                }
            }
            Event::LandingStarted(e) => self.is(Thing::Landing(&e.landing_id), &e.event_id),
            Event::CheckRequested(e) => self.is(Thing::Ask(&e.check_request_id), &e.event_id),
            Event::ExternalCallStarted(e) => self.is(Thing::Call(&e.call_id), &e.event_id),
            Event::MissingLandingAcceptRequested(e) => self.is(Thing::Accept, &e.event_id),
            _ => {}
        }
    }

    /// What made sluice write `event`, a decision on a branch that `named`
    /// names the things of. `request` is what somebody asked for, by its id.
    pub fn of(&self, event: &Event, named: &Named, request: Option<&str>) -> Option<String> {
        let last = |thing| self.last(thing);
        match event {
            // What somebody asked for.
            Event::WorkSubmitted(_)
            | Event::SubmissionNumberingStarted(_)
            | Event::WithdrawalRequested(_)
            | Event::ReorderRequested(_)
            | Event::MissingLandingAcceptRequested(_)
            | Event::CheckRequested(_)
            | Event::BranchCreated(_)
            | Event::BranchArchived(_)
            | Event::BranchDeleted(_)
            | Event::ExternalCallStarted(_)
            | Event::AgentRunFinished(_) => request.map(str::to_string),
            Event::SubmissionWithdrawn(e) => {
                let waits = named.waiting.values().find(|w| w.id == e.submission_id);
                let newer = waits.and_then(|w| named.waiting.get(&w.replaced_by?));
                let newer = newer.and_then(|w| last(Thing::Work(&w.id)));
                match e.reason {
                    v8::SubmissionWithdrawnReason::Replaced => newer,
                    _ => {
                        let asked = last(Thing::Out(&e.submission_id));
                        asked.or_else(|| last(Thing::Work(&e.submission_id)))
                    }
                }
            }
            Event::SubmissionReordered(v8::SubmissionReordered { submission_id, .. })
            | Event::ReorderRefused(v8::ReorderRefused { submission_id, .. }) => {
                let asked = self.0.get(&Thing::Order(submission_id).key())?;
                asked.first().cloned()
            }
            Event::MergeConflictFound(e) => last(Thing::Work(&e.submission_id)),
            Event::CombinationFormed(e) => last(Thing::Work(e.submission_ids.last()?)),
            Event::RunPlanned(e) => {
                let retried = e.retry_of_run_id.as_deref();
                let of = e.combination_id.as_deref();
                let asked = e.check_request_id.as_deref();
                retried
                    .map(Thing::Run)
                    .or(of.map(Thing::Combination))
                    .or(asked.map(Thing::Ask))
                    .and_then(last)
            }
            Event::RunClaimed(e) => last(Thing::Run(&e.run_id)),
            Event::RunDeclined(e) => last(Thing::Run(&e.run_id)),
            Event::RunStarted(e) => last(Thing::Run(&e.run_id)),
            Event::RunResultSigned(e) => last(Thing::Run(&e.run_id)),
            Event::CheckResultsRecorded(e) => last(Thing::Run(&e.run_id)),
            Event::RunFinished(e) => last(Thing::Run(&e.run_id)),
            Event::RunLost(e) => last(Thing::Run(&e.run_id)),
            Event::ChecksSkipped(e) => last(Thing::Run(&e.run_id)),
            Event::RequiredChecksRemoved(e) => last(Thing::Combination(&e.combination_id)),
            Event::SettingsErrorFound(e) => last(Thing::Combination(&e.combination_id)),
            Event::CombinationFailed(e) => {
                let ends = last(Thing::Ends(&e.combination_id));
                ends.or_else(|| last(Thing::Combination(&e.combination_id)))
            }
            Event::SubmissionRejected(e) => last(Thing::Combination(&e.combination_id)),
            Event::CombinationDiscarded(e) => last(Thing::Combination(&e.combination_id)),
            // The work that is held for it came with the newest of these.
            Event::BranchProblemFound(e) => {
                let mut held = e.waiting_submission_ids.iter().rev();
                held.find_map(|id| last(Thing::Work(id)))
            }
            Event::LandingStarted(e) => {
                let last_one = e.commits.last()?;
                match &last_one.combination_id {
                    Some(combination) => last(Thing::Ends(combination)),
                    None => last(Thing::Work(&last_one.submission_id)),
                }
            }
            Event::LandingPushRejected(e) => last(Thing::Landing(&e.landing_id)),
            Event::LandingCompleted(e) => last(Thing::Landing(&e.landing_id)),
            Event::BranchGatesChanged(_) => last(Thing::Landing(named.landing.as_ref()?)),
            Event::LandingCancelled(e) => last(Thing::Landing(&e.landing_id)),
            Event::CheckRequestDelayed(e) => last(Thing::Ask(&e.check_request_id)),
            Event::ExternalCallFinished(e) => last(Thing::Call(&e.call_id)),
            Event::MissingLandingAccepted(_) => last(Thing::Accept),
            _ => None,
        }
    }

    /// Forgets each thing that `stands` does not know, by its id.
    pub fn keep(&mut self, stands: impl Fn(&str) -> bool) {
        let known = |key: &String| key.split_once(' ').is_none_or(|(_, id)| stands(id));
        self.0
            .retain(|key, events| !events.is_empty() && known(key));
    }
}
