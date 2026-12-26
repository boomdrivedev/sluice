//! What a decision changes, said as the events of the log: one event for each
//! thing that happened, all of one decision in one commit
//! (`each-thing-that-happens-on-a-branch-is-one-event@3c31686ac9bd`).

use std::collections::BTreeMap;

use sluice_events::{v8, Event};
use sluice_seams::{Enforced, Network, Outcome, SignedRun, Source, TaskResult};

use super::super::{wire, Change, Judged, RunRef, Turn, WhyDropped};
use crate::line::Line;
use crate::records::{
    CandidateState, CheckOutcome, Ended, FailedTask, LandingIntent, SystemRun, SETTINGS_CHECK,
};

/// The decision that `changes` are of.
#[derive(Clone, Copy)]
pub struct Decision<'a> {
    /// The turn that it was made in.
    pub turn: &'a Turn,
    /// The request, or the event, that it answers.
    pub cause: &'a str,
    /// The branch is on a remote, and not on this computer alone.
    pub has_remote: bool,
}

/// Each event of the decision that makes `changes` of `line`, in order.
pub fn events(line: &Line, decision: Decision<'_>, changes: &[Change]) -> Vec<Event> {
    let mut says = Says {
        line,
        decision,
        changes,
        runs: BTreeMap::new(),
        opened: BTreeMap::new(),
        ids: BTreeMap::new(),
        landing: line.doc.named.landing.clone(),
        term: decision.turn.term.unwrap_or_default(),
        events: Vec::new(),
    };
    for change in changes {
        says.change(change);
    }
    says.events
}

fn number(n: impl TryInto<i64>) -> i64 {
    n.try_into().unwrap_or(i64::MAX)
}

/// The events of one decision while they are said.
struct Says<'a> {
    line: &'a Line,
    decision: Decision<'a>,
    changes: &'a [Change],
    /// The runs that the decision plans, by their owner and place.
    runs: BTreeMap<RunRef, String>,
    /// How many of them each combination has so far.
    opened: BTreeMap<String, usize>,
    /// The submissions that it makes.
    ids: BTreeMap<u64, String>,
    /// The landing that is open.
    landing: Option<String>,
    /// The term that it is made in.
    term: u64,
    events: Vec<Event>,
}

/// `$name` with the fields that every event has, and these.
macro_rules! say {
    ($says:ident, $name:ident { $($field:ident $(: $value:expr)?),* $(,)? }) => {{
        let event = v8::$name {
            $($field $(: $value)?,)*
            at: $says.decision.turn.at.clone(),
            branch: $says.line.branch.clone(),
            branch_has_remote: $says.decision.has_remote,
            cause: $says.decision.cause.into(),
            event_id: $says.id("event"),
            host: $says.decision.turn.host.clone(),
            repository: $says.decision.turn.repository.clone(),
        };
        $says.events.push(Event::$name(event));
    }};
}

