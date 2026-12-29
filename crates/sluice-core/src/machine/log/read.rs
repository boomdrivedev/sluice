//! The one reader of an event of a branch: whether it counts, and what it
//! then changes of the branch's records.

use std::collections::{BTreeMap, BTreeSet};

use sluice_events::{v8, Event};
use sluice_seams::{
    ActCame, ActKind, ActResult, CheckFigures, Contested, CoveringVerdict, NotRun, OpenAct,
    Outcome, Printed, Rev, RunDetail, SettingsRefusal, Source, StartFailed, Submitter, TaskResult,
    TaskTests,
};

use super::super::checks::{read_runs, PUSH_FAILED};
use super::super::record::{Files, Reading, Writer};
use super::super::{
    form, things, wire, Change, Detail, Discard, Judged, Landed, NewSubmission, RunRead, RunRef,
    WhyDropped,
};
use super::calls::Call;
use super::{Accepts, Came, Claimed, Lead, Planned, Problem, Reorder};
use crate::line::Line;
use crate::records::{
    AskedCheck, CandidateState, CheckOutcome, Ended, FailedTask, HeldEntry, LandingCommitRecord,
    LandingIntent, LostRun, RecordedTests, RunState, State, SystemRun, UnprovenKey, GROUP_BROKEN,
    NOT_NEEDED, NO_SUCH_ORDER, SETTINGS_CHECK,
};
use crate::told::Words;

/// The step that a run which did not start is said to have failed at.
const START: &str = "start";

/// What is said before the words of a start that failed.
const NOT_STARTED: &str = "could not start: ";

/// Where an event stands in the log, as the copy of the store that reads it
/// has it.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    /// The copy that wrote the event.
    pub client: &'a str,
    /// The number of a submission by its id, one that waits no more with
    /// them; none for one that no event before brought.
    pub number: &'a dyn Fn(&str) -> Option<u64>,
    /// The number that a new submission gets here.
    pub next: u64,
    /// What the files that it names hold.
    pub files: &'a dyn Files,
}

/// The files that an event brings, and those that this computer keeps.
struct Both<'a>(&'a dyn Files, &'a dyn Files);

impl Files for Both<'_> {
    fn read(&self, digest: &str) -> Option<Vec<u8>> {
        self.0.read(digest).or_else(|| self.1.read(digest))
    }

    fn output(&self, digest: &str, host: Option<&str>) -> Option<Printed> {
        let own = self.0.output(digest, host);
        own.or_else(|| self.1.output(digest, host))
    }
}

/// Reads `event`, which stands at `place`, into `line`, its branch as the
/// events before it give it. False where it does not count, which changes
/// nothing. A submission that comes again, and a request for one that waits
/// no more, count for nothing too.
pub fn read(line: &mut Line, event: &Event, place: Place<'_>) -> bool {
    let Some((at, host)) = said_by(event) else {
        return false;
    };
    let by = Writer {
        at,
        host,
        client: place.client,
    };
    let mut reads = Reads {
        by,
        place,
        said: wire::Said::kept_in(""),
        reading: Reading::default(),
    };
    let run = match event {
        Event::RunFinished(e) => Some(&e.run_id),
        Event::RunLost(e) => Some(&e.run_id),
        _ => None,
    };
    let of = run.and_then(|run| line.doc.named.runs.get(run));
    let combination = of.map(|run| run.combination.clone());
    if reads.event(line, event).is_none() {
        return false;
    }
    let causes = &mut line.doc.named.causes;
    causes.read(event, combination.as_deref());
    reads.follows(line);
    reads.reading.finish(line, by);
    forget(line);
    true
}

