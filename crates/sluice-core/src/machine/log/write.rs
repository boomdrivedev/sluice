//! What a decision changes, said as the events of the log: one event for each
//! thing that happened, all of one decision in one commit
//! (`each-thing-that-happens-on-a-branch-is-one-event@3c31686ac9bd`).

use std::collections::{BTreeMap, BTreeSet};

use super::super::checks::{PUSH_FAILED, RESULT_REFUSED, UNCOUNTED};
use super::super::report::says_refused;
use super::super::{
    wire, Change, Discard, GateOf, GatesChanged, Judged, Refusal, RunRead, RunRef, Turn, WhyDropped,
};
use super::calls::Call;
use super::results::proof_of;
use super::Problem;
use crate::line::{Line, RunOwner};
use crate::policy::Promotion;
use crate::records::{
    Candidate, CandidateState, CheckOutcome, Ended, FailedTask, LandingIntent, RecordedTests,
    SystemRun, GROUP_BROKEN, NOT_NEEDED, NO_SUCH_ORDER, RESUBMISSION, SETTINGS_CHECK,
};
use crate::told::{Words, MOST};
use sluice_events::{v8, Event};
use sluice_seams::{
    ActKind, ActResult, Enforced, NotRun, Outcome, Rev, SignedRun, Source, StartFailed, TaskResult,
};

/// The decision that `changes` are of.
#[derive(Clone, Copy)]
pub struct Decision<'a> {
    /// The turn that it was made in.
    pub turn: &'a Turn,
    /// The id of the request that it answers, where somebody asked.
    pub cause: Option<&'a str>,
    /// The branch is on a remote, and not on this computer alone.
    pub has_remote: bool,
    /// The id of a submission by its number, one that waits no more with
    /// them.
    pub id_of: &'a dyn Fn(u64) -> Option<String>,
}

/// Each event of the decision that makes `changes` of `line`, in order.
/// Refused where a change is of a submission that no event names: it would
/// happen here with nothing that says so.
pub fn events(
    line: &Line,
    decision: Decision<'_>,
    changes: &[Change],
) -> Result<Vec<Event>, Refusal> {
    let mut says = Says {
        line,
        decision,
        changes,
        given_up: BTreeSet::new(),
        runs: BTreeMap::new(),
        opened: BTreeMap::new(),
        ids: BTreeMap::new(),
        landing: line.doc.named.landing.clone(),
        problems: line.doc.named.problems.clone(),
        skips: changes
            .iter()
            .any(|c| matches!(c, Change::ChecksSkipped { .. })),
        term: line.own.term.unwrap_or_default(),
        unnamed: None,
        events: Vec::new(),
    };
    for change in changes {
        says.change(change);
    }
    let mut causes = line.doc.named.causes.clone();
    let mut combinations = BTreeMap::new();
    for event in &mut says.events {
        let cause = causes.of(event, &line.doc.named, decision.cause);
        names_cause(event, cause);
        let (run, of) = match &*event {
            Event::RunPlanned(e) => (&e.run_id, e.combination_id.clone()),
            Event::RunFinished(e) => (&e.run_id, None),
            Event::RunLost(e) => (&e.run_id, None),
            _ => {
                causes.read(event, None);
                continue;
            }
        };
        let of = of.or_else(|| combinations.get(run).cloned());
        let of = of.or_else(|| Some(line.doc.named.runs.get(run)?.combination.clone()));
        if let Some(of) = &of {
            combinations.insert(run.clone(), of.clone());
        }
        causes.read(event, of.as_deref());
    }
    match says.unnamed {
        Some(number) => Err(Refusal::Unnamed(number)),
        None => Ok(says.events),
    }
}

/// `event` names `because` as what made sluice write it.
fn names_cause(event: &mut Event, because: Option<String>) {
    macro_rules! each {
        ($($name:ident),*) => {
            match event {
                $(Event::$name(v8::$name { cause, .. }) => *cause = because,)*
                _ => {}
            }
        };
    }
    each!(
        WorkSubmitted,
        WithdrawalRequested,
        SubmissionWithdrawn,
        MergeConflictFound,
        CombinationFormed,
        RunPlanned,
        RunClaimed,
        RunResultSigned,
        RunFinished,
        CheckResultsRecorded,
        RunLost,
        CombinationFailed,
        SubmissionRejected,
        LeadAcquired,
        SubmissionNumberingStarted,
        BranchGatesChanged,
        LandingStarted,
        LandingPushRejected,
        LandingCompleted,
        LandingCancelled,
        ReorderRequested,
        ReorderRefused,
        SubmissionReordered,
        SubmissionAlreadyLanded,
        CombinationDiscarded,
        RequiredChecksRemoved,
        SettingsErrorFound,
        ChecksSkipped,
        RunDeclined,
        RunStarted,
        CheckRequested,
        CheckRequestDelayed,
        BranchProblemFound,
        BranchProblemFixed,
        BranchMoved,
        LandingMissing,
        MissingLandingRestored,
        MissingLandingAcceptRequested,
        MissingLandingAccepted,
        BranchCreated,
        BranchArchived,
        BranchDeleted,
        ExternalCallStarted,
        ExternalCallFinished
    )
}

pub(super) fn number(n: impl TryInto<i64>) -> i64 {
    n.try_into().unwrap_or(MOST).min(MOST)
}