impl Says<'_> {
    /// An id that nothing else in the world has: the turn's own, with the
    /// place in its decision of the event that is said next.
    fn id(&self, of: &str) -> String {
        let place = self.events.len().to_be_bytes();
        wire::event_id(&[self.decision.turn.id.as_bytes(), of.as_bytes(), &place])
    }

    fn term(&self) -> i64 {
        number(self.term)
    }

    /// The id of the submission `n`; its number for one that no event names.
    fn submission(&self, n: u64) -> String {
        let made = self.ids.get(&n).cloned();
        let waits = || self.line.doc.named.waiting.get(&n).map(|w| w.id.clone());
        made.or_else(waits).unwrap_or_else(|| n.to_string())
    }

    fn run(&self, run: &RunRef) -> Option<String> {
        let planned = self.runs.get(run).cloned();
        planned.or_else(|| self.line.doc.named.run_id(run).map(str::to_string))
    }

    /// The claim of `run`, by its event and the copy that wrote it.
    fn claim(&self, run: &str) -> Option<&super::Claimed> {
        self.line.doc.named.runs.get(run)?.claim.as_ref()
    }

    fn change(&mut self, change: &Change) {
        match change {
            Change::Submitted(new) => {
                let id = new.id.clone();
                self.ids.insert(new.submission, id.clone());
                say!(
                    self,
                    WorkSubmitted {
                        submission_id: id,
                        source_branch: new.from.worktree.clone(),
                        pull_request: None,
                        head_revision: new.head.0.clone(),
                        title: new.subject.clone(),
                        submitted_by: new.from.agent.clone(),
                        lease: new.lease.map(number),
                        land_after_submission_ids: Vec::new(),
                        priority: 0,
                        merges_base_branch: None,
                        group_id: None,
                        group_size: 1,
                    }
                );
            }
            Change::WithdrawalAsked { submission, by } => {
                let submission_id = self.submission(*submission);
                say!(
                    self,
                    WithdrawalRequested {
                        submission_id,
                        requested_by: by.clone(),
                    }
                );
            }
            Change::Withdrawn { submission, by, .. } => {
                let submission_id = self.submission(*submission);
                let reason = match by == crate::records::RESUBMISSION {
                    true => v8::SubmissionWithdrawnReason::Replaced,
                    false => v8::SubmissionWithdrawnReason::Requested,
                };
                say!(
                    self,
                    SubmissionWithdrawn {
                        submission_id,
                        reason,
                        error_message: None,
                        lead_term: self.term(),
                    }
                );
            }
            Change::Conflicted {
                submission,
                paths,
                with,
            } => {
                let base = self.line.doc.base.clone();
                let submission_id = self.submission(*submission);
                let with = with.iter().map(|c| self.submission(c.id)).collect();
                say!(
                    self,
                    MergeConflictFound {
                        submission_id,
                        branch_revision: base.map(|b| b.0).unwrap_or_default(),
                        conflicting_paths: paths.iter().take(PATHS).cloned().collect(),
                        conflicting_path_count: number(paths.len()),
                        conflicting_submission_ids: with,
                        lead_term: self.term(),
                    }
                );
            }
            Change::Combined {
                combination,
                on,
                revision,
                submissions,
                ..
            } => {
                let submission_ids = submissions.iter().map(|n| self.submission(*n)).collect();
                say!(
                    self,
                    CombinationFormed {
                        combination_id: combination.clone(),
                        branch_revision: on.0.clone(),
                        combined_revision: revision.0.clone(),
                        submission_ids,
                        lead_term: self.term(),
                    }
                );
            }
            Change::TestBegan {
                combination,
                runs,
                taken,
                ..
            } => {
                for run in runs {
                    self.plan(combination, run);
                }
                if let Some(taken) = taken {
                    let run = RunRef {
                        owner: combination.clone(),
                        run: taken.run,
                    };
                    self.claimed(&run);
                }
            }
            Change::RunOpened { owner, opened } => self.plan(owner, opened),
            Change::RunClaimed { run, .. } => self.claimed(run),
            Change::RunEnded { run, ended, .. } => self.ended(run, ended),
            Change::Judged(judged) => self.judged(judged),
            Change::PassUnsigned {
                combination,
                failed,
            } => {
                let unsigned = failed.iter().map(|f| f.task.clone()).collect();
                let reason = v8::CombinationFailedReason::ChecksFailed;
                let most = self.line.doc.window;
                self.failed(combination, reason, Vec::new(), unsigned, true, most);
            }
            Change::Blamed {
                submission,
                combination,
            } => {
                let submission_id = self.submission(*submission);
                say!(
                    self,
                    SubmissionRejected {
                        submission_id,
                        combination_id: combination.clone(),
                        lead_term: self.term(),
                    }
                );
            }
            Change::LeadTaken { take, .. } => {
                self.term = *take;
                say!(
                    self,
                    LeadAcquired {
                        lead_term: number(*take),
                    }
                );
            }
            Change::LandingStarted(intent) => self.landing(intent),
            Change::LandingRefused { words } => {
                let Some(landing_id) = self.landing.clone() else {
                    return;
                };
                say!(
                    self,
                    LandingPushRejected {
                        landing_id,
                        error_message: words.clone(),
                        lead_term: self.term(),
                    }
                );
            }
            Change::Landed(_) => {
                let Some(landing_id) = self.landing.take() else {
                    return;
                };
                say!(
                    self,
                    LandingCompleted {
                        landing_id,
                        lead_term: self.term(),
                    }
                );
            }
            Change::LandingDropped(why) => self.cancelled(why),
            // What follows from the events, such as a combination that is
            // the queue's no more, is said by none; and each other change is
            // of a feature whose events come after these.
            _ => {}
        }
    }

    /// One more run of `combination`, among all that the decision plans.
    fn plan(&mut self, combination: &str, planned: &SystemRun) {
        let before = self.line.candidate(combination).map_or(0, |c| c.runs.len());
        let more: usize = self.changes.iter().map(|c| plans(c, combination)).sum();
        let so_far = self.opened.entry(combination.into()).or_default();
        let run = RunRef {
            owner: combination.into(),
            run: before + *so_far,
        };
        *so_far += 1;
        let run_id = self.id("run");
        let follows = planned.follows.and_then(|run| {
            self.run(&RunRef {
                owner: combination.into(),
                run,
            })
        });
        self.runs.insert(run, run_id.clone());
        say!(
            self,
            RunPlanned {
                run_id,
                combination_id: Some(combination.into()),
                check_request_id: None,
                planned_run_count: number(before + more),
                checks: planned.checks.clone(),
                platform: planned.system.clone(),
                ignore_cache: planned.no_replay,
                retry_of_run_id: follows,
                lead_term: self.term(),
            }
        );
    }

    fn claimed(&mut self, run: &RunRef) {
        let Some(run_id) = self.run(run) else {
            return;
        };
        say!(
            self,
            RunClaimed {
                run_id,
                pool: None,
                pool_job_number: None,
            }
        );
    }

    /// The end of `run`: a report where it gave one, and else a loss.
    fn ended(&mut self, run: &RunRef, ended: &Ended) {
        let Some(run_id) = self.run(run) else {
            return;
        };
        let Some(claim) = self.claim(&run_id).cloned() else {
            return;
        };
        let end = End::of(self.changes, run);
        let none = |o: &CheckOutcome| matches!(o, CheckOutcome::None { .. });
        let reported = end.reported || !ended.outcomes.values().all(none);
        if !reported {
            let own = claim.client == self.decision.turn.client;
            let why = ended.outcomes.values().find_map(|o| match o {
                CheckOutcome::None { why } => Some(why.clone()),
                _ => None,
            });
            say!(
                self,
                RunLost {
                    run_id,
                    claim_event_id: claim.event,
                    reason: end.lost,
                    error_message: end.words.or(why),
                    output_sha256: None,
                    pool_job_url: None,
                    lead_term: (!own).then(|| self.term()),
                }
            );
            return;
        }
        let mut signatures = Vec::new();
        for signed in &end.signed {
            for (key_id, signature) in &signed.signatures {
                signatures.push(self.id("event"));
                say!(
                    self,
                    RunResultSigned {
                        run_id: run_id.clone(),
                        signer: signed.signer.clone(),
                        payload_type: signed.payload_type.clone(),
                        payload: signed.payload.clone(),
                        key_id: key_id.clone(),
                        signature: signature.clone(),
                        bundle_sha256: None,
                        claim_event_id: Some(claim.event.clone()),
                    }
                );
            }
        }
        let results = results(ended, &end);
        let executor = end.executor;
        let kind = executor.map(|e| match e.kind.as_str() {
            "open" => "none".to_string(),
            kind => kind.to_string(),
        });
        let printed = end.printed;
        let system = self.line.candidate(&run.owner);
        let system = system.and_then(|c| c.runs.get(run.run)?.system.clone());
        say!(
            self,
            RunFinished {
                run_id,
                claim_event_id: claim.event,
                timed_out: ended.timed_out,
                platform: end.system.map(str::to_string).or(system),
                confinement: kind,
                isolated_from_agents: executor.is_some_and(|e| e.confined),
                cpu_limit: executor.and_then(|e| e.processors).map(number),
                memory_limit_bytes: executor.and_then(|e| e.memory).map(number),
                network_access: executor.and_then(|e| e.network).map(|n| {
                    match n {
                        Network::Denied => "denied",
                        Network::Localhost => "localhost",
                        Network::Allowed => "allowed",
                    }
                    .into()
                }),
                docker_access: executor.is_some_and(|e| e.docker),
                duration_ms: None,
                estimated_duration_ms: None,
                pool_job_url: None,
                output_sha256: printed.map(wire::output_digest),
                signature_event_ids: signatures,
                counts_toward_retry_limit: end.counts,
                file_host: printed.map(|_| self.decision.turn.host.clone()),
                check_result_count: number(results.len()),
                check_results: results,
            }
        );
    }

    fn judged(&mut self, judged: &Judged) {
        let Some(c) = self.line.candidate(&judged.combination) else {
            return;
        };
        let failed = || c.failed.iter().chain(&judged.failed);
        let of_settings = failed().any(|f| f.task == SETTINGS_CHECK);
        let unread = failed().all(|f| f.not_run.is_some());
        let blames = judged.result != CandidateState::NotPassed;
        let reason = match judged.result {
            // A pass follows from the ends of its runs.
            CandidateState::Passed | CandidateState::Formed | CandidateState::Testing => return,
            CandidateState::TimedOut => v8::CombinationFailedReason::TimedOut,
            _ if of_settings => v8::CombinationFailedReason::SettingsInvalid,
            _ if unread => v8::CombinationFailedReason::NoResult,
            _ => v8::CombinationFailedReason::ChecksFailed,
        };
        let mut checks: Vec<String> = Vec::new();
        for f in failed() {
            if !checks.contains(&f.task) {
                checks.push(f.task.clone());
            }
        }
        let most = judged.window;
        self.failed(
            &judged.combination,
            reason,
            checks,
            Vec::new(),
            blames,
            most,
        );
    }

    fn failed(
        &mut self,
        combination: &str,
        reason: v8::CombinationFailedReason,
        failed_checks: Vec<String>,
        unsigned_checks: Vec<String>,
        blames_submission: bool,
        most_at_once: usize,
    ) {
        say!(
            self,
            CombinationFailed {
                combination_id: combination.into(),
                reason,
                failed_checks,
                unsigned_checks,
                blames_submission,
                max_parallel_combinations: number(most_at_once),
                lead_term: self.term(),
            }
        );
    }

    fn landing(&mut self, intent: &LandingIntent) {
        let landing_id = self.id("landing");
        self.landing = Some(landing_id.clone());
        let tested = |c: &crate::records::LandingCommitRecord| {
            let mut all = self.line.doc.candidates.iter();
            all.find(|x| x.revision == c.tested).map(|x| x.id.clone())
        };
        let commits = intent
            .commits
            .iter()
            .map(|c| v8::LandingStartedCommitsItem {
                submission_id: self.submission(c.id),
                landed_revision: c.commit.0.clone(),
                combination_id: tested(c),
            });
        let commits = commits.collect();
        say!(
            self,
            LandingStarted {
                landing_id,
                from_revision: intent.from.0.clone(),
                to_revision: intent.to.0.clone(),
                commits,
                lead_term: self.term(),
            }
        );
    }

    fn cancelled(&mut self, why: &WhyDropped) {
        let Some(landing_id) = self.landing.take() else {
            return;
        };
        let expected = self.line.doc.landing.as_ref().map(|l| l.from.0.clone());
        let (reason, branch_revision) = match why {
            WhyDropped::Left => (v8::LandingCancelledReason::SubmissionLeft, expected),
            WhyDropped::Lost => (v8::LandingCancelledReason::CommitUnavailable, expected),
            WhyDropped::Moved { found } => (
                v8::LandingCancelledReason::BranchMoved,
                found.as_ref().map(|f| f.0.clone()),
            ),
        };
        say!(
            self,
            LandingCancelled {
                landing_id,
                reason,
                branch_revision,
                lead_term: self.term(),
            }
        );
    }
}