/// When an event was written, and by which computer; none for one that is of
/// no branch's queue.
fn said_by(event: &Event) -> Option<(&str, &str)> {
    macro_rules! each {
        ($($name:ident),*) => {
            match event {
                $(Event::$name(e) => Some((e.at.as_str(), e.host.as_str())),)*
                _ => None,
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

fn count(n: i64) -> u64 {
    u64::try_from(n).unwrap_or_default()
}

/// One event as it is read.
struct Reads<'a> {
    by: Writer<'a>,
    place: Place<'a>,
    said: wire::Said,
    reading: Reading,
}

impl Reads<'_> {
    /// Makes `change` of `line`.
    fn make(&mut self, line: &mut Line, change: &Change) {
        self.make_printing(line, change, None);
    }

    /// Makes `change`, the end of a run where it `printed` something: the
    /// digest that this is kept under, and the computer that keeps it.
    fn make_printing(
        &mut self,
        line: &mut Line,
        change: &Change,
        printed: Option<form::FileOrNoneInner>,
    ) {
        let from = self.said.changes.len();
        self.said.say(line, self.by, change);
        for said in &mut self.said.changes[from..] {
            if let (form::Change::RunEnded { output, .. }, true) = (&mut *said, printed.is_some()) {
                *output = form::FileOrNone(printed.clone());
            }
            let files = Both(&self.said.files, self.place.files);
            self.reading.apply(line, self.by, &files, said);
        }
    }

    /// Whether a decision in `term` is the lead's.
    fn leads(&self, line: &Line, term: i64) -> Option<()> {
        let term = u64::try_from(term).ok()?;
        let leads = line.doc.named.leads(self.place.client, term);
        leads.then_some(())
    }

    /// The branch is at `found`, as the lead read it.
    fn stands_at(&mut self, line: &mut Line, found: &str) {
        let to = Rev::new(found);
        if line.doc.base.as_ref() != Some(&to) {
            let from = line.doc.base.clone();
            self.make(line, &Change::BranchMoved { from, to });
            line.doc.named.before = None;
        }
    }

    /// What `event` changes; none where it does not count.
    fn event(&mut self, line: &mut Line, event: &Event) -> Option<()> {
        match event {
            Event::WorkSubmitted(e) => self.submitted(line, e),
            Event::WithdrawalRequested(e) => {
                if let Some(submission) = sent_back(line, &e.submission_id) {
                    self.goes(line, submission, &e.requested_by);
                    return Some(());
                }
                let number = line.doc.named.number(&e.submission_id)?;
                let named = &mut line.doc.named;
                named.asked_out(number, &e.event_id, &e.requested_by);
                Some(())
            }
            Event::SubmissionWithdrawn(e) => self.withdrawn(line, e),
            Event::MergeConflictFound(e) => self.conflicted(line, e),
            Event::CombinationFormed(e) => self.formed(line, e),
            Event::RunPlanned(e) => self.planned(line, e),
            Event::RunClaimed(e) => self.claimed(line, e),
            Event::RunResultSigned(e) => line.doc.named.runs.get(&e.run_id).map(|_| ()),
            Event::RunFinished(e) => self.finished(line, e),
            Event::CheckResultsRecorded(e) => self.recorded(line, e),
            Event::RunLost(e) => self.lost(line, e),
            Event::CombinationFailed(e) => self.failed(line, e),
            Event::SubmissionRejected(e) => self.rejected(line, e),
            Event::LeadAcquired(e) => {
                let take = u64::try_from(e.lead_term).ok()?;
                let before = line.doc.named.lead.as_ref();
                if before.is_some_and(|lead| lead.term >= take) {
                    return None;
                }
                line.doc.named.lead = Some(Lead {
                    client: self.place.client.into(),
                    term: take,
                });
                let host = e.host.clone();
                self.make(line, &Change::LeadTaken { host, take });
                Some(())
            }
            Event::LandingStarted(e) => self.landing(line, e),
            Event::LandingPushRejected(e) => {
                self.leads(line, e.lead_term)?;
                open_landing(line, &e.landing_id)?;
                let words = Words::read(&e.error_message);
                self.make(line, &Change::LandingRefused { words });
                Some(())
            }
            Event::LandingCompleted(e) => self.landed(line, e),
            Event::LandingCancelled(e) => self.cancelled(line, e),
            _ => self.feature(line, event),
        }
    }

    /// What an event changes that is of no landing's straight way.
    fn feature(&mut self, line: &mut Line, event: &Event) -> Option<()> {
        match event {
            Event::ReorderRequested(e) => {
                let number = line.doc.named.number(&e.submission_id)?;
                let mut unknown = Vec::new();
                let after = e.land_after_submission_ids.as_ref();
                let after = after.map(|ids| self.after(ids, &mut unknown));
                let waiting = line.doc.named.waiting.get_mut(&number)?;
                waiting.reorder.push(Reorder {
                    after,
                    priority: e.priority,
                    unknown,
                });
            }
            Event::ReorderRefused(e) => {
                self.leads(line, e.lead_term)?;
                let submission = line.doc.named.number(&e.submission_id)?;
                let why = Words::read(&e.error_message);
                self.make(line, &Change::ReorderRefused { submission, why });
                answered(line, submission);
            }
            Event::SubmissionReordered(e) => {
                self.leads(line, e.lead_term)?;
                let submission = line.doc.named.number(&e.submission_id)?;
                let after = self.after(&e.land_after_submission_ids, &mut Vec::new());
                let change = Change::Amended {
                    submission,
                    after,
                    priority: e.priority,
                };
                self.make(line, &change);
                answered(line, submission);
            }
            Event::SubmissionAlreadyLanded(e) => {
                self.leads(line, e.lead_term)?;
                let submission = line.doc.named.number(&e.submission_id)?;
                if lands(line, submission) {
                    return None;
                }
                let change = Change::FoundLanded {
                    submissions: vec![submission],
                    to: Rev::new(&e.landed_revision),
                };
                self.make(line, &change);
            }
            Event::CombinationDiscarded(e) => {
                use v8::CombinationDiscardedReason as Why;
                self.leads(line, e.lead_term)?;
                let combination = line.candidate(&e.combination_id)?.id.clone();
                let why = match e.reason {
                    Why::SubmissionLeft => Discard::Left,
                    Why::ApprovalMissing => Discard::Approval,
                    Why::OrderChanged => Discard::Order,
                    Why::NoLongerMerges => Discard::Unfit,
                    Why::BranchMoved => Discard::Moved,
                    Why::ChecksChanged => Discard::Checks,
                };
                self.make(line, &Change::CombinationDropped { combination, why });
            }
            Event::RequiredChecksRemoved(e) => {
                self.leads(line, e.lead_term)?;
                let change = Change::NotAsked {
                    combination: line.candidate(&e.combination_id)?.id.clone(),
                    checks: e.removed_checks.clone(),
                };
                self.make(line, &change);
            }
            Event::SettingsErrorFound(e) => {
                self.leads(line, e.lead_term)?;
                line.candidate(&e.combination_id)?;
                let settings = &mut line.doc.named.settings;
                let faults = settings.entry(e.combination_id.clone()).or_default();
                faults.push(SettingsRefusal {
                    file: e.file.clone().unwrap_or_default(),
                    line: e.line.and_then(|n| usize::try_from(n).ok()),
                    gate: e.branch_pattern.clone(),
                    entry: e.check.clone(),
                    why: e.error_message.clone(),
                    rule: e.broken_rule.clone(),
                    sluice: e.sluice_version.clone(),
                });
            }
            Event::ChecksSkipped(e) => self.skipped(line, e)?,
            Event::RunDeclined(e) => {
                let run = run_of(line.doc.named.runs.get(&e.run_id)?);
                let change = Change::RunDeclined {
                    run,
                    host: e.host.clone(),
                    why: Words::read(&e.error_message),
                };
                self.make(line, &change);
            }
            Event::CheckRequested(e) => self.asked(line, e)?,
            Event::CheckRequestDelayed(e) => {
                self.leads(line, e.lead_term)?;
                let change = Change::AskFailed {
                    ask: e.check_request_id.clone(),
                    error: Some(Words::read(&e.error_message)),
                };
                self.make(line, &change);
            }
            Event::RunStarted(e) => {
                let (run, _) = self.ends(line, &e.run_id, &e.claim_event_id)?;
                let claimed = |r: &SystemRun| r.state == RunState::Claimed;
                let r = run_in(line, &run).filter(|r| claimed(r))?;
                // The lead says it of a pool's job, whose run can still fail
                // to start on its machine.
                if wire::pool_job(r.holder().unwrap_or_default()).is_none() {
                    self.starts(line, &run);
                }
                let change = Change::RunStarted {
                    run,
                    handle: None,
                    since: e.checks_began_at.clone(),
                };
                self.make(line, &change);
            }
            Event::BranchProblemFound(e) => self.problem(line, e)?,
            Event::BranchProblemFixed(e) => self.fixed(line, e)?,
            _ => return self.branch(line, event),
        }
        Some(())
    }

    /// What an event says of the branch itself, or of a call to the outside.
    fn branch(&mut self, line: &mut Line, event: &Event) -> Option<()> {
        match event {
            Event::BranchMoved(e) => {
                self.leads(line, e.lead_term)?;
                self.stands_at(line, &e.to_revision);
            }
            Event::LandingMissing(e) => {
                self.leads(line, e.lead_term)?;
                let change = Change::BranchHeld {
                    read: Rev::new(&e.branch_revision),
                    lacks: Rev::new(&e.missing_revision),
                };
                self.make(line, &change);
            }
            Event::MissingLandingRestored(e) => {
                self.leads(line, e.lead_term)?;
                line.doc.held.as_ref()?;
                self.make(line, &Change::BranchReleased);
                line.doc.named.accepts = None;
            }
            Event::MissingLandingAcceptRequested(e) => {
                line.doc.named.accepts = Some(Accepts {
                    revision: e.branch_revision.clone(),
                    lacked: e.missing_revision.clone(),
                });
            }
            Event::MissingLandingAccepted(e) => {
                self.leads(line, e.lead_term)?;
                line.doc.held.as_ref()?;
                let change = Change::BranchAccepted {
                    revision: Rev::new(&e.branch_revision),
                    lacked: Rev::new(&e.missing_revision),
                };
                self.make(line, &change);
                line.doc.named.accepts = None;
            }
            Event::BranchCreated(e) => {
                self.leads(line, e.lead_term)?;
                let change = Change::BranchCreated {
                    from: e.base_branch.clone(),
                    at: Rev::new(&e.revision),
                };
                self.make(line, &change);
                line.doc.named.deleted_at = None;
            }
            Event::BranchArchived(e) => {
                self.leads(line, e.lead_term)?;
                self.gone(line, &e.archive_ref);
            }
            Event::BranchDeleted(e) => {
                self.leads(line, e.lead_term)?;
                // One whose revision nobody read had nothing of its own.
                let read = line.doc.base.is_some();
                self.gone(line, "");
                let at = e.revision.as_deref().filter(|_| read);
                line.doc.named.deleted_at = at.map(Rev::new);
            }
            Event::ExternalCallStarted(e) => {
                use v8::ExternalCallStartedCallType as Type;
                self.leads(line, e.lead_term)?;
                let act = OpenAct {
                    id: e.call_id.clone(),
                    kind: match e.call_type {
                        Type::PushRef => ActKind::PushRef,
                        Type::StartWorkflow => ActKind::Dispatch,
                        Type::ReportCheck => ActKind::CheckRun,
                        Type::Comment => ActKind::Comment,
                        Type::SendReport => ActKind::Report,
                    },
                    target: Call {
                        target: e.target.clone(),
                        run: e.run_id.clone(),
                        from: e.from_revision.clone(),
                        to: e.to_revision.clone(),
                        aside: e.moved_to_ref.clone(),
                    }
                    .told(|run| Some(things::run_name(&run_of(line.doc.named.runs.get(run)?)))),
                };
                self.make(line, &Change::ActStarted(act));
            }
            Event::ExternalCallFinished(e) => {
                use v8::ExternalCallFinishedOutcome as Came;
                self.leads(line, e.lead_term)?;
                let open = &line.doc.open_acts;
                open.iter().find(|act| act.id == e.call_id)?;
                let came = ActCame {
                    result: match e.outcome {
                        Came::Done => ActResult::Done,
                        Came::Failed => ActResult::Failed,
                        Came::TimedOut => ActResult::TimedOut,
                        Came::Unknown => ActResult::Unknown,
                    },
                    why: e.error_message.clone(),
                    forge_id: e.created_id.clone(),
                };
                let act = e.call_id.clone();
                let sent = matches!(came.result, ActResult::Done | ActResult::Unknown);
                let job = open.iter().find(|open| open.id == act);
                let job = job.filter(|open| sent && open.kind == ActKind::Dispatch);
                let run = job.and_then(|open| wire::run_ref(open.target.rsplit_once(' ')?.1));
                let unanswered = came.why.clone();
                self.make(line, &Change::ActEnded { act, came });
                // From here on the job of a pool is awaited.
                if let Some(run) = run {
                    self.make(line, &Change::RunDispatched { run, unanswered });
                }
            }
            _ => return None,
        }
        Some(())
    }

    /// The branch is gone from its name, with all that waited there or was
    /// sent back. Its numbers and its terms go on.
    fn gone(&mut self, line: &mut Line, to: &str) {
        let left = line.subs.values().filter(|s| !s.state.ends());
        let mut all: BTreeSet<u64> = left.map(|s| s.id).collect();
        all.extend(line.doc.named.waiting.keys());
        for submission in all {
            let change = Change::Withdrawn {
                submission,
                by: crate::records::NOT_NEEDED.into(),
                handed_over_to: None,
            };
            self.make(line, &change);
        }
        self.make(line, &Change::BranchSetAside { to: to.into() });
        // What is known of the launches and the groups holds for a new branch of
        // this name too. A group that is not whole by now never will be.
        let mut before = std::mem::take(&mut line.doc.named);
        before.broken.extend(before.groups.into_keys());
        line.doc.named = super::Named {
            lead: before.lead,
            leases: before.leases,
            launches: before.launches,
            broken: before.broken,
            ..super::Named::default()
        };
    }

    /// The numbers of the submissions `ids`; those that no event brought go
    /// to `unknown`.
    fn after(&self, ids: &[String], unknown: &mut Vec<String>) -> Vec<u64> {
        let mut after = Vec::new();
        for id in ids {
            match (self.place.number)(id) {
                Some(number) => after.push(number),
                None => unknown.push(id.clone()),
            }
        }
        after
    }

    /// Checks of a run pass with nothing run, where nobody claimed it yet.
    fn skipped(&mut self, line: &mut Line, e: &v8::ChecksSkipped) -> Option<()> {
        self.leads(line, e.lead_term)?;
        let run = run_of(line.doc.named.runs.get(&e.run_id)?);
        let r = run_in(line, &run)?.clone();
        for change in super::super::runs::spared(line, &run, &r, &e.skipped_checks, self.by.at)? {
            self.make(line, &change);
        }
        Some(())
    }

    fn problem(&mut self, line: &mut Line, e: &v8::BranchProblemFound) -> Option<()> {
        self.leads(line, e.lead_term)?;
        let waits = e.waiting_submission_ids.iter();
        let submissions: Vec<u64> = waits.filter_map(|id| line.doc.named.number(id)).collect();
        let at = Rev::new(&e.branch_revision);
        let settings = matches!(e.reason, v8::BranchProblemFoundReason::SettingsInvalid);
        let check = e.check.clone().unwrap_or_default();
        let problems = &mut line.doc.named.problems;
        let stands = problems.iter().any(|p| p.id == e.problem_id);
        if !stands {
            problems.push(Problem {
                id: e.problem_id.clone(),
                settings,
                check: check.clone(),
                why: e.error_message.clone(),
            });
        }
        let change = match (settings, &line.doc.gate_held) {
            (true, None) => Change::GateHeld {
                entries: entries(line),
                combination: at,
                submissions,
            },
            (true, Some(_)) => Change::GateHoldChanged {
                at,
                entries: entries(line),
                submissions,
            },
            (false, _) if stands => {
                line.doc.key_held.as_mut()?.ids = submissions;
                return Some(());
            }
            (false, _) => Change::KeyHeld {
                check,
                file: e.file.clone().unwrap_or_default(),
                why: Words::read(&e.error_message),
                combination: at.clone(),
                on: at,
                submissions,
            },
        };
        self.make(line, &change);
        Some(())
    }

    fn fixed(&mut self, line: &mut Line, e: &v8::BranchProblemFixed) -> Option<()> {
        self.leads(line, e.lead_term)?;
        let problems = &mut line.doc.named.problems;
        let at = problems.iter().position(|p| p.id == e.problem_id)?;
        let gone = problems.remove(at);
        let revision = e.fixed_revision.as_ref().map(Rev::new);
        let left = entries(line);
        let change = match (gone.settings, &line.doc.gate_held) {
            (false, _) => Change::KeyHoldEnded {
                check: gone.check,
                revision,
            },
            (true, Some(hold)) if !left.is_empty() => Change::GateHoldChanged {
                at: hold.at.clone(),
                entries: left,
                submissions: hold.ids.clone(),
            },
            (true, _) => Change::GateHoldEnded {
                entries: vec![HeldEntry {
                    check: gone.check,
                    why: gone.why,
                }],
                revision,
            },
        };
        self.make(line, &change);
        Some(())
    }

    fn submitted(&mut self, line: &mut Line, e: &v8::WorkSubmitted) -> Option<()> {
        if (self.place.number)(&e.submission_id).is_some() {
            return None;
        }
        let submission = self.place.next;
        let mut unknown = Vec::new();
        let after = self.after(&e.land_after_submission_ids, &mut unknown);
        let size = usize::try_from(e.group_size).unwrap_or_default();
        let group = e.group_id.as_deref().filter(|_| size > 1);
        let first = group.map(|id| match line.doc.named.groups.get(id) {
            Some(group) => group.here.first().copied().unwrap_or(submission),
            None => submission,
        });
        let pull = e.pull_request.map(|n| format!("pull/{}", count(n)));
        let head = match pull {
            // One whose branch is not known is named by its number alone.
            Some(ref pull) => Some(&e.source_branch).filter(|b| *b != pull).cloned(),
            None => e.merges_base_branch.clone(),
        };
        let worktree = pull.unwrap_or_else(|| e.source_branch.clone());
        let attempt = u32::try_from(line.from_worktree(&worktree)).unwrap_or(u32::MAX);
        let new = NewSubmission {
            submission,
            id: e.submission_id.clone(),
            launch: e.launch_id.clone(),
            lease: e.lease_number.map(count),
            launch_event: e.launch_event_number.map(count),
            head: Rev::new(&e.head_revision),
            from: Submitter {
                agent: e.submitted_by.clone(),
                worktree,
                path: None,
                head,
                host: Some(e.host.clone()),
                session: None,
            },
            attempt: attempt.saturating_add(1),
            after,
            priority: e.priority,
            subject: e.title.clone(),
            group: first,
            trace: None,
            span: None,
            drive: e.drive_id.clone(),
            takes: e.merges_base_branch.clone(),
        };
        let lease = new.lease;
        let work = new.from.worktree.clone();
        self.make(line, &Change::Submitted(Box::new(new)));
        let came = Came {
            number: submission,
            id: &e.submission_id,
            launch: e.launch_id.as_deref(),
            lease,
            launched: e.drive_id.as_deref().zip(e.launch_event_number.map(count)),
            group: group.map(|id| (id, size)),
            unknown,
        };
        super::came(line, came);
        if let Some(waiting) = line.doc.named.waiting.get_mut(&submission) {
            use v8::WorkSubmittedPromotionPolicy as Policy;
            waiting.manual = matches!(e.promotion_policy, Policy::Manual);
        }
        // What was sent back has its end already, and goes once newer work of
        // the same place came: a pull request's of that pull request alone.
        let waiting = line.doc.named.waiting.get(&submission);
        if waiting.is_some_and(|w| !w.late && !w.broken) {
            for before in line.sent_back(&work) {
                self.goes(line, before, crate::records::RESUBMISSION);
            }
        }
        Some(())
    }

    /// `submission`, which was sent back, leaves by the word of `by`.
    fn goes(&mut self, line: &mut Line, submission: u64, by: &str) {
        let change = Change::Withdrawn {
            submission,
            by: by.into(),
            handed_over_to: None,
        };
        self.make(line, &change);
    }

    fn withdrawn(&mut self, line: &mut Line, e: &v8::SubmissionWithdrawn) -> Option<()> {
        self.leads(line, e.lead_term)?;
        let submission = line.doc.named.number(&e.submission_id)?;
        if lands(line, submission) {
            return None;
        }
        let asked = line.doc.named.waiting.get(&submission);
        let asked = asked.and_then(|w| w.asked_out.as_ref());
        let by = match e.reason {
            v8::SubmissionWithdrawnReason::Requested => asked.map(|a| a.by.clone()),
            v8::SubmissionWithdrawnReason::Replaced => None,
            v8::SubmissionWithdrawnReason::InvalidOrder => Some(NO_SUCH_ORDER.into()),
            v8::SubmissionWithdrawnReason::GroupIncomplete => Some(GROUP_BROKEN.into()),
            v8::SubmissionWithdrawnReason::NoLongerNeeded => Some(NOT_NEEDED.into()),
        };
        let change = Change::Withdrawn {
            submission,
            by: by.unwrap_or_else(|| crate::records::RESUBMISSION.into()),
            handed_over_to: None,
        };
        self.make(line, &change);
        line.doc.named.left(submission);
        Some(())
    }

    fn conflicted(&mut self, line: &mut Line, e: &v8::MergeConflictFound) -> Option<()> {
        self.leads(line, e.lead_term)?;
        let submission = line.doc.named.number(&e.submission_id)?;
        if lands(line, submission) {
            return None;
        }
        let with = e.conflicting_submission_ids.iter();
        let with = with.filter_map(|id| line.doc.named.number(id));
        let with: Vec<u64> = with.collect();
        if owed(line, &[submission]) || owed(line, &with) {
            return None;
        }
        self.stands_at(line, &e.branch_revision);
        let with = with.into_iter();
        let with = with.filter_map(|id| {
            let from = line.subs.get(&id)?.from.clone();
            Some(Contested { id, from })
        });
        let change = Change::Conflicted {
            submission,
            paths: e.conflicting_paths.clone(),
            with: with.collect(),
        };
        self.make(line, &change);
        Some(())
    }

    fn formed(&mut self, line: &mut Line, e: &v8::CombinationFormed) -> Option<()> {
        self.leads(line, e.lead_term)?;
        let submissions = numbers(line, &e.submission_ids)?;
        let kept_out = line.doc.named.kept_out();
        if submissions.is_empty()
            || submissions.iter().any(|id| kept_out.contains(id))
            || line.candidate(&e.combination_id).is_some()
        {
            return None;
        }
        self.stands_at(line, &e.branch_revision);
        // The newest combination of the same submissions counts.
        let same = line.doc.candidates.iter();
        let same = same.filter(|c| c.submissions == submissions);
        let same: Vec<String> = same.map(|c| c.id.clone()).collect();
        for combination in same {
            let why = Discard::Order;
            self.make(line, &Change::CombinationDropped { combination, why });
        }
        let change = Change::Combined {
            combination: e.combination_id.clone(),
            on: Rev::new(&e.branch_revision),
            revision: Rev::new(&e.combined_revision),
            submissions,
            every_check: false,
        };
        self.make(line, &change);
        Some(())
    }

    fn planned(&mut self, line: &mut Line, e: &v8::RunPlanned) -> Option<()> {
        self.leads(line, e.lead_term)?;
        let owner = e.combination_id.as_ref().or(e.check_request_id.as_ref())?;
        let of = line.owner(owner)?;
        let (run, asked) = (of.runs.len(), of.asked());
        if line.doc.named.runs.contains_key(&e.run_id) {
            return None;
        }
        let follows = e.retry_of_run_id.as_ref();
        let follows = follows.and_then(|id| line.doc.named.runs.get(id));
        let opened = SystemRun {
            system: e.platform.clone(),
            checks: e.checks.clone(),
            state: RunState::Open,
            place: None,
            run: None,
            no_replay: e.ignore_cache,
            declined: BTreeMap::new(),
            lost: None,
            opened: Some(e.at.clone()),
            claim: None,
            running: None,
            ended: None,
            closed: None,
            follows: follows.filter(|p| p.combination == *owner).map(|p| p.run),
            no_executor: false,
            counted: false,
        };
        // Nothing was wrong with the settings that a run was refused for, so
        // whoever refused them could not start it.
        let step = follows.and_then(|p| p.failed_step.clone());
        let refused = opened.follows.and_then(|n| {
            let before = of.runs.get(n)?;
            let end = before
                .ended
                .as_ref()
                .filter(|end| super::super::holds::unconfirmed(end))?;
            let words = end.settings.first()?.why.clone();
            let run = RunRef {
                owner: owner.clone(),
                run: n,
            };
            let none = super::super::checks::lost(&before.checks, &format!("{NOT_STARTED}{words}"));
            let failed = Change::StartFailed {
                run: run.clone(),
                host: starter(before.holder()?),
                failed: StartFailed {
                    step: step.unwrap_or_else(|| START.into()),
                    words,
                },
            };
            // Its end is read as that of the start that failed, from which
            // whoever had it waits.
            let ended = Box::new(super::super::checks::with_none(&none, self.by.at));
            Some([failed, Change::EndReadAgain { run, ended }])
        });
        let change = Change::RunOpened {
            owner: owner.clone(),
            opened: Box::new(opened),
        };
        self.make(line, &change);
        if e.runs_every_check {
            self.every_check(line, owner);
        }
        for change in refused.iter().flatten() {
            self.make(line, change);
        }
        let named = &mut line.doc.named;
        let planned = Planned {
            combination: owner.clone(),
            run,
            claim: None,
            every_check: e.runs_every_check,
            failed_step: None,
        };
        named.runs.insert(e.run_id.clone(), planned);
        let most = named.planned.entry(owner.clone()).or_default();
        *most = (*most).max(usize::try_from(e.planned_run_count).unwrap_or_default());
        let most = *most;
        let of_it = named.runs.values().filter(|p| p.combination == *owner);
        let whole = of_it.count() >= most;
        if asked && whole {
            // Each check that a run holds waits for its runs alone. One that
            // was asked for meanwhile waits for the lead, and so does one
            // whose old run failed, while this plan is another check's.
            let ask = line.doc.asked.iter_mut().find(|a| a.id == *owner)?;
            ask.error = None;
            let held = |c: &AskedCheck| {
                let goes = |r: &SystemRun| !r.state.done() && r.checks.contains(&c.check);
                ask.runs.iter().any(goes) || ask.holds_or_passed(&c.tasks)
            };
            let held: Vec<bool> = ask.checks.iter().map(held).collect();
            for (c, held) in ask.checks.iter_mut().zip(held) {
                c.wanted &= !held;
            }
        }
        Some(())
    }

    /// A check is asked for at a landed revision. One that a run holds still,
    /// or that passed, on each system that it ran on is not run again for it.
    /// One that failed on any is: whoever asks again wants to know whether it
    /// still does.
    fn asked(&mut self, line: &mut Line, e: &v8::CheckRequested) -> Option<()> {
        let check = e.check.as_ref()?;
        let revision = Rev::new(&e.revision);
        let asked = line.doc.asked.iter().find(|a| a.id == e.check_request_id);
        let named = [check.clone()];
        let tasks = match e.matching_checks.is_empty() {
            true => &named[..],
            false => &e.matching_checks[..],
        };
        // The branch's own list asks for it, at its newest merge alone: a
        // request of a lead that was replaced can come late.
        let listed = e.source_branch.as_ref() == Some(&e.branch);
        if listed && line.doc.merged.as_ref() != Some(&revision) {
            return None;
        }
        let held = asked.is_some_and(|a| match listed {
            true => a.holds_or_judged(tasks),
            false => a.holds_or_passed(tasks),
        });
        // What goes on for the list alone goes on for somebody else too.
        let joins = !listed && asked.is_some_and(|a| a.goes_with_the_list(check, tasks));
        if held && !listed && !joins {
            return None;
        }
        let change = Change::ChecksAsked {
            ask: e.check_request_id.clone(),
            revision,
            again: e.run_again == Some(true),
            checks: vec![AskedCheck {
                check: check.clone(),
                tasks: e.matching_checks.clone(),
                at: self.by.at.into(),
                by: e.requested_by.clone(),
                wanted: !held,
                listed,
                others: !listed,
            }],
        };
        self.make(line, &change);
        Some(())
    }

    /// What the combination changes could not be read.
    fn every_check(&mut self, line: &mut Line, combination: &str) {
        if line.candidate(combination).is_some_and(|c| !c.every_check) {
            let combination = combination.into();
            self.make(line, &Change::EveryCheck { combination });
        }
    }

    fn claimed(&mut self, line: &mut Line, e: &v8::RunClaimed) -> Option<()> {
        let planned = line.doc.named.runs.get(&e.run_id)?;
        let run = run_of(planned);
        let open = |r: &SystemRun| r.state == RunState::Open;
        if planned.claim.is_some() || !run_in(line, &run).is_some_and(open) {
            return None;
        }
        let change = Change::RunClaimed {
            run,
            by: match (&e.pool, e.pool_job_number) {
                (Some(pool), Some(n)) => {
                    let of = line.owner(&planned.combination)?;
                    wire::pool_claim(pool, count(n), &of.revision)
                }
                _ => e.host.clone(),
            },
            place: Some(place_of(&e.branch, &e.run_id)),
        };
        self.make(line, &change);
        if e.runs_every_check {
            let of = line.doc.named.runs.get(&e.run_id)?.combination.clone();
            self.every_check(line, &of);
        }
        let planned = line.doc.named.runs.get_mut(&e.run_id)?;
        planned.every_check |= e.runs_every_check;
        planned.claim = Some(Claimed {
            event: e.event_id.clone(),
            client: self.place.client.into(),
        });
        Some(())
    }

    /// The run that an end under the claim `claim` is of, where it is the
    /// first end of the claim that counts.
    fn ends(&self, line: &Line, run: &str, claim: &str) -> Option<(RunRef, Claimed)> {
        let planned = line.doc.named.runs.get(run)?;
        let claimed = planned.claim.clone().filter(|c| c.event == claim)?;
        let run = run_of(planned);
        let goes = run_in(line, &run).is_some_and(|r| !r.state.done());
        goes.then_some((run, claimed))
    }

    /// A part of the results of a run, which count once its end does.
    /// Who holds `run` starts runs again: its failures to start one are over.
    fn starts(&mut self, line: &mut Line, run: &RunRef) {
        let Some(r) = run_in(line, run) else {
            return;
        };
        let host = starter(r.holder().unwrap_or_default());
        let system = r.system.clone();
        let every = !host.starts_with("pool/");
        let of = |f: &crate::records::StartFailure| f.host == host && (every || f.system == system);
        if line.doc.start_failures.iter().any(of) {
            self.make(line, &Change::StartedAgain { host, system });
        }
    }

    fn recorded(&mut self, line: &mut Line, e: &v8::CheckResultsRecorded) -> Option<()> {
        let claim = e.claim_event_id.as_ref()?;
        self.ends(line, &e.run_id, claim)?;
        let part = e
            .check_results
            .iter()
            .filter_map(|c| serde_json::to_value(c).ok());
        let parts = &mut line.doc.named.parts;
        parts.entry(e.run_id.clone()).or_default().extend(part);
        Some(())
    }

    fn finished(&mut self, line: &mut Line, e: &v8::RunFinished) -> Option<()> {
        let (run, _) = self.ends(line, &e.run_id, &e.claim_event_id)?;
        let r = run_in(line, &run)?.clone();
        self.starts(line, &run);
        let results = super::results::all_of(line, e);
        line.doc.named.parts.remove(&e.run_id);
        // A part of the results is missing, so nothing of them is a pass.
        let whole = usize::try_from(e.check_result_count) == Ok(results.len());
        // A tag names checks that only the results tell.
        let every = r.checks.is_empty() || r.checks.iter().any(|c| c.starts_with('#'));
        let given = |c: &v8::RunFinishedCheckResultsItem| {
            every
                || r.checks.contains(&c.check)
                || c.cache_key.is_none()
                || gate_outcome(c) == CheckOutcome::Failed
        };
        let mut outcomes = BTreeMap::new();
        // A task that a check was failed by comes before it, and is no check
        // of the run itself.
        let depended = |c: &v8::RunFinishedCheckResultsItem| {
            let mut on = results.iter().flat_map(|r| &r.failed_dependencies);
            !r.checks.contains(&c.check)
                && matches!(gate_outcome(c), CheckOutcome::Failed)
                && on.any(|name| *name == c.check)
        };
        let dependencies = results.iter().filter(|c| depended(c));
        let mut failed: Vec<FailedTask> = dependencies
            .map(|c| failed_check(c, r.system.as_deref()))
            .collect();
        let passed = |c: &v8::RunFinishedCheckResultsItem| {
            gate_outcome(c) == CheckOutcome::Passed
                && matches!(c.outcome, v8::RunFinishedCheckResultsItemOutcome::Passed)
        };
        for c in results.iter().filter(|c| given(c) && !depended(c)) {
            let outcome = match gate_outcome(c) {
                CheckOutcome::Passed if !whole => CheckOutcome::None {
                    why: "a part of its run's results is missing".into(),
                },
                outcome => outcome,
            };
            if outcome == CheckOutcome::Failed {
                failed.push(failed_check(c, r.system.as_deref()));
            }
            outcomes.insert(c.check.clone(), outcome);
        }
        // A check that it was planned with, and that it says nothing of, has
        // no result.
        for check in &r.checks {
            let why = || "its run's end gives no result of it".to_string();
            let none = || CheckOutcome::None { why: why() };
            outcomes.entry(check.clone()).or_insert_with(none);
        }
        if !whole && outcomes.is_empty() {
            let why = "its run's results are missing".to_string();
            let every = super::super::checks::EVERY_CHECK.to_string();
            outcomes.insert(every, CheckOutcome::None { why });
        }
        // The job of a pool ran it where a job claimed it, and not the lead,
        // which says its end.
        let holder = r.holder().unwrap_or(&e.host);
        let unmeasured = super::results::Unmeasured::of(&e.run_id, self.place.files);
        for c in results.iter() {
            let figures = unmeasured.figures(c, holder);
            if let Some(change) = result_of(e, holder, c, figures, &run.owner, self.place.files) {
                self.make(line, &change);
            }
        }
        let unkept = results
            .iter()
            .filter(|c| c.not_counted_reason.as_deref() == Some("record_not_saved"));
        let unkept: Vec<NotRun> = unkept
            .map(|c| NotRun {
                task: c.check.clone(),
                reason: c.error_message.clone().unwrap_or_default(),
                key: c.cache_key.clone(),
                file: None,
            })
            .collect();
        if !unkept.is_empty() {
            let host = e.host.clone();
            self.make(line, &Change::ProofMissing { host, unkept });
        } else if results.iter().any(|c| !c.from_cache && passed(c)) {
            // The proof of a pass that ran was kept.
            let host = e.host.clone();
            self.make(line, &Change::ProofKept { host });
        }
        let mut not_run = not_run(&outcomes);
        // A signer whose results do not count ran them all the same.
        not_run.retain(|n| {
            let said = results.iter().find(|c| c.check == n.task);
            said.and_then(|c| c.not_counted_reason.as_deref()) != Some("untrusted_signer")
        });
        for n in &mut not_run {
            let said = results.iter().find(|c| c.check == n.task);
            n.key = said.and_then(|c| c.cache_key.clone());
        }
        // A tag is named for a run that says nothing of any task.
        let names_a_task = not_run.iter().any(|n| !n.task.starts_with('#'));
        not_run.retain(|n| {
            !names_a_task || !n.task.starts_with('#') || n.reason != crate::verdict::NO_OUTCOME
        });
        let named_run = run.clone();
        // Where nothing failed and a planned check is missing, the end counts
        // toward the bound, whatever it says of that.
        let missing = |check: &String| {
            let said = results.iter().find(|c| c.check == *check);
            said.is_none_or(|c| {
                let none = v8::RunFinishedCheckResultsItemOutcome::NoResult;
                std::mem::discriminant(&c.outcome) == std::mem::discriminant(&none) || is_unkept(c)
            })
        };
        let missing = !whole || r.checks.iter().any(missing);
        let counts = e.counts_toward_retry_limit || failed.is_empty() && !e.timed_out && missing;
        if counts || !not_run.is_empty() {
            let change = Change::RunLost {
                run: run.clone(),
                lost: LostRun {
                    host: e.host.clone(),
                    system: r.system.clone(),
                    not_run,
                },
                counts,
            };
            self.make(line, &change);
        }
        let never_cached = results.iter().filter(|c| c.never_cached);
        let unproven = |c: &&v8::RunFinishedCheckResultsItem| {
            matches!(outcomes.get(&c.check), Some(CheckOutcome::Unproven))
        };
        let unproven = results.iter().filter(unproven).map(|c| UnprovenKey {
            task: c.check.clone(),
            key: c.cache_key.clone().unwrap_or_default(),
            why: c.error_message.clone().unwrap_or_default(),
        });
        let unproven: Vec<UnprovenKey> = unproven.collect();
        let none = outcomes.values().find_map(|o| match o {
            CheckOutcome::None { why } => Some(why.clone()),
            _ => None,
        });
        let ended = Ended {
            why: none.or_else(|| unproven.first().map(|u| u.why.clone())),
            timed_out: e.timed_out,
            never_cached: never_cached.map(|c| c.check.clone()).collect(),
            files_pushed: e.files_pushed,
            ..self.end(outcomes)
        };
        let detail = RunDetail {
            took_ms: e.duration_ms.map(count),
            estimate_ms: e.estimated_duration_ms.map(count),
            ..RunDetail::default()
        };
        let kept_out = results.iter().filter(|c| is_kept_out(c));
        let detail = Detail {
            system: e.platform.clone(),
            said: detail,
            kept_out: kept_out.map(|c| c.check.clone()).collect(),
            refusals_unread: e.executor_report_error_message.clone(),
            refused: e.executor_refusal.clone(),
        };
        let detail = detail.says().then_some(detail);
        let change = Change::RunEnded {
            run,
            ended: Box::new(ended),
            failed: failed.clone(),
            output: None,
            // Its checkout is the business of the computer that has it.
            left: false,
            read: Some(Box::new(RunRead {
                detail: detail.map(Box::new),
                unproven,
                quarantine_unread: e.quarantine_list_error_message.clone(),
                ..RunRead::default()
            })),
            page: e.pool_job_url.clone(),
        };
        let printed = printed(&e.output_sha256, &e.file_host);
        self.make_printing(line, &change, printed);
        let said = failed;
        // What its end says of each check that failed.
        let of_run = line.failed_mut(&named_run.owner, named_run.run);
        for f in of_run.into_iter().flatten().rev().take(said.len()) {
            if let Some(said) = said.iter().find(|s| s.task == f.task) {
                f.hash.clone_from(&said.hash);
                f.unsigned.clone_from(&said.unsigned);
                f.not_run.clone_from(&said.not_run);
                f.failed_by.clone_from(&said.failed_by);
            }
        }
        // Which file each check lacks, for the lead to hold the branch on. The
        // change that says what did not run has no place for it.
        let r = super::super::record::run_of(line, &named_run).map(|(_, r)| r);
        let lost = r.and_then(|r| r.lost.as_mut());
        for n in lost.into_iter().flat_map(|l| &mut l.not_run) {
            let said = results.iter().find(|c| c.check == n.task);
            n.file = said.and_then(|c| c.missing_input_file.clone());
        }
        Some(())
    }

    fn lost(&mut self, line: &mut Line, e: &v8::RunLost) -> Option<()> {
        let (run, claim) = self.ends(line, &e.run_id, &e.claim_event_id)?;
        match e.lead_term {
            Some(term) => self.leads(line, term)?,
            // Without a term only the host that claimed the run says it, by its
            // name where its store was made anew since.
            None => {
                let by = run_in(line, &run)?.holder() == Some(e.host.as_str());
                (by || claim.client == self.place.client).then_some(())?
            }
        }
        let r = run_in(line, &run)?.clone();
        let why = e.error_message.clone();
        let why = why.unwrap_or_else(|| super::super::checks::LOST.into());
        // A step of its start that failed is no fault of its checks.
        let said = match &e.failed_step {
            // What a host lacks is said as it says it.
            Some(step) if step == StartFailed::EXECUTOR => why.clone(),
            Some(step) if step == StartFailed::DISPATCH => {
                format!("the forge refused its dispatch: {why}")
            }
            Some(_) if !why.starts_with(NOT_STARTED) => format!("{NOT_STARTED}{why}"),
            None if matches!(e.reason, v8::RunLostReason::PushFailed) => {
                format!("{PUSH_FAILED}{why}")
            }
            _ => why.clone(),
        };
        let not_run = super::super::checks::lost(&r.checks, &said);
        let holder = r.holder().unwrap_or(&e.host).to_string();
        let lost = |counts| Change::RunLost {
            run: run.clone(),
            lost: LostRun {
                host: holder.clone(),
                system: r.system.clone(),
                not_run: not_run.clone(),
            },
            counts,
        };
        match e.reason {
            v8::RunLostReason::NotStarted => {
                // One that its host had no room for is recorded as nothing.
                if e.failed_step.is_some() && !e.settings_refused {
                    self.make(line, &lost(false));
                }
                // Whose fault a refusal of the settings is, the lead's own
                // reading says. Where no step failed, as where the host had no
                // room, it is nobody's.
                let step = e.failed_step.clone().filter(|_| !e.settings_refused);
                if let Some(step) = step {
                    let change = Change::StartFailed {
                        run: run.clone(),
                        host: starter(&holder),
                        failed: StartFailed {
                            step,
                            words: why.clone(),
                        },
                    };
                    self.make(line, &change);
                }
            }
            v8::RunLostReason::ExecutorStopped
            | v8::RunLostReason::ResultRefused
            | v8::RunLostReason::PushFailed => {
                // A run of a pool that was lost had started. A job that says
                // nothing of its run is a claim that lapsed.
                if wire::pool_job(&holder).is_some() {
                    self.starts(line, &run);
                }
                self.make(line, &lost(true));
            }
            v8::RunLostReason::HostWentSilent => {
                let change = Change::ClaimLapsed {
                    run: run.clone(),
                    host: holder.clone(),
                };
                self.make(line, &change);
            }
        }
        let outcomes = not_run.iter().map(|n| {
            let why = n.reason.clone();
            (n.task.clone(), CheckOutcome::None { why })
        });
        let mut ended = Ended {
            why: Some(said),
            ..self.end(outcomes.collect())
        };
        if e.settings_refused {
            if let Some(planned) = line.doc.named.runs.get_mut(&e.run_id) {
                planned.failed_step.clone_from(&e.failed_step);
            }
            ended.settings.push(SettingsRefusal {
                file: String::new(),
                line: None,
                gate: None,
                entry: None,
                why: why.clone(),
                rule: None,
                sluice: None,
            });
        }
        let mut change = end_of(run, ended, Vec::new());
        if let Change::RunEnded { page, .. } = &mut change {
            page.clone_from(&e.pool_job_url);
        }
        self.make_printing(line, &change, printed(&e.output_sha256, &e.file_host));
        Some(())
    }

    /// An end with these outcomes, now.
    fn end(&self, outcomes: BTreeMap<String, CheckOutcome>) -> Ended {
        Ended {
            at: self.by.at.into(),
            outcomes,
            timed_out: false,
            why: None,
            untaken: false,
            never_cached: Vec::new(),
            settings: Vec::new(),
            unproven: Vec::new(),
            quarantine_unread: None,
            files_pushed: None,
        }
    }

    fn failed(&mut self, line: &mut Line, e: &v8::CombinationFailed) -> Option<()> {
        self.leads(line, e.lead_term)?;
        let c = line.candidate(&e.combination_id)?;
        if c.state.failed() || !bears_out(c, e) {
            return None;
        }
        let known = |check: &&String| c.failed.iter().any(|f| f.task == **check);
        let failed = e.failed_checks.iter().filter(|c| !known(c));
        let why = |check: &str| {
            let ends = c.runs.iter().rev().filter_map(|r| r.ended.as_ref());
            let none = ends
                .into_iter()
                .find_map(|end| match end.outcomes.get(check) {
                    Some(CheckOutcome::None { why }) => Some(why.clone()),
                    _ => None,
                });
            none.unwrap_or_else(|| super::super::checks::NO_END.into())
        };
        let mut failed: Vec<FailedTask> = failed
            .map(|check| FailedTask {
                not_run: (check != SETTINGS_CHECK).then(|| why(check)),
                ..bare(check)
            })
            .collect();
        let settings = line.doc.named.settings.get(&e.combination_id);
        if let Some(faults) = settings {
            failed.retain(|f| f.task != SETTINGS_CHECK);
            failed.push(FailedTask::settings_check(faults.clone()));
        }
        failed.extend(e.unsigned_checks.iter().map(|check| FailedTask {
            unsigned_pass: Some("no signature bears its pass out".into()),
            ..bare(check)
        }));
        let result = match e.reason {
            _ if !e.blames_submission => CandidateState::NotPassed,
            v8::CombinationFailedReason::TimedOut => CandidateState::TimedOut,
            _ => CandidateState::Failed,
        };
        let change = Change::Judged(Box::new(Judged {
            combination: e.combination_id.clone(),
            result,
            failed,
            window: usize::try_from(e.max_parallel_combinations).unwrap_or(usize::MAX),
            no_host: matches!(e.reason, v8::CombinationFailedReason::NoHost),
        }));
        let waits = matches!(e.reason, v8::CombinationFailedReason::NoHost);
        let (submissions, systems) = (c.submissions.clone(), open_systems(c));
        let open = c.runs.iter().enumerate();
        let open = open.filter(|(_, r)| r.state == RunState::Open);
        let open: Vec<(RunRef, Vec<NotRun>, String)> = open
            .map(|(run, r)| {
                let owner = c.id.clone();
                let why = match r.declined.is_empty() {
                    false => super::super::checks::waited_for(&r.declined),
                    true => super::super::checks::NO_LIVE_HOST.into(),
                };
                let none = super::super::checks::lost(&r.checks, &why);
                (RunRef { owner, run }, none, why)
            })
            .collect();
        if waits {
            line.doc.named.untaken(submissions, systems, &e.at);
        }
        for (run, none, why) in open.into_iter().filter(|_| waits) {
            let outcomes = none.iter().map(|n| {
                let why = n.reason.clone();
                (n.task.clone(), CheckOutcome::None { why })
            });
            let ended = Ended {
                why: Some(why),
                untaken: true,
                ..self.end(outcomes.collect())
            };
            self.make(line, &end_of(run, ended, Vec::new()));
        }
        self.make(line, &change);
        // Nobody is blamed for it, so it has its end here.
        if !e.blames_submission {
            let (combination, why) = (e.combination_id.clone(), Discard::Order);
            self.make(line, &Change::CombinationDropped { combination, why });
        }
        Some(())
    }

    fn rejected(&mut self, line: &mut Line, e: &v8::SubmissionRejected) -> Option<()> {
        self.leads(line, e.lead_term)?;
        let submission = line.doc.named.number(&e.submission_id)?;
        let c = line.candidate(&e.combination_id)?;
        if !c.state.failed() || c.newest() != submission || lands(line, submission) {
            return None;
        }
        // A request, or newer work, that came before it goes first.
        if owed(line, &c.submissions) {
            return None;
        }
        let widest = line.doc.window == 0;
        let change = Change::Blamed {
            submission,
            combination: e.combination_id.clone(),
        };
        self.make(line, &change);
        // A branch that has judged none is at its widest until one passes.
        if widest {
            line.doc.window = 0;
        }
        Some(())
    }

    fn landing(&mut self, line: &mut Line, e: &v8::LandingStarted) -> Option<()> {
        self.leads(line, e.lead_term)?;
        let from = Rev::new(&e.from_revision);
        if line.doc.landing.is_some() || line.doc.base.as_ref() != Some(&from) {
            return None;
        }
        let beside = e.commits.iter().all(|c| c.combination_id.is_none());
        if beside && !line.doc.verified {
            return None;
        }
        let mut commits = Vec::new();
        let mut deepest = None;
        for c in &e.commits {
            let id = line.doc.named.number(&c.submission_id)?;
            // A request, or newer work, that came before it goes first.
            let waiting = line.doc.named.waiting.get(&id)?;
            if waiting.owed() || waiting.manual {
                return None;
            }
            if beside {
                commits.push(LandingCommitRecord {
                    id,
                    commit: Rev::new(&c.landed_revision),
                    tested: Rev::new(&c.landed_revision),
                });
                continue;
            }
            let tested = line.candidate(c.combination_id.as_ref()?)?;
            if tested.on != from || tested.state.failed() {
                return None;
            }
            deepest = Some((tested.ran as u64, tested.replayed as u64));
            commits.push(LandingCommitRecord {
                id,
                commit: Rev::new(&c.landed_revision),
                tested: tested.revision.clone(),
            });
        }
        let to = Rev::new(&e.to_revision);
        // What lands last is what was tested whole. What no check reads is
        // covered by the verdict that covers the branch.
        let covering = match beside {
            true => line.doc.covered_by.clone()?,
            false => {
                let last = line.candidate(e.commits.last()?.combination_id.as_ref()?)?;
                if last.state != CandidateState::Passed {
                    return None;
                }
                let (ran, replayed) = deepest?;
                CoveringVerdict {
                    at: to.clone(),
                    result: "passed".into(),
                    ran,
                    replayed,
                }
            }
        };
        let intent = LandingIntent {
            ids: commits.iter().map(|c| c.id).collect(),
            from,
            covering: Some(covering),
            to,
            commits,
            beside,
            refused: None,
        };
        self.make(line, &Change::LandingStarted(Box::new(intent)));
        line.doc.named.landing = Some(e.landing_id.clone());
        Some(())
    }

    fn landed(&mut self, line: &mut Line, e: &v8::LandingCompleted) -> Option<()> {
        self.leads(line, e.lead_term)?;
        let landing = open_landing(line, &e.landing_id)?;
        line.doc.named.before = Some(landing.from.0.clone());
        let change = Change::Landed(Box::new(Landed {
            commits: landing.commits,
            from: landing.from,
            to: landing.to,
            beside: landing.beside,
            covering: landing.covering,
        }));
        self.make(line, &change);
        line.doc.named.landing = None;
        Some(())
    }

    fn cancelled(&mut self, line: &mut Line, e: &v8::LandingCancelled) -> Option<()> {
        self.leads(line, e.lead_term)?;
        open_landing(line, &e.landing_id)?;
        let found = e.branch_revision.as_ref().map(Rev::new);
        let why = match e.reason {
            v8::LandingCancelledReason::BranchMoved => WhyDropped::Moved { found },
            v8::LandingCancelledReason::CommitUnavailable => WhyDropped::Lost,
            v8::LandingCancelledReason::SubmissionLeft => WhyDropped::Left,
        };
        self.make(line, &Change::LandingDropped(why));
        line.doc.named.landing = None;
        if let Some(found) = &e.branch_revision {
            self.stands_at(line, found);
        }
        Some(())
    }

    /// What no event says since the events before give it: a combination has
    /// passed once each of its planned runs ended and passed, and one that
    /// holds work which waits no more, or stands on a commit that the branch
    /// is past, is the queue's no more.
    fn follows(&mut self, line: &mut Line) {
        let named = &line.doc.named;
        let passed = line.doc.candidates.iter().filter(|c| {
            let planned = named.planned.get(&c.id).copied().unwrap_or_default();
            let here = named.runs.values().filter(|p| p.combination == c.id);
            let read = read_runs(&c.runs, true);
            let ended = !read.waiting && !read.failed && !read.timed_out && !read.untaken;
            c.state.under_test() && planned > 0 && here.count() >= planned && ended
        });
        let passed: Vec<String> = passed.map(|c| c.id.clone()).collect();
        for combination in passed {
            let window = line.doc.window;
            let change = Change::Judged(Box::new(Judged {
                combination,
                result: CandidateState::Passed,
                failed: Vec::new(),
                window: if window == 0 { 0 } else { window + 1 },
                no_host: false,
            }));
            self.make(line, &change);
        }
        let waits = |id: &u64| {
            let s = line.subs.get(id);
            s.is_some_and(|s| !s.state.is_out())
        };
        let gone =
            line.doc.candidates.iter().filter(|c| {
                Some(&c.on) != line.doc.base.as_ref() || !c.submissions.iter().all(waits)
            });
        let gone: Vec<String> = gone.map(|c| c.id.clone()).collect();
        for combination in gone {
            let why = Discard::Left;
            self.make(line, &Change::CombinationDropped { combination, why });
        }
    }
}

/// The name of the place that a computer makes the run `id` of `branch` in. No
/// event says it, and it is the same however the claims are ordered.
fn place_of(branch: &str, id: &str) -> String {
    // The end of an id is what differs most between two of one time.
    let from = id.len().saturating_sub(12);
    format!("sluice/try/{branch}/{}", id.get(from..).unwrap_or(id))
}

/// The submission `id`, where it was sent back and stays for its submitter to
/// read.
fn sent_back(line: &Line, id: &str) -> Option<u64> {
    let mut all = line.subs.values();
    let found = all.find(|s| s.uid.as_deref() == Some(id) && s.state.is_sent_back());
    found.map(|s| s.id)
}

/// Forgets the names of what waits no more.
fn forget(line: &mut Line) {
    let subs = &line.subs;
    let candidates = &line.doc.candidates;
    let named = &mut line.doc.named;
    let waits = |id: &u64| subs.get(id).is_some_and(|s| !s.state.is_out());
    named.waiting.retain(|id, _| waits(id));
    let asked = &line.doc.asked;
    let stands =
        |id: &str| candidates.iter().any(|c| c.id == id) || asked.iter().any(|a| a.id == id);
    named.runs.retain(|_, p| stands(&p.combination));
    named.planned.retain(|id, _| stands(id));
    let runs = &named.runs;
    named.parts.retain(|id, _| runs.contains_key(id));
    let open = &line.doc.open_acts;
    let mut causes = std::mem::take(&mut named.causes);
    causes.keep(|id| {
        stands(id)
            || named.runs.contains_key(id)
            || named.waiting.values().any(|w| w.id == id)
            || named.landing.as_deref() == Some(id)
            || open.iter().any(|act| act.id == id)
    });
    named.causes = causes;
    named.settings.retain(|id, _| stands(id));
    let passed = |of: &[u64]| {
        let mut all = candidates.iter();
        all.any(|c| c.state == CandidateState::Passed && c.submissions == of)
    };
    let waiting = &named.waiting;
    let queued = |of: &[u64]| of.iter().all(|id| waiting.contains_key(id));
    named
        .again
        .retain(|a| queued(&a.submissions) && !passed(&a.submissions));
}

/// The first request to change the order of `submission` has its answer.
fn answered(line: &mut Line, submission: u64) {
    if let Some(waiting) = line.doc.named.waiting.get_mut(&submission) {
        if !waiting.reorder.is_empty() {
            waiting.reorder.remove(0);
        }
    }
}

/// What the branch waits for of its own settings.
fn entries(line: &Line) -> Vec<HeldEntry> {
    let problems = line.doc.named.problems.iter().filter(|p| p.settings);
    let entry = |p: &Problem| HeldEntry {
        check: p.check.clone(),
        why: p.why.clone(),
    };
    problems.map(entry).collect()
}

/// Whether the lead owes one of `submissions` an answer.
fn owed(line: &Line, submissions: &[u64]) -> bool {
    let waiting = &line.doc.named.waiting;
    let owed = |id: &u64| waiting.get(id).is_some_and(|w| w.owed());
    submissions.iter().any(owed)
}

/// The landing of `line` where it is `id` and has no end.
fn open_landing(line: &Line, id: &str) -> Option<LandingIntent> {
    let open = line.doc.named.landing.as_deref() == Some(id);
    line.doc.landing.clone().filter(|_| open)
}

/// The submission is in a landing that has no end, so nothing else ends it.
fn lands(line: &Line, submission: u64) -> bool {
    let landing = line.doc.landing.as_ref();
    landing.is_some_and(|l| l.ids.contains(&submission))
        || line.subs.get(&submission).map(|s| s.state) == Some(State::Landing)
}

/// The numbers of the submissions `ids`; none where one of them waits no
/// more.
fn numbers(line: &Line, ids: &[String]) -> Option<Vec<u64>> {
    ids.iter().map(|id| line.doc.named.number(id)).collect()
}

fn run_of(planned: &Planned) -> RunRef {
    RunRef {
        owner: planned.combination.clone(),
        run: planned.run,
    }
}

fn run_in<'l>(line: &'l Line, run: &RunRef) -> Option<&'l SystemRun> {
    let mut all = line.runs();
    let found = all.find(|(owner, i, _)| *owner == run.owner && *i == run.run);
    found.map(|(_, _, r)| r)
}