/// The events of one decision while they are said.
struct Says<'a> {
    line: &'a Line,
    decision: Decision<'a>,
    changes: &'a [Change],
    /// The combinations that it said are given up.
    given_up: BTreeSet<String>,
    /// The runs that the decision plans, by their owner and place.
    runs: BTreeMap<RunRef, String>,
    /// How many of them each combination has so far.
    opened: BTreeMap<String, usize>,
    /// The submissions that it makes.
    ids: BTreeMap<u64, String>,
    /// The landing that is open.
    landing: Option<String>,
    /// The problems of the branch that stand.
    problems: Vec<Problem>,
    /// A submission that a change is of and that no event names.
    unnamed: Option<u64>,
    /// The decision has checks of a run pass with nothing run, so a run that
    /// it opens is that part of the run, and none that is planned.
    skips: bool,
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
            cause: None,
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

    /// Whether `submission` was sent back before this decision. Whoever reads
    /// the withdrawal request or the newer work takes it out: nothing answers
    /// for it.
    fn was_sent_back(&self, submission: u64) -> bool {
        let s = self.line.subs.get(&submission);
        s.is_some_and(|s| s.state.is_sent_back())
    }

    /// The id of the submission `n`. None for one that no event names, and then
    /// no event is made of it.
    fn submission(&self, n: u64) -> Option<String> {
        let made = self.ids.get(&n).cloned();
        let waits = || self.line.doc.named.waiting.get(&n).map(|w| w.id.clone());
        let left = || (self.decision.id_of)(n);
        made.or_else(waits).or_else(left)
    }

    /// The id of the submission `n`, of which a change is to be said.
    fn names(&mut self, n: u64) -> Option<String> {
        let id = self.submission(n);
        if id.is_none() {
            self.unnamed.get_or_insert(n);
        }
        id
    }

    fn gates(&mut self, changed: &GatesChanged) {
        let gate = |g: &GateOf| v8::BranchGatesChangedGatesItem {
            approval_count: number(g.approvals as u64),
            approvers: g.approvers.clone(),
            branch_pattern: g.pattern.clone(),
            promotion_policy: match g.policy {
                Promotion::Auto => v8::BranchGatesChangedGatesItemPromotionPolicy::Auto,
                Promotion::Manual => v8::BranchGatesChangedGatesItemPromotionPolicy::Manual,
            },
            required_checks: g.checks.clone(),
        };
        let platform = |(pattern, check, platform): &(String, String, String)| {
            v8::BranchGatesChangedCheckPlatformsItem {
                branch_pattern: pattern.clone(),
                check: check.clone(),
                platform: platform.clone(),
            }
        };
        say!(
            self,
            BranchGatesChanged {
                check_platforms: changed.gates.platforms.iter().map(platform).collect(),
                gates: changed.gates.patterns.iter().map(gate).collect(),
                revision: changed.revision.0.clone(),
            }
        );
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
            Change::NumbersStarted { first } => say!(
                self,
                SubmissionNumberingStarted {
                    first_submission_number: number(*first),
                }
            ),
            Change::GatesChanged(changed) => self.gates(changed),
            Change::Submitted(new) => {
                let id = new.id.clone();
                self.ids.insert(new.submission, id.clone());
                let after = new.after.iter().filter_map(|n| self.submission(*n));
                let after = after.collect();
                let group = new.group.and_then(|first| self.submission(first));
                let of_group =
                    |c: &&Change| matches!(c, Change::Submitted(o) if o.group == new.group);
                let size = match new.group {
                    Some(_) => self.changes.iter().filter(of_group).count(),
                    None => 1,
                };
                let from = &new.from;
                let pull = from.worktree.strip_prefix("pull/");
                let pull = pull.and_then(|n| n.parse::<u64>().ok()).map(number);
                // A pull request's branch is the one that it was opened from.
                let opened = from.head.as_ref().filter(|b| !b.is_empty());
                let branch = opened.filter(|_| pull.is_some());
                say!(
                    self,
                    WorkSubmitted {
                        submission_id: id,
                        source_branch: branch.unwrap_or(&from.worktree).clone(),
                        pull_request: pull,
                        head_revision: new.head.0.clone(),
                        title: new.subject.as_deref().map(crate::told::title),
                        submitted_by: new.from.agent.clone(),
                        launch_id: new.launch.clone(),
                        lease_number: new.lease.map(number),
                        launch_event_number: new.launch_event.map(number),
                        land_after_submission_ids: after,
                        priority: new.priority,
                        drive_id: new.drive.clone(),
                        promotion_policy: v8::WorkSubmittedPromotionPolicy::Auto,
                        merges_base_branch: new.takes.clone(),
                        group_id: group,
                        group_size: number(size),
                    }
                );
            }
            Change::WithdrawalAsked { submission, by } => {
                let Some(submission_id) = self.names(*submission) else {
                    return;
                };
                say!(
                    self,
                    WithdrawalRequested {
                        submission_id,
                        requested_by: by.clone(),
                    }
                );
            }
            Change::Withdrawn { submission, .. } if self.was_sent_back(*submission) => {}
            Change::Withdrawn { submission, by, .. } => {
                self.given_up(Discard::Left, |c| c.submissions.contains(submission));
                let Some(submission_id) = self.names(*submission) else {
                    return;
                };
                use v8::SubmissionWithdrawnReason as Why;
                let waiting = self.line.doc.named.waiting.get(submission);
                let (reason, error_message) = match by.as_str() {
                    RESUBMISSION => {
                        let newer = self.newer_launch(*submission);
                        let why = newer.map(|launch| {
                            told(&format!(
                                "the launch {launch} of this branch is newer, and its work came"
                            ))
                        });
                        (Why::Replaced, why)
                    }
                    NOT_NEEDED => (Why::NoLongerNeeded, None),
                    NO_SUCH_ORDER => {
                        let unknown = waiting.map(|w| w.unknown.join(", "));
                        let unknown = unknown.unwrap_or_default();
                        let why = format!("it lands after {unknown}, which this branch never had");
                        (Why::InvalidOrder, Some(why))
                    }
                    GROUP_BROKEN => {
                        let why = "one of its group left before all of them were here";
                        (Why::GroupIncomplete, Some(why.into()))
                    }
                    _ => (Why::Requested, None),
                };
                say!(
                    self,
                    SubmissionWithdrawn {
                        submission_id,
                        reason,
                        error_message,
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
                let Some(submission_id) = self.names(*submission) else {
                    return;
                };
                let with = with.iter().filter_map(|c| self.submission(c.id)).collect();
                say!(
                    self,
                    MergeConflictFound {
                        submission_id,
                        branch_revision: base.map(|b| b.0).unwrap_or_default(),
                        conflicting_paths: named(paths),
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
                // They are combined anew only where the work that landed beside
                // it no longer merges with it, or where it had its end.
                self.given_up(Discard::Unfit, |c| c.submissions == *submissions);
                let ids = submissions.iter().map(|n| self.submission(*n));
                let Some(submission_ids) = ids.collect() else {
                    return;
                };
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
                    self.claimed(&run, &taken.by);
                }
            }
            Change::RunOpened { owner, opened } if !self.skips => self.plan(owner, opened),
            Change::RunClaimed { run, by, .. } => self.claimed(run, by),
            Change::RunEnded { run, ended, .. } => self.ended(run, ended),
            Change::Judged(judged) => self.judged(judged),
            Change::PassUnsigned {
                combination,
                failed,
                window,
            } => {
                let unsigned = failed.iter().map(|f| f.task.clone()).collect();
                let reason = v8::CombinationFailedReason::ChecksFailed;
                self.failed(combination, reason, Vec::new(), unsigned, true, *window);
            }
            Change::Blamed {
                submission,
                combination,
            } => {
                let other = |c: &Candidate| c.submissions.contains(submission);
                self.given_up(Discard::Left, |c| c.id != *combination && other(c));
                let Some(submission_id) = self.names(*submission) else {
                    return;
                };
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
                        error_message: words.to_string(),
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
            Change::ReorderAsked {
                submission,
                by,
                after,
                priority,
            } => {
                let Some(submission_id) = self.names(*submission) else {
                    return;
                };
                let after = after.as_ref().map(|all| self.submissions(all));
                say!(
                    self,
                    ReorderRequested {
                        submission_id,
                        requested_by: by.clone(),
                        land_after_submission_ids: after,
                        priority: *priority,
                    }
                );
            }
            Change::ReorderRefused { submission, why } => {
                let Some(submission_id) = self.names(*submission) else {
                    return;
                };
                say!(
                    self,
                    ReorderRefused {
                        submission_id,
                        error_message: why.to_string(),
                        lead_term: self.term(),
                    }
                );
            }
            Change::Amended {
                submission,
                after,
                priority,
            } => {
                let Some(submission_id) = self.names(*submission) else {
                    return;
                };
                let after = self.submissions(after);
                say!(
                    self,
                    SubmissionReordered {
                        submission_id,
                        land_after_submission_ids: after,
                        priority: *priority,
                        lead_term: self.term(),
                    }
                );
            }
            Change::FoundLanded { submissions, to } => {
                for submission in submissions {
                    let Some(submission_id) = self.names(*submission) else {
                        continue;
                    };
                    say!(
                        self,
                        SubmissionAlreadyLanded {
                            submission_id,
                            landed_revision: to.0.clone(),
                            lead_term: self.term(),
                        }
                    );
                }
            }
            Change::CombinationDropped { combination, why } => {
                self.given_up(*why, |c| c.id == *combination);
            }
            Change::NotAsked {
                combination,
                checks,
            } => {
                say!(
                    self,
                    RequiredChecksRemoved {
                        combination_id: combination.clone(),
                        removed_checks: checks.clone(),
                        lead_term: self.term(),
                    }
                );
            }
            Change::ChecksSkipped { run, checks } => {
                let Some(run_id) = self.run(run) else {
                    return;
                };
                say!(
                    self,
                    ChecksSkipped {
                        run_id,
                        skipped_checks: checks.clone(),
                        lead_term: self.term(),
                    }
                );
            }
            Change::RunDeclined { run, why, .. } => {
                let Some(run_id) = self.run(run) else {
                    return;
                };
                say!(
                    self,
                    RunDeclined {
                        run_id,
                        error_message: why.to_string(),
                    }
                );
            }
            Change::RunStarted { run, since, .. } => {
                let Some(run_id) = self.run(run) else {
                    return;
                };
                let Some(claim) = self.claim(&run_id).cloned() else {
                    return;
                };
                say!(
                    self,
                    RunStarted {
                        run_id,
                        claim_event_id: claim.event,
                        checks_began_at: since.clone(),
                    }
                );
            }
            Change::ActStarted(_) | Change::ActEnded { .. } => self.call(change),
            Change::ChecksAsked { .. } | Change::AskFailed { .. } => self.asked(change),
            Change::KeyHeld { .. }
            | Change::KeyHoldJoined { .. }
            | Change::KeyHoldEnded { .. }
            | Change::GateHeld { .. }
            | Change::GateHoldChanged { .. }
            | Change::GateHoldEnded { .. } => self.problem(change),
            _ => self.branch(change),
        }
    }

    fn submissions(&self, all: &[u64]) -> Vec<String> {
        all.iter().filter_map(|n| self.submission(*n)).collect()
    }

    /// What is said of the branch itself.
    fn branch(&mut self, change: &Change) {
        match change {
            Change::BranchHeld { read, lacks } => say!(
                self,
                LandingMissing {
                    branch_revision: read.0.clone(),
                    missing_revision: lacks.0.clone(),
                    lead_term: self.term(),
                }
            ),
            Change::BranchMoved { from, to } => {
                self.given_up(Discard::Moved, |_| true);
                say!(
                    self,
                    BranchMoved {
                        from_revision: from.as_ref().map(|r| r.0.clone()),
                        to_revision: to.0.clone(),
                        lead_term: self.term(),
                    }
                );
            }
            Change::BranchReleased => {
                let base = self.line.doc.base.as_ref();
                let lacked = self.line.doc.held.as_ref().map(|h| &h.lacks);
                let Some(at) = base.or(lacked).map(|r| r.0.clone()) else {
                    return;
                };
                say!(
                    self,
                    MissingLandingRestored {
                        branch_revision: at,
                        lead_term: self.term(),
                    }
                );
            }
            Change::AcceptAsked {
                revision,
                lacked,
                by,
            } => say!(
                self,
                MissingLandingAcceptRequested {
                    branch_revision: revision.0.clone(),
                    missing_revision: lacked.0.clone(),
                    requested_by: by.clone(),
                }
            ),
            Change::BranchAccepted { revision, lacked } => say!(
                self,
                MissingLandingAccepted {
                    branch_revision: revision.0.clone(),
                    missing_revision: lacked.0.clone(),
                    lead_term: self.term(),
                }
            ),
            Change::BranchCreated { from, at } => say!(
                self,
                BranchCreated {
                    base_branch: from.clone(),
                    revision: at.0.clone(),
                    lead_term: self.term(),
                }
            ),
            Change::BranchSetAside { to } => say!(
                self,
                BranchArchived {
                    archive_ref: to.clone(),
                    lead_term: self.term(),
                }
            ),
            Change::BranchDeleted { revision } => say!(
                self,
                BranchDeleted {
                    revision: revision.as_ref().map(|r| r.0.clone()),
                    lead_term: self.term(),
                }
            ),
            // What follows from the events, such as a combination that is
            // the queue's no more, is said by none; and what only one
            // computer can use is none of the shared log's.
            _ => {}
        }
    }

    /// Each combination that `is` picks is given up. One that failed has its
    /// end already.
    fn given_up(&mut self, why: Discard, is: impl Fn(&Candidate) -> bool) {
        use v8::CombinationDiscardedReason as Why;
        let line = self.line;
        for c in line.doc.candidates.iter().filter(|c| is(c)) {
            let ends = c.state.failed() || c.state == CandidateState::NotPassed;
            if ends || !self.given_up.insert(c.id.clone()) {
                continue;
            }
            say!(
                self,
                CombinationDiscarded {
                    combination_id: c.id.clone(),
                    reason: match why {
                        Discard::Left => Why::SubmissionLeft,
                        Discard::Approval => Why::ApprovalMissing,
                        Discard::Order => Why::OrderChanged,
                        Discard::Unfit => Why::NoLongerMerges,
                        Discard::Moved => Why::BranchMoved,
                        Discard::Checks => Why::ChecksChanged,
                    },
                    lead_term: self.term(),
                }
            );
        }
    }

    /// The launch that is newer than that of `submission`, where the log holds
    /// work of one.
    fn newer_launch(&self, submission: u64) -> Option<String> {
        let named = &self.line.doc.named;
        let new = self.changes.iter().find_map(|change| match change {
            Change::Submitted(new) if new.submission == submission => Some(new),
            _ => None,
        });
        let newer = match new {
            Some(new) => {
                let of = new.drive.as_deref().zip(new.launch_event);
                named.newer(&new.from.worktree, new.launch.as_deref()?, of)?
            }
            None => {
                let waiting = named.waiting.get(&submission).filter(|w| w.late)?;
                let of = self.line.subs.get(&submission)?;
                let mut newest = named.launches.get(&of.from.worktree)?.iter();
                let drive = of.drive.as_deref();
                newest.find(|n| {
                    drive == Some(&n.drive) && Some(&n.launch) != waiting.launch.as_ref()
                })?
            }
        };
        Some(newer.launch.clone())
    }

    /// The start or the end of a call to the outside.
    fn call(&mut self, change: &Change) {
        match change {
            Change::ActStarted(act) => {
                use v8::ExternalCallStartedCallType as Type;
                let call_type = match act.kind {
                    ActKind::PushRef => Type::PushRef,
                    ActKind::Dispatch => Type::StartWorkflow,
                    ActKind::CheckRun => Type::ReportCheck,
                    ActKind::Comment => Type::Comment,
                    ActKind::Report => Type::SendReport,
                };
                let call = Call::of(act.kind, &act.target, |run| self.run(&wire::run_ref(run)?));
                say!(
                    self,
                    ExternalCallStarted {
                        call_id: act.id.clone(),
                        call_type,
                        target: call.target,
                        run_id: call.run,
                        from_revision: call.from,
                        to_revision: call.to,
                        moved_to_ref: call.aside,
                        lead_term: self.term(),
                    }
                );
            }
            Change::ActEnded { act, came } => {
                use v8::ExternalCallFinishedOutcome as Outcome;
                let outcome = match came.result {
                    ActResult::Done => Outcome::Done,
                    ActResult::Failed => Outcome::Failed,
                    ActResult::TimedOut => Outcome::TimedOut,
                    ActResult::Unknown => Outcome::Unknown,
                };
                say!(
                    self,
                    ExternalCallFinished {
                        call_id: act.clone(),
                        outcome,
                        error_message: came.why.as_deref().map(told),
                        created_id: came.forge_id.clone(),
                        lead_term: self.term(),
                    }
                );
            }
            _ => {}
        }
    }

    /// What the branch waits for of its own: one problem for each file that
    /// a check lacks, and for each check or key of its settings.
    fn problem(&mut self, change: &Change) {
        let base = || self.line.doc.base.clone().unwrap_or_else(|| Rev::new(""));
        match change {
            Change::KeyHeld {
                check,
                file,
                why,
                on,
                submissions,
                ..
            } => {
                let of = (false, check.as_str(), why.as_str());
                self.found(of, Some(file), on, submissions);
            }
            Change::KeyHoldJoined { submissions } => {
                let Some(hold) = self.line.doc.key_held.clone() else {
                    return;
                };
                let all: Vec<u64> = hold.ids.iter().chain(submissions).copied().collect();
                let of = (false, hold.check.as_str(), hold.why.as_str());
                self.found(of, Some(&hold.file), &hold.at, &all);
            }
            Change::KeyHoldEnded { check, revision } => {
                self.fixed(|p| !p.settings && p.check == *check, revision.as_ref());
            }
            Change::GateHeld {
                entries,
                submissions,
                ..
            } => {
                let at = base();
                for e in entries {
                    self.found((true, &e.check, &e.why), None, &at, submissions);
                }
            }
            Change::GateHoldChanged {
                at,
                entries,
                submissions,
            } => {
                let stands =
                    |p: &Problem| entries.iter().any(|e| e.check == p.check && e.why == p.why);
                self.fixed(|p| p.settings && !stands(p), Some(at));
                for e in entries {
                    self.found((true, &e.check, &e.why), None, at, submissions);
                }
            }
            Change::GateHoldEnded { revision, .. } => {
                self.fixed(|p| p.settings, revision.as_ref());
            }
            _ => {}
        }
    }

    /// The problem `(settings, check, why)` stands at `at`, and `waits` wait
    /// for its end.
    fn found(
        &mut self,
        (settings, check, why): (bool, &str, &str),
        file: Option<&str>,
        at: &Rev,
        waits: &[u64],
    ) {
        let check = crate::told::name(check);
        let new = Problem {
            id: self.id("problem"),
            settings,
            check: check.clone(),
            why: why.into(),
        };
        let same =
            |p: &&Problem| (p.settings, &p.check, &p.why) == (settings, &new.check, &new.why);
        let problem_id = match self.problems.iter().find(same) {
            Some(standing) => standing.id.clone(),
            None => {
                let id = new.id.clone();
                self.problems.push(new);
                id
            }
        };
        let waiting_submission_ids = self.submissions(waits);
        say!(
            self,
            BranchProblemFound {
                problem_id,
                reason: match settings {
                    true => v8::BranchProblemFoundReason::SettingsInvalid,
                    false => v8::BranchProblemFoundReason::InputFileMissing,
                },
                check: Some(check),
                file: Some(crate::told::name(
                    file.unwrap_or(crate::policy::POLICY_PATH),
                )),
                error_message: why.to_string(),
                branch_revision: at.0.clone(),
                waiting_submission_ids,
                lead_term: self.term(),
            }
        );
    }

    /// Each problem that `gone` names is there no more, since `at`.
    fn fixed(&mut self, gone: impl Fn(&Problem) -> bool, at: Option<&Rev>) {
        let all = std::mem::take(&mut self.problems);
        let (gone, stand): (Vec<Problem>, Vec<Problem>) = all.into_iter().partition(gone);
        self.problems = stand;
        for problem in gone {
            say!(
                self,
                BranchProblemFixed {
                    problem_id: problem.id,
                    fixed_revision: at.map(|r| r.0.clone()),
                    lead_term: self.term(),
                }
            );
        }
    }

    /// One more run of `combination`, among all that the decision plans.
    fn plan(&mut self, combination: &str, planned: &SystemRun) {
        let owner = self.line.owner(combination);
        let asked = owner.as_ref().is_some_and(RunOwner::asked);
        let before = owner.map_or(0, |o| o.runs.len());
        // A part of a run that was skipped has a place of its own among the
        // runs, and no event planned it.
        let named = self.line.doc.named.runs.values();
        let named = named.filter(|p| p.combination == combination).count();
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
                combination_id: (!asked).then(|| combination.into()),
                check_request_id: asked.then(|| combination.into()),
                branch_revision: None,
                planned_run_count: number(named + more),
                checks: planned.checks.clone(),
                platform: planned.system.clone(),
                ignore_cache: planned.no_replay,
                retry_of_run_id: follows,
                runs_every_check: self.runs_every_check(combination),
                lead_term: self.term(),
            }
        );
    }

    fn claimed(&mut self, run: &RunRef, by: &str) {
        let Some(run_id) = self.run(run) else {
            return;
        };
        let pool = wire::pool_job(by);
        say!(
            self,
            RunClaimed {
                run_id,
                pool: pool.map(|(pool, _)| pool.into()),
                pool_job_number: pool.map(|(_, n)| number(n)),
                runs_every_check: self.runs_every_check(&run.owner),
            }
        );
    }

    /// Every check of `combination` runs, as this decision found or one before
    /// it: what it changes could not be read, or no verdict covers the revision
    /// that it stands on under the gate in force.
    fn runs_every_check(&self, combination: &str) -> bool {
        let now = |c: &Change| match c {
            Change::EveryCheck { combination: of } => of == combination,
            Change::TestBegan {
                combination: of,
                every_check,
                ..
            } => *every_check && of == combination,
            _ => false,
        };
        // The first run of the combination says it for those that follow it.
        let mut before = self.line.doc.named.runs.values();
        let before = before.any(|p| p.combination == combination && p.every_check);
        self.changes.iter().any(now) || before
    }

    /// Checks are asked for at a landed revision, or their runs can not be
    /// opened for now.
    fn asked(&mut self, change: &Change) {
        match change {
            Change::ChecksAsked {
                ask,
                revision,
                again,
                checks,
            } => {
                for c in checks {
                    say!(
                        self,
                        CheckRequested {
                            check_request_id: ask.clone(),
                            revision: revision.0.clone(),
                            check: Some(c.check.clone()),
                            // Whole: what a later ask finds its run by.
                            matching_checks: {
                                let each = c.tasks.iter();
                                each.map(|t| crate::told::name(t)).collect()
                            },
                            // The branch for an ask of its own list, whose
                            // next one takes the place of what still waits.
                            source_branch: c.listed.then(|| self.line.branch.clone()),
                            launch_id: None,
                            run_again: Some(*again),
                            requested_by: c.by.clone(),
                        }
                    );
                }
            }
            Change::AskFailed {
                ask,
                error: Some(why),
            } => say!(
                self,
                CheckRequestDelayed {
                    check_request_id: ask.clone(),
                    error_message: why.to_string(),
                    lead_term: self.term(),
                }
            ),
            // Its runs say the rest.
            _ => {}
        }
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
        // A refusal of the settings comes before any check begins.
        let refused = !ended.settings.is_empty();
        let reported = !refused && (end.reported || !ended.outcomes.values().all(none));
        if !reported {
            // This computer claimed it, though its store was made anew since.
            let host = self.decision.turn.host.as_str();
            let owner = self.line.owner(&run.owner);
            let of = owner.as_ref().and_then(|x| x.runs.get(run.run));
            let by_name = of.is_some_and(|r| r.holder() == Some(host));
            let own = claim.client == self.decision.turn.client || by_name;
            // Whoever had it does not know the setup that the pool names.
            let setup = ended.settings.iter().any(|r| {
                let entry = r.entry.as_deref().unwrap_or_default();
                entry.starts_with("[pools.") && entry.ends_with("] setup")
            });
            let settings = ended.settings.iter().map(ToString::to_string);
            let settings = settings.collect::<Vec<_>>().join("; ");
            let settings = refused.then_some(settings);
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
                    error_message: end
                        .push
                        .map(str::to_string)
                        .or(end.words)
                        .or(settings)
                        .or(why)
                        .as_deref()
                        .map(told),
                    output_sha256: end.printed.map(wire::output_digest),
                    file_host: end.printed.map(|_| self.decision.turn.host.clone()),
                    pool_job_url: end.page.map(str::to_string),
                    failed_step: end.step.or(setup.then(|| StartFailed::SETUP.into())),
                    settings_refused: refused,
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
                        sigstore_bundle: signed.material.as_ref().map(proof_of),
                        claim_event_id: Some(claim.event.clone()),
                    }
                );
            }
        }
        let results = results(ended, &end);
        let result_count = number(results.len());
        let kept = results.iter().any(|c| c.test_report_sha256.is_some());
        let mut parts = in_parts(results);
        let last = parts.pop().unwrap_or_default();
        for part in parts {
            say!(
                self,
                CheckResultsRecorded {
                    run_id: run_id.clone(),
                    claim_event_id: Some(claim.event.clone()),
                    check_results: part.into_iter().filter_map(same_form).collect(),
                }
            );
        }
        let reported = end.read.and_then(|read| read.executor.as_deref());
        let executor = end
            .executor
            .or(reported)
            .filter(|e| e.kind != super::results::UNKNOWN);
        let kind = executor.map(|e| super::results::confinement(&e.kind).to_string());
        let printed = end.printed;
        let detail = end.read.and_then(|read| read.detail.as_ref());
        let said = detail.map(|d| &d.said);
        let words = |text: Option<&str>| text.filter(|t| !t.is_empty()).map(told);
        let system = self.line.owner(&run.owner);
        let system = system.and_then(|c| c.runs.get(run.run)?.system.clone());
        say!(
            self,
            RunFinished {
                run_id,
                claim_event_id: claim.event,
                timed_out: ended.timed_out,
                platform: end.system.map(str::to_string).or(system),
                confinement: kind,
                isolated_from_agents: executor.map(|e| e.confined),
                cpu_limit: executor.and_then(|e| e.processors).map(number),
                memory_limit_bytes: executor.and_then(|e| e.memory).map(number),
                network_access: executor.and_then(|e| e.network).map(super::results::reach),
                docker_access: executor.map(|e| e.docker),
                executor_grant: executor.and_then(|e| e.grant.clone()),
                settings_refused: false,
                executor_refusal: words(detail.and_then(|d| d.refused.as_deref())),
                executor_report_error_message: words(
                    detail.and_then(|d| d.refusals_unread.as_deref()),
                ),
                quarantine_list_error_message: words(
                    end.read.and_then(|read| read.quarantine_unread.as_deref()),
                ),
                duration_ms: said.and_then(|d| d.took_ms).map(number),
                estimated_duration_ms: said.and_then(|d| d.estimate_ms).map(number),
                pool_job_url: end.page.map(str::to_string),
                output_sha256: printed.map(wire::output_digest),
                signature_event_ids: signatures,
                counts_toward_retry_limit: end.counts,
                files_pushed: ended.files_pushed,
                file_host: (printed.is_some() || kept).then(|| self.decision.turn.host.clone()),
                check_result_count: result_count,
                check_results: last,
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
            _ if judged.no_host => v8::CombinationFailedReason::NoHost,
            CandidateState::NotPassed => v8::CombinationFailedReason::BranchProblem,
            _ if of_settings => v8::CombinationFailedReason::SettingsInvalid,
            _ if unread => v8::CombinationFailedReason::NoResult,
            _ => v8::CombinationFailedReason::ChecksFailed,
        };
        if of_settings {
            self.settings(judged);
        }
        let mut checks: Vec<String> = Vec::new();
        for f in failed() {
            if !checks.contains(&f.task) {
                checks.push(crate::told::name(&f.task));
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

    /// Each fault that the settings check found in the tree of a combination.
    fn settings(&mut self, judged: &Judged) {
        let faults = judged.failed.iter().flat_map(|f| &f.settings);
        for fault in faults {
            say!(
                self,
                SettingsErrorFound {
                    combination_id: judged.combination.clone(),
                    file: Some(fault.file.clone()).filter(|file| !file.is_empty()),
                    line: fault.line.map(number),
                    check: fault.entry.clone(),
                    branch_pattern: fault.gate.clone(),
                    broken_rule: fault.rule.clone(),
                    sluice_version: fault.sluice.clone(),
                    error_message: told(&fault.why),
                    lead_term: self.term(),
                }
            );
        }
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
                failed_checks: named(&failed_checks),
                unsigned_checks: named(&unsigned_checks),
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
            let found = all.find(|x| x.revision == c.tested && !intent.beside);
            found.map(|x| x.id.clone())
        };
        let commits = intent.commits.iter().map(|c| {
            Some(v8::LandingStartedCommitsItem {
                submission_id: self.submission(c.id)?,
                landed_revision: c.commit.0.clone(),
                combination_id: tested(c),
            })
        });
        let Some(commits) = commits.collect() else {
            return;
        };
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

/// What the result of a check says that the runner keeps out of its CI mode, so
/// it never ran and the gate reads it as failed.
const KEPT_OUT: &str = "The task runner keeps this check out of CI.";

/// What the other changes of a decision say of a run that it ends.
struct End<'a> {
    /// The run gave a report.
    reported: bool,
    /// It counts toward the runs in a row that left a check with no result.
    counts: bool,
    /// Why it was lost, where it gave no report.
    lost: v8::RunLostReason,
    /// What the push of its files said, where that is why.
    push: Option<&'a str>,
    /// The step of its start that failed, with its words.
    step: Option<String>,
    words: Option<String>,
    results: Vec<&'a TaskResult>,
    executor: Option<&'a Enforced>,
    system: Option<&'a str>,
    signed: Vec<&'a SignedRun>,
    printed: Option<&'a super::super::Printed>,
    failed: &'a [FailedTask],
    /// What the reading of its report said beside the outcomes.
    read: Option<&'a RunRead>,
    /// Where the job of a pool shows it.
    page: Option<&'a str>,
}

impl<'a> End<'a> {
    fn of(changes: &'a [Change], of: &RunRef) -> End<'a> {
        let mut end = End {
            reported: false,
            counts: false,
            lost: v8::RunLostReason::NotStarted,
            push: None,
            step: None,
            words: None,
            results: Vec::new(),
            executor: None,
            system: None,
            signed: Vec::new(),
            printed: None,
            failed: &[],
            read: None,
            page: None,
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
                Change::RunLost { run, counts, lost } if run == of => {
                    end.counts |= counts;
                    let refused =
                        |n: &NotRun| n.reason == RESULT_REFUSED || says_refused(&n.reason);
                    let push = |n: &'a NotRun| n.reason.strip_prefix(PUSH_FAILED);
                    end.push = lost.not_run.iter().find_map(push);
                    if *counts {
                        end.lost = match lost.not_run.iter().any(refused) {
                            _ if end.push.is_some() => v8::RunLostReason::PushFailed,
                            true => v8::RunLostReason::ResultRefused,
                            false => v8::RunLostReason::ExecutorStopped,
                        };
                    } else {
                        // Its checkout could not be made, or its start failed
                        // at a step that is said beside this.
                        end.step.get_or_insert_with(|| "checkout".into());
                    }
                }
                Change::ClaimLapsed { run, .. } if run == of => {
                    end.lost = v8::RunLostReason::HostWentSilent;
                }
                Change::StartFailed { run, failed, .. } if run == of => {
                    end.lost = v8::RunLostReason::NotStarted;
                    end.step = Some(failed.step.clone());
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
                    end.reported = read.is_some();
                    end.read = read.as_deref();
                    end.page = page.as_deref();
                    end.printed = output.as_ref();
                    end.failed = failed;
                }
                _ => {}
            }
        }
        end
    }
}

/// How many names each list of a check's record holds. The report that is kept
/// holds them all.
const NAMES: usize = 50;

/// The most checks that one event holds the results of, and the most bytes of
/// them. The store refuses an event that is much larger.
const CHECKS: usize = 200;
const BYTES: usize = 400_000;

/// The first of `names`, as a check's record holds them.
pub(super) fn named<'a>(names: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    let first = names.into_iter().take(NAMES);
    first.map(|n| crate::told::name(n)).collect()
}

/// Words for a reader, which one check or one run is told with alone.
fn told(raw: &str) -> String {
    Words::of(raw).into()
}

/// A record in the same form of another event.
pub(super) fn same_form<A: serde::Serialize, B: serde::de::DeserializeOwned>(of: A) -> Option<B> {
    serde_json::from_value(serde_json::to_value(of).ok()?).ok()
}

/// `results` in parts that one event each can hold, in order.
pub(super) fn in_parts(
    results: Vec<v8::RunFinishedCheckResultsItem>,
) -> Vec<Vec<v8::RunFinishedCheckResultsItem>> {
    let mut parts = vec![Vec::new()];
    let mut bytes = 0;
    for result in results {
        // With the comma that follows it.
        let size = serde_json::to_vec(&result).map_or(0, |json| json.len() + 1);
        let part = parts.last_mut().expect("there is a part");
        if !part.is_empty() && (part.len() >= CHECKS || bytes + size > BYTES) {
            parts.push(vec![result]);
            bytes = size;
            continue;
        }
        part.push(result);
        bytes += size;
    }
    parts
}

/// One record for each check of a run: what the gate reads of it, with what
/// was recorded under its key; then each other task that has a result.
fn results(ended: &Ended, end: &End<'_>) -> Vec<v8::RunFinishedCheckResultsItem> {
    use v8::RunFinishedCheckResultsItemOutcome as Said;
    use v8::RunFinishedCheckResultsItemOutcomeForGate as Gate;
    let detail = end.read.and_then(|read| read.detail.as_ref());
    let kept_out = |check: &str| detail.is_some_and(|d| d.kept_out.iter().any(|k| k == check));
    let item = |check: &str, read: Option<&CheckOutcome>| {
        let result = end.results.iter().find(|r| r.task == check);
        let failed = end.failed.iter().find(|f| f.task == check);
        let beside = end.read.and_then(|read| read.checks.get(check));
        let beside = beside.cloned().unwrap_or_default();
        let ran = result.filter(|r| matches!(r.source, Source::Ran { .. }));
        let tests = ran.and_then(|r| r.tests.as_ref()).map(RecordedTests::of);
        let own_fault = |test: &&String| !beside.quarantined_failed.contains(test);
        let failed_tests = tests.iter().flat_map(RecordedTests::failed);
        let failed_tests: Vec<&String> = failed_tests.filter(own_fault).collect();
        let gave = result.map(|r| r.outcome);
        let (gate, reason, why) = match read {
            Some(CheckOutcome::Passed) => (Gate::Passed, None, None),
            Some(CheckOutcome::Failed) if kept_out(check) => {
                (Gate::Failed, None, Some(KEPT_OUT.into()))
            }
            Some(CheckOutcome::Failed) => (Gate::Failed, None, None),
            Some(CheckOutcome::Unproven) => {
                let unproven = end.read.iter().flat_map(|read| &read.unproven);
                let mut why = unproven.filter(|u| u.task == check).map(|u| u.why.clone());
                let reason = match beside.unkept {
                    Some(_) => "record_not_saved",
                    None => "unverified_cache_entry",
                };
                (Gate::NoResult, Some(reason), why.next())
            }
            Some(CheckOutcome::None { why }) => {
                let reason = match () {
                    () if why == UNCOUNTED => Some("untrusted_signer"),
                    () if beside.unkept.is_some() => Some("record_not_saved"),
                    () => None,
                };
                (Gate::NoResult, reason, Some(why.clone()))
            }
            None => match gave {
                Some(Outcome::Pass) => (Gate::Passed, None, None),
                // Each failure that the gate counts is an outcome of the run.
                // One that is not was read as passed, such as that of a task
                // that failed with quarantined tests alone. A task that
                // failed a check by failing before it is said to have.
                Some(Outcome::Fail) if failed.is_some() => (Gate::Failed, None, None),
                Some(Outcome::Fail) => (Gate::Passed, None, None),
                None => (Gate::NoResult, None, None),
            },
        };
        let outcome = match (gave, &gate) {
            (Some(Outcome::Pass), _) | (None, Gate::Passed) => Said::Passed,
            // It passed, and its host kept no record of that.
            (None, Gate::NoResult) if beside.unkept.is_some() => Said::Passed,
            (None, Gate::Failed) if kept_out(check) => Said::NoResult,
            (Some(Outcome::Fail), _) | (None, Gate::Failed) => Said::Failed,
            (None, Gate::NoResult) => Said::NoResult,
        };
        // The key of a result that nothing was recorded under: it is not borne
        // out, or its record is missing.
        let key = failed.map(|f| f.hash.clone()).or(beside.unkept.clone());
        let key = key.filter(|key| !key.is_empty());
        let words = failed.and_then(|f| f.unsigned.clone().or(f.not_run.clone()));
        v8::RunFinishedCheckResultsItem {
            check: crate::told::name(check),
            cache_key: result.map(|r| r.hash.clone()).or(key),
            outcome,
            outcome_for_gate: gate,
            not_counted_reason: reason.map(str::to_string),
            from_cache: matches!(read, Some(CheckOutcome::Unproven))
                || result.is_some_and(|r| matches!(r.source, Source::Replayed { .. })),
            never_cached: ended.never_cached.iter().any(|c| c == check),
            failed_dependencies: named(failed.iter().flat_map(|f| &f.failed_by)),
            missing_input_file: beside.lacks.as_deref().map(crate::told::name),
            error_message: why.or(words).as_deref().map(told),
            duration_ms: result.and_then(|r| r.took_ms).map(number),
            attempt_count: result.and_then(|r| r.attempts).map(number),
            cpu_ms: result.and_then(|r| r.figures.cpu_ms).map(number),
            peak_memory_bytes: result.and_then(|r| r.figures.peak_memory).map(number),
            failed_test_count: match tests {
                Some(RecordedTests::Read { .. }) => Some(number(failed_tests.len())),
                Some(RecordedTests::Unread { .. }) | None => None,
            },
            failed_tests: named(failed_tests),
            test_report_sha256: tests.as_ref().map(wire::tests_digest),
            quarantined_tests_passed: named(&beside.quarantined_passed),
            quarantined_tests_failed: named(&beside.quarantined_failed),
        }
    };
    let read = ended.outcomes.iter();
    let mut all: Vec<_> = read.map(|(c, o)| item(c, Some(o))).collect();
    let beside = end.results.iter();
    let beside = beside.filter(|r| !ended.outcomes.contains_key(&r.task));
    all.extend(beside.map(|r| item(&r.task, None)));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A limit that says "no bound" is over what the store takes, and so is a
    /// path of a computer in the name of a test.
    #[test]
    fn a_number_and_a_name_are_what_the_store_takes() {
        assert_eq!(number(u64::MAX), MOST);
        assert_eq!(number(9_000_000_000_000_000_000_u64), MOST);
        assert_eq!(number(7_u64), 7);
        let test = String::from("reads[/Users/ann/x.csv]");
        let digest = String::from("of_aB3aB3aB3aB3aB3aB3aB3aB3aB3aB3aB3aB3");
        let names = named([&test, &digest]);
        assert!(!names[0].contains("/Users/ann"), "{names:?}");
        assert!(names[0].starts_with("reads["), "{names:?}");
        assert_eq!(names[1], digest);
    }
}