/// How many conflicting paths an event names; it counts them all.
const PATHS: usize = 50;

/// How many runs `change` plans of `combination`.
fn plans(change: &Change, combination: &str) -> usize {
    match change {
        Change::TestBegan {
            combination: of,
            runs,
            ..
        } if of == combination => runs.len(),
        Change::RunOpened { owner, .. } if owner == combination => 1,
        _ => 0,
    }
}

/// What the other changes of a decision say of a run that it ends.
struct End<'a> {
    /// The run gave a report.
    reported: bool,
    /// It counts toward the runs in a row that left a check with no result.
    counts: bool,
    /// Why it was lost, where it gave no report.
    lost: v8::RunLostReason,
    /// The words of what failed.
    words: Option<String>,
    results: Vec<&'a TaskResult>,
    executor: Option<&'a Enforced>,
    system: Option<&'a str>,
    signed: Vec<&'a SignedRun>,
    printed: Option<&'a super::super::Printed>,
    failed: &'a [FailedTask],
}

impl<'a> End<'a> {
    fn of(changes: &'a [Change], of: &RunRef) -> End<'a> {
        let mut end = End {
            reported: false,
            counts: false,
            lost: v8::RunLostReason::NotStarted,
            words: None,
            results: Vec::new(),
            executor: None,
            system: None,
            signed: Vec::new(),
            printed: None,
            failed: &[],
        };
        for change in changes {
            match change {
                Change::ResultRecorded {
                    owner,
                    result,
                    executor,
                    system,
                    ..
                } if *owner == of.owner => {
                    end.results.push(result);
                    end.executor = Some(executor);
                    end.system = system.as_deref();
                }
                Change::ResultSigned { run, signed } if run == of => end.signed.push(signed),
                Change::RunLost { run, counts, .. } if run == of => {
                    end.counts |= counts;
                    if *counts {
                        end.lost = v8::RunLostReason::ExecutorStopped;
                    }
                }
                Change::ClaimLapsed { run, .. } if run == of => {
                    end.lost = v8::RunLostReason::HostWentSilent;
                }
                Change::StartFailed { run, failed, .. } if run == of => {
                    end.words = Some(failed.words.clone());
                }
                Change::RunEnded {
                    run,
                    read,
                    page,
                    output,
                    failed,
                    ..
                } if run == of => {
                    end.reported = read.is_some() || page.is_some();
                    end.printed = output.as_ref();
                    end.failed = failed;
                }
                _ => {}
            }
        }
        end
    }
}

/// One record for each check of a run: what the gate reads of it, with what
/// was recorded under its key; then each other task that has a result.
fn results(ended: &Ended, end: &End<'_>) -> Vec<v8::RunFinishedCheckResultsItem> {
    use v8::RunFinishedCheckResultsItemOutcome as Said;
    use v8::RunFinishedCheckResultsItemOutcomeForGate as Gate;
    let item = |check: &str, read: Option<&CheckOutcome>| {
        let result = end.results.iter().find(|r| r.task == check);
        let failed = end.failed.iter().find(|f| f.task == check);
        let gave = result.map(|r| r.outcome);
        let (gate, reason, why) = match read {
            Some(CheckOutcome::Passed) => (Gate::Passed, None, None),
            Some(CheckOutcome::Failed) => (Gate::Failed, None, None),
            Some(CheckOutcome::Unproven) => (Gate::NoResult, Some("unverified_cache_entry"), None),
            Some(CheckOutcome::None { why }) => (Gate::NoResult, None, Some(why.clone())),
            None => match gave {
                Some(Outcome::Pass) => (Gate::Passed, None, None),
                Some(Outcome::Fail) => (Gate::Failed, None, None),
                None => (Gate::NoResult, None, None),
            },
        };
        let outcome = match (gave, &gate) {
            (Some(Outcome::Pass), _) | (None, Gate::Passed) => Said::Passed,
            (Some(Outcome::Fail), _) | (None, Gate::Failed) => Said::Failed,
            (None, Gate::NoResult) => Said::NoResult,
        };
        let words = failed.and_then(|f| f.unsigned.clone().or(f.not_run.clone()));
        v8::RunFinishedCheckResultsItem {
            check: check.into(),
            cache_key: result.map(|r| r.hash.clone()),
            outcome,
            outcome_for_gate: gate,
            not_counted_reason: reason.map(str::to_string),
            from_cache: result.is_some_and(|r| matches!(r.source, Source::Replayed { .. })),
            never_cached: ended.never_cached.iter().any(|c| c == check),
            failed_dependencies: failed.map(|f| f.failed_by.clone()).unwrap_or_default(),
            missing_input_file: None,
            error_message: why.or(words),
            duration_ms: result.and_then(|r| r.took_ms).map(number),
            attempt_count: result.and_then(|r| r.attempts).map(number),
            cpu_ms: result.and_then(|r| r.figures.cpu_ms).map(number),
            peak_memory_bytes: result.and_then(|r| r.figures.peak_memory).map(number),
            failed_tests: Vec::new(),
            quarantined_tests_passed: Vec::new(),
            quarantined_tests_failed: Vec::new(),
            test_report_sha256: None,
        }
    };
    let read = ended.outcomes.iter();
    let mut all: Vec<_> = read.map(|(c, o)| item(c, Some(o))).collect();
    let beside = end.results.iter();
    let beside = beside.filter(|r| !ended.outcomes.contains_key(&r.task));
    all.extend(beside.map(|r| item(&r.task, None)));
    all
}