/// Whether the ends that count still bear the failure `e` of `c` out. The end
/// that its writer read can have been passed over since.
fn bears_out(c: &crate::records::Candidate, e: &v8::CombinationFailed) -> bool {
    let read = read_runs(&c.runs, true);
    match e.reason {
        v8::CombinationFailedReason::ChecksFailed => read.failed || !e.unsigned_checks.is_empty(),
        v8::CombinationFailedReason::TimedOut => read.timed_out,
        v8::CombinationFailedReason::NoResult if e.blames_submission => {
            let bound = super::super::checks::NOT_RUN_BOUND;
            let row = |(n, ..): &(usize, _, _)| super::super::checks::in_a_row(&c.runs, *n);
            read.follow.iter().any(|last| row(last) >= bound)
        }
        // A host took it before the lead said that none can.
        v8::CombinationFailedReason::NoHost => {
            let taken = |r: &&SystemRun| r.state.held();
            !c.runs.iter().any(|r| taken(&r)) && !open_systems(c).is_empty()
        }
        _ => true,
    }
}

/// The system of each run of `c` that no host has taken.
fn open_systems(c: &crate::records::Candidate) -> BTreeSet<Option<String>> {
    let open = c.runs.iter().filter(|r| r.state == RunState::Open);
    open.map(|r| r.system.clone()).collect()
}

/// Who starts the runs that `holder` holds: the host, or the pool.
fn starter(holder: &str) -> String {
    match wire::pool_job(holder) {
        Some((pool, _)) => format!("pool/{pool}"),
        None => holder.into(),
    }
}

fn end_of(run: RunRef, ended: Ended, failed: Vec<FailedTask>) -> Change {
    Change::RunEnded {
        run,
        ended: Box::new(ended),
        failed,
        output: None,
        // Its checkout is the business of the computer that has it.
        left: false,
        read: None,
        page: None,
    }
}

/// Each check of `outcomes` with no outcome, with why.
fn not_run(outcomes: &BTreeMap<String, CheckOutcome>) -> Vec<NotRun> {
    let none = outcomes.iter().filter_map(|(task, outcome)| match outcome {
        CheckOutcome::None { why } => Some(NotRun {
            task: task.clone(),
            reason: why.clone(),
            key: None,
            file: None,
        }),
        _ => None,
    });
    none.collect()
}

/// What the gate reads `c` as.
fn gate_outcome(c: &v8::RunFinishedCheckResultsItem) -> CheckOutcome {
    use v8::RunFinishedCheckResultsItemOutcomeForGate as Gate;
    match (&c.outcome_for_gate, c.not_counted_reason.as_deref()) {
        (Gate::Failed, _) => CheckOutcome::Failed,
        (_, Some("unverified_cache_entry")) => CheckOutcome::Unproven,
        (_, Some("record_not_saved")) if c.from_cache => CheckOutcome::Unproven,
        (Gate::Passed, None) => CheckOutcome::Passed,
        (_, reason) => CheckOutcome::None {
            why: match (&c.error_message, reason) {
                (Some(why), _) => why.clone(),
                (None, Some("untrusted_signer")) => "the gate trusts no signer of it".into(),
                (None, Some(_)) => "its record was not saved".into(),
                (None, None) => super::super::checks::NO_END.into(),
            },
        },
    }
}

/// A failed check that nothing more is known of.
fn bare(check: &str) -> FailedTask {
    FailedTask {
        task: check.into(),
        hash: String::new(),
        log: None,
        flaky: None,
        system: None,
        not_run: None,
        failed_by: Vec::new(),
        failed_by_left_out: 0,
        unsigned: None,
        unsigned_pass: None,
        settings: Vec::new(),
    }
}

fn failed_check(c: &v8::RunFinishedCheckResultsItem, system: Option<&str>) -> FailedTask {
    FailedTask {
        hash: c.cache_key.clone().unwrap_or_default(),
        system: system.map(str::to_string),
        failed_by: c.failed_dependencies.clone(),
        // Words beside a key say why the key does not count, and without one
        // why the check has no result.
        unsigned: c.error_message.clone().filter(|_| c.cache_key.is_some()),
        not_run: c
            .error_message
            .clone()
            .filter(|_| c.cache_key.is_none() && !is_kept_out(c)),
        ..bare(&c.check)
    }
}

/// What the test report of `c` said.
fn tests_of(c: &v8::RunFinishedCheckResultsItem, files: &dyn Files) -> Option<TaskTests> {
    Some(match super::results::tests_of(c, files)? {
        RecordedTests::Unread { why } => TaskTests::Unread { why },
        RecordedTests::Read { failed, flaky } => TaskTests::Read {
            failed,
            flaky,
            passed: Vec::new(),
        },
    })
}

/// The file of what a run printed, `digest`, which `host` keeps.
fn printed(digest: &Option<String>, host: &Option<String>) -> Option<form::FileOrNoneInner> {
    digest.as_ref().map(|digest| form::FileOrNoneInner {
        digest: form::Digest(digest.clone()),
        host: form::NameOrNone(host.clone()),
    })
}

/// The runner keeps it out of its CI mode, so it never ran, and the gate reads
/// it as failed.
fn is_kept_out(c: &v8::RunFinishedCheckResultsItem) -> bool {
    use v8::{
        RunFinishedCheckResultsItemOutcome as Said,
        RunFinishedCheckResultsItemOutcomeForGate as Gate,
    };
    matches!(
        (&c.outcome, &c.outcome_for_gate),
        (Said::NoResult, Gate::Failed)
    )
}

/// It passed, and its host kept no record of that, so nothing is recorded
/// under its key.
pub(super) fn is_unkept(c: &v8::RunFinishedCheckResultsItem) -> bool {
    !c.from_cache && c.not_counted_reason.as_deref() == Some("record_not_saved")
}

/// The result of `c`, which `holder` ran, under its key, for a check that has
/// one.
fn result_of(
    e: &v8::RunFinished,
    holder: &str,
    c: &v8::RunFinishedCheckResultsItem,
    figures: CheckFigures,
    owner: &str,
    files: &dyn Files,
) -> Option<Change> {
    use v8::RunFinishedCheckResultsItemOutcome as Said;
    let outcome = match c.outcome {
        Said::Passed => Outcome::Pass,
        Said::Failed => Outcome::Fail,
        Said::NoResult => return None,
    };
    // Its key is not borne out, which its words say, so nothing is recorded
    // under it.
    if is_unkept(c) || matches!(gate_outcome(c), CheckOutcome::Failed) && c.error_message.is_some()
    {
        return None;
    }
    let number = |n: Option<i64>| n.map(count);
    let result = TaskResult {
        task: c.check.clone(),
        hash: c.cache_key.clone()?,
        outcome,
        source: match c.from_cache {
            true => Source::Replayed { from_run_at: None },
            false => Source::Ran {
                host: holder.into(),
            },
        },
        took_ms: number(c.duration_ms),
        attempts: c.attempt_count.and_then(|n| u32::try_from(n).ok()),
        tests: tests_of(c, files),
        figures,
    };
    let executor = super::results::executor_of(
        e.confinement.as_deref(),
        e.isolated_from_agents,
        (e.cpu_limit, e.memory_limit_bytes),
        e.network_access.as_deref(),
        e.docker_access,
        e.executor_grant.as_deref(),
    );
    Some(Change::ResultRecorded {
        owner: owner.into(),
        result: Box::new(result),
        executor: Box::new(executor),
        system: e.platform.clone(),
        signer: None,
    })
}
