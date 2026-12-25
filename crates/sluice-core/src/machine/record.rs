//! What each change does to today's records of a branch: the one place that
//! writes a decision into them. The function decides over the records as
//! this reads them back, so it reads its own changes as anyone reads them.

use std::collections::BTreeMap;

use super::checks::seconds_between;
use super::{Change, NewSubmission, RunRead, RunRef, Taken, WhyDropped};
use crate::line::Line;
use crate::records::{
    AskedChecks, Beside, BranchHold, Candidate, CandidateState, Claim, ConflictRecord, CopyBehind,
    DecidedRecord, Event, FailedRelease, GateHold, InStep, KeyHold, LandingIntent, LandingRefused,
    OutboxItem, OwedTake, QueueStep, RefusedWrite, RunState, SentBack, State, Submission,
    SystemRun, Tested, WayBack, Withdrawal, SUBMISSION_SCHEMA,
};
use crate::{proof, start_failures};
use sluice_seams::{Source, TaskLog};

/// Who writes a change, and when.
#[derive(Clone, Copy, Debug)]
pub(super) struct Writer<'a> {
    /// The time of the decision.
    pub at: &'a str,
    /// The host that made it.
    pub host: &'a str,
}

/// Write `change`, which `by` made, into `line`.
pub(super) fn apply(line: &mut Line, by: Writer<'_>, change: &Change) {
    let now = by.at;
    let by_host = by.host;
    match change {
        Change::Submitted(new) => submitted(line, now, new),
        Change::Withdrawn {
            submission,
            by,
            handed_over_to,
        } => {
            let s = line.sub_mut(*submission);
            s.state = State::Withdrawn;
            s.withdrawn = Some(Withdrawal {
                by: by.clone(),
                at: now.into(),
                handed_over_to: handed_over_to.clone(),
            });
            line.log(
                now,
                Event::Withdrawn {
                    id: *submission,
                    by: by.clone(),
                    handed_over_to: handed_over_to.clone(),
                },
            );
        }
        Change::Amended {
            submission,
            after,
            priority,
        } => {
            let s = line.sub_mut(*submission);
            s.after = after.clone();
            s.priority = *priority;
            line.log(
                now,
                Event::Amended {
                    id: *submission,
                    after: after.clone(),
                    priority: *priority,
                },
            );
        }
        Change::Conflicted {
            submission: id,
            paths,
            with,
        } => {
            let s = line.sub_mut(*id);
            s.state = State::Conflict;
            s.sent_back = Some(SentBack {
                name: WayBack::Conflicting,
                at: now.into(),
            });
            s.conflict = Some(ConflictRecord {
                paths: paths.clone(),
                with: with.clone(),
            });
            line.log(
                now,
                Event::Conflict {
                    id: *id,
                    paths: paths.clone(),
                    with: with.iter().map(|c| c.id).collect(),
                },
            );
            owe(
                line,
                *id,
                DecidedRecord::Conflict {
                    paths: paths.clone(),
                    with: with.clone(),
                },
            );
        }
        Change::Combined {
            combination,
            on,
            revision,
            submissions,
            every_check,
        } => {
            line.doc.next_candidate += 1;
            line.doc.candidates.push(Candidate {
                id: combination.clone(),
                on: on.clone(),
                submissions: submissions.clone(),
                revision: revision.clone(),
                state: CandidateState::Formed,
                runs: Vec::new(),
                opened: None,
                failed: Vec::new(),
                run_logs: Vec::new(),
                every_check: *every_check,
                ran: 0,
                replayed: 0,
                not_run_runs: 0,
                passed_at: None,
                carries: Vec::new(),
                not_asked: Vec::new(),
            });
        }
        Change::CombinationDropped { combination } => {
            let places = line
                .candidate(combination)
                .map(|c| places_left(c, by.host))
                .unwrap_or_default();
            line.doc.candidates.retain(|c| c.id != *combination);
            line.doc.release.extend(places);
        }
        Change::TestBegan {
            combination,
            every_check,
            runs,
            taken,
        } => test_began(line, by, combination, *every_check, runs, taken.as_ref()),
        Change::TestedAgain { combination } => {
            if let Some(c) = line.candidate_mut(combination) {
                c.state = CandidateState::Testing;
                c.passed_at = None;
            }
        }
        Change::NotAsked {
            combination,
            checks,
        } => {
            let Some(c) = line.candidate_mut(combination) else {
                return;
            };
            c.not_asked = checks.clone();
            let combination = c.revision.clone();
            line.log(
                now,
                Event::NotAsked {
                    combination,
                    checks: checks.clone(),
                },
            );
        }
        Change::EveryCheck { combination } => {
            if let Some(c) = line.candidate_mut(combination) {
                c.every_check = true;
            }
        }
        Change::RunNarrowed { run, checks } => {
            if let Some((_, r)) = run_of(line, run) {
                r.checks = checks.clone();
            }
        }
        Change::RunOpened { owner, opened } => {
            let Some(x) = line.owner_mut(owner) else {
                return;
            };
            // Why the run before it had no outcome goes with the run that
            // follows it.
            if let Some(before) = opened.follows.and_then(|i| x.runs.get_mut(i)) {
                before.lost = None;
            }
            x.runs.push(SystemRun::clone(opened));
            let run = x.runs.len() - 1;
            let combination = x.revision.clone();
            let system = opened.system.clone();
            line.log(
                now,
                Event::Opened {
                    combination,
                    system,
                    run,
                },
            );
        }
        Change::RunClaimed {
            run,
            by: holder,
            place,
        } => {
            let Some((combination, r)) = run_of(line, run) else {
                return;
            };
            r.state = RunState::Claimed;
            r.place = place.clone();
            r.claim = holder.as_deref().map(|h| Claim::new(h, now));
            let host = holder.as_deref().unwrap_or(by_host);
            r.declined.remove(host);
            let system = r.system.clone();
            if place.is_some() {
                line.doc.next_place += 1;
            }
            // A pool's claim is said once its job is started.
            if host.starts_with("pool/") {
                return;
            }
            line.log(
                now,
                Event::Claimed {
                    combination: combination.clone(),
                    system,
                    host: host.into(),
                    unanswered: None,
                },
            );
            // The branch's lead says what it tests; another host's claim is
            // said by itself.
            let leads = line.doc.lead.as_deref().is_none_or(|l| l == by_host);
            let tested = line.candidate(&run.owner).filter(|_| leads);
            if let (Some(c), Some(place)) = (tested, place) {
                let submissions = c.submissions.clone();
                line.log(
                    now,
                    Event::Testing {
                        combination,
                        submissions,
                        place: place.clone(),
                    },
                );
            }
        }
        Change::RunDispatched { run, unanswered } => {
            let Some((combination, r)) = run_of(line, run) else {
                return;
            };
            let Some(claim) = r.claim.as_mut() else {
                return;
            };
            claim.dispatched = Some(now.into());
            let (host, system) = (claim.by.clone(), r.system.clone());
            line.log(
                now,
                Event::Claimed {
                    combination,
                    system,
                    host,
                    unanswered: unanswered.clone(),
                },
            );
        }
        Change::RunStarted { run, handle, since } => {
            let Some((combination, r)) = run_of(line, run) else {
                return;
            };
            r.state = RunState::Running;
            r.run = handle.clone();
            r.running = Some(since.clone());
            let system = r.system.clone();
            // How long a pool took from its dispatch to the start is kept
            // for its usual start.
            let waited = r.claim.as_ref().and_then(|k| {
                let pool = start_failures::pool_of(&k.by)?;
                let at = k.dispatched.as_deref()?;
                Some((pool, seconds_between(at, since)?))
            });
            if let Some((pool, waited)) = waited {
                let pool = pool.trim_start_matches("pool/");
                line.doc
                    .note_pool_start(pool, waited.max(0.0).round() as u64);
            }
            line.log(
                now,
                Event::Running {
                    combination,
                    system,
                    run: run.run,
                },
            );
        }
        Change::RunEnded {
            run,
            ended,
            failed,
            log,
            left,
            lost,
            read,
        } => {
            if let Some(read) = read {
                read_said(line, by, run, read);
            }
            line.add_failed(&run.owner, run.run, failed.clone());
            if let Some(log) = log {
                line.add_run_log(&run.owner, run.run, log.clone());
            }
            // A run that decided nothing counts on each submission it held.
            line.count_no_outcome(&run.owner, ended);
            let Some((combination, r)) = run_of(line, run) else {
                return;
            };
            r.state = RunState::Ended;
            r.ended = Some(ended.as_ref().clone());
            r.lost = lost.clone();
            if !left {
                r.place = None;
            }
            let system = r.system.clone();
            line.log(
                now,
                Event::Ended {
                    combination,
                    system,
                    run: run.run,
                    why: ended.why.clone(),
                },
            );
            // With no checkout to let go, nothing of it is left to do.
            if !left {
                closed(line, now, run);
            }
        }
        Change::EndCounted { owner } => {
            if let Some(x) = line.owner_mut(owner) {
                *x.not_run_runs += 1;
            }
        }
        Change::ResultRecorded { owner, result } => {
            let Some(combination) = line.owner(owner).map(|x| x.revision) else {
                return;
            };
            let (task, hash) = (result.task.clone(), result.hash.clone());
            let event = match &result.source {
                Source::Ran { host } => Event::Ran {
                    combination,
                    task,
                    hash,
                    outcome: result.outcome,
                    host: host.clone(),
                },
                Source::Replayed { from_run_at } => Event::Replayed {
                    combination,
                    task,
                    hash,
                    outcome: result.outcome,
                    from_run_at: from_run_at.clone(),
                },
            };
            line.log(now, event);
        }
        Change::ProofMissing { host, unkept } => {
            for event in proof::note(&mut line.doc.proof_missing, host, unkept, false, now) {
                line.log(now, event);
            }
        }
        Change::ProofKept { host } => {
            for event in proof::note(&mut line.doc.proof_missing, host, &[], true, now) {
                line.log(now, event);
            }
        }
        Change::StartFailed { run, host, failed } => {
            let Some(owner) = line.owner(&run.owner) else {
                return;
            };
            let Some(r) = owner.runs.get(run.run) else {
                return;
            };
            let first = line.doc.first_combination().cloned();
            let unstarted = start_failures::Unstarted {
                host,
                system: r.system.as_deref(),
                asked: owner.asked(),
                step: &failed.step,
                words: &failed.words,
                claimed: r.claim.as_ref().map(|c| c.at.as_str()),
                first: first.as_ref(),
            };
            for event in start_failures::note(&mut line.doc.start_failures, &unstarted, now) {
                line.log(now, event);
            }
        }
        Change::StartedAgain { host, system } => {
            let standing = &mut line.doc.start_failures;
            for event in start_failures::end(standing, host, system.as_deref(), now) {
                line.log(now, event);
            }
        }
        Change::RunLost { run, lost } => {
            let Some((combination, r)) = run_of(line, run) else {
                return;
            };
            r.lost = Some(lost.clone());
            line.log(
                now,
                Event::Lost {
                    combination,
                    not_run: lost.not_run.clone(),
                },
            );
        }
        Change::ClaimLapsed { run, host } => {
            let Some((combination, r)) = run_of(line, run) else {
                return;
            };
            // The holder lets its own checkout go.
            r.place = None;
            line.log(
                now,
                Event::Lapsed {
                    combination,
                    host: host.clone(),
                },
            );
        }
        Change::RunClosed { run } => closed(line, now, run),
        Change::RunUnplaceable { run, none } => {
            if let Some((_, r)) = run_of(line, run) {
                r.no_executor = *none;
            }
        }
        Change::RunDeclined { run, host, why } => {
            let Some((combination, r)) = run_of(line, run) else {
                return;
            };
            r.declined.insert(host.clone(), why.clone());
            let system = r.system.clone();
            line.log(
                now,
                Event::Declined {
                    combination,
                    system,
                    host: host.clone(),
                    why: why.clone(),
                },
            );
        }
        Change::Judged(judged) => {
            let Some(c) = line.candidate_mut(&judged.combination) else {
                return;
            };
            c.failed.extend(judged.failed.iter().cloned());
            c.state = judged.result;
            c.passed_at = (judged.result == CandidateState::Passed).then(|| now.into());
            let event = Event::Result {
                combination: c.revision.clone(),
                result: c.result_word().into(),
                failed: c.failed.iter().map(|f| f.task.clone()).collect(),
            };
            line.doc.window = judged.window;
            line.log(now, event);
        }
        Change::PassUnsigned {
            combination,
            failed,
        } => {
            let Some(c) = line.candidate_mut(combination) else {
                return;
            };
            c.state = CandidateState::Failed;
            c.passed_at = None;
            c.failed.extend(failed.iter().cloned());
            let event = Event::Unsigned {
                combination: c.revision.clone(),
                checks: failed.iter().map(|f| f.task.clone()).collect(),
            };
            line.log(now, event);
        }
        Change::EndReadAgain { run, ended } => {
            if let Some((_, r)) = run_of(line, run) {
                r.ended = Some(ended.as_ref().clone());
            }
        }
        Change::WaitsBehind {
            submission,
            behind,
            why,
        } => {
            line.sub_mut(*submission).beside = Some(Beside::Behind {
                behind: *behind,
                why: *why,
            });
        }
        Change::TasksUnread { host, failed } => {
            let first = line.doc.first_combination().cloned();
            let unread = start_failures::Unstarted {
                host,
                system: None,
                asked: false,
                step: &failed.step,
                words: &failed.words,
                claimed: None,
                first: first.as_ref(),
            };
            for event in start_failures::note_unread(&mut line.doc.start_failures, &unread, now) {
                line.log(now, event);
            }
        }
        Change::TasksRead { host } => {
            for event in start_failures::end_unread(&mut line.doc.start_failures, host, now) {
                line.log(now, event);
            }
        }
        Change::Blamed {
            submission,
            combination,
            window,
        } => {
            blamed(line, now, *submission, combination);
            line.doc.window = *window;
        }
        Change::LandingStarted(intent) => {
            landing_started(line, intent);
            line.log(
                now,
                Event::Landing {
                    ids: intent.ids.clone(),
                    from: intent.from.clone(),
                    to: intent.to.clone(),
                },
            );
            line.doc.landing = Some(intent.as_ref().clone());
        }
        Change::LandingRefused { words } => landing_refused(line, now, words),
        Change::LandingDropped(WhyDropped::Left) => {
            line.drop_left_landing();
        }
        Change::LandingDropped(WhyDropped::Moved { found }) => {
            let Some(landing) = line.doc.landing.take() else {
                return;
            };
            for id in &landing.ids {
                let s = line.sub_mut(*id);
                if matches!(s.state, State::Landing | State::Refused) {
                    s.state = State::Queued;
                    s.tested = None;
                    s.result = None;
                    s.covered_by = None;
                }
            }
            line.log(
                now,
                Event::Refused {
                    ids: landing.ids,
                    expected: landing.from,
                    found: found.clone(),
                },
            );
        }
        Change::Landed(landed) => self::landed(line, by, landed),
        Change::FoundLanded { submissions, to } => {
            for id in submissions {
                let s = line.sub_mut(*id);
                s.state = State::Landed;
                s.landed_as = Some(to.clone());
                s.landed_elsewhere = true;
                s.held = None;
                owe(
                    line,
                    *id,
                    DecidedRecord::Landed {
                        landed_as: to.clone(),
                        beside: false,
                        covered_by: None,
                    },
                );
            }
            line.log(
                now,
                Event::FoundLanded {
                    ids: submissions.clone(),
                    to: to.clone(),
                },
            );
        }
        Change::BranchMoved { from, to } => {
            if let Some(from) = from {
                line.log(
                    now,
                    Event::Moved {
                        from: from.clone(),
                        to: to.clone(),
                    },
                );
            }
            line.doc.base = Some(to.clone());
            line.doc.verified = false;
            // Nor is a verdict that covers it named.
            line.doc.covered_by = None;
        }
        Change::BranchHeld { read, lacks } => {
            line.log(
                now,
                Event::Held {
                    read: read.clone(),
                    lacks: lacks.clone(),
                },
            );
            line.doc.held = Some(BranchHold {
                read: read.clone(),
                lacks: lacks.clone(),
                since: now.into(),
            });
        }
        Change::BranchReleased => line.doc.held = None,
        Change::BranchAccepted { revision, lacked } => {
            line.doc.held = None;
            line.doc.landed = Some(revision.clone());
            line.log(
                now,
                Event::Accepted {
                    revision: revision.clone(),
                    lacked: lacked.clone(),
                },
            );
        }
        Change::KeyHeld {
            check,
            file,
            why,
            combination,
            submissions,
        } => {
            let Some(at) = line.doc.base.clone() else {
                return;
            };
            line.log(
                now,
                Event::KeyHeld {
                    check: check.clone(),
                    file: file.clone(),
                    combination: combination.clone(),
                    ids: submissions.clone(),
                },
            );
            line.doc.key_held = Some(KeyHold {
                check: check.clone(),
                file: file.clone(),
                why: why.clone(),
                at,
                ids: submissions.clone(),
                since: now.into(),
                told: Vec::new(),
            });
        }
        Change::KeyHoldJoined { submissions } => {
            if let Some(hold) = &mut line.doc.key_held {
                hold.ids.extend(submissions);
            }
        }
        Change::HoldTold { submissions } => {
            let Some(hold) = &mut line.doc.key_held else {
                return;
            };
            hold.told.extend(submissions);
            let hold = hold.clone();
            for id in submissions {
                line.push_outcome(OutboxItem {
                    id: hold.notice_key(*id),
                    submission: *id,
                    outcome: hold.told_as(),
                });
            }
        }
        Change::KeyHoldEnded { check, revision } => {
            line.doc.key_held = None;
            line.log(
                now,
                Event::KeyHoldEnded {
                    check: check.clone(),
                    revision: revision.clone(),
                },
            );
        }
        Change::GateHeld {
            entries,
            combination,
            submissions,
        } => {
            let Some(at) = line.doc.base.clone() else {
                return;
            };
            line.log(
                now,
                Event::GateHeld {
                    entries: entries.clone(),
                    combination: combination.clone(),
                    ids: submissions.clone(),
                },
            );
            line.doc.gate_held = Some(GateHold {
                entries: entries.clone(),
                at,
                ids: submissions.clone(),
                since: now.into(),
            });
        }
        Change::GateHoldChanged {
            at,
            entries,
            submissions,
        } => {
            if let Some(hold) = &mut line.doc.gate_held {
                hold.at = at.clone();
                hold.entries.clone_from(entries);
                hold.ids.clone_from(submissions);
            }
        }
        Change::GateHoldEnded { entries, revision } => {
            line.doc.gate_held = None;
            line.log(
                now,
                Event::GateHoldEnded {
                    entries: entries.clone(),
                    revision: revision.clone(),
                },
            );
        }
        Change::LeadTaken { host } => {
            line.log(
                now,
                Event::Took {
                    by: host.clone(),
                    from: line.doc.lead.clone(),
                },
            );
            line.doc.lead = Some(host.clone());
            line.doc.kept = Some(now.into());
        }
        Change::LeadKept => line.doc.kept = Some(now.into()),
        Change::BranchCreated { from, at } => {
            line.doc.landed = Some(at.clone());
            line.doc.made_from = Some(from.clone());
            line.doc.held = None;
        }
        Change::CopyBehind {
            host,
            holds,
            lacks,
            why,
        } => {
            let since = line.doc.copies.get(host).map(|e| e.since.clone());
            line.log(
                now,
                Event::CopyBehind {
                    host: host.clone(),
                    at: holds.clone(),
                    lacks: lacks.clone(),
                    why: why.clone(),
                },
            );
            let copy = CopyBehind {
                at: holds.clone(),
                lacks: lacks.clone(),
                why: why.clone(),
                since: since.unwrap_or_else(|| now.into()),
            };
            line.doc.copies.insert(host.clone(), copy);
        }
        Change::CopyLevelled { host, holds } => {
            line.doc.copies.remove(host);
            line.log(
                now,
                Event::CopyLevelled {
                    host: host.clone(),
                    at: holds.clone(),
                },
            );
        }
        Change::WriteRefused { cause, by } => write_refused(line, now, cause, by),
        Change::WriteRefusalEnded { cause, at } => {
            let ended = cause.key();
            line.doc.refused_writes.retain(|c| c.key() != ended);
            line.log(
                at,
                Event::ProtectedEnded {
                    host: cause.host.clone(),
                    reference: cause.reference.clone(),
                    command: cause.command.clone(),
                    times: cause.times,
                    first: cause.first.clone(),
                    last: cause.last.clone(),
                },
            );
        }
        Change::PlaceReleased {
            place,
            worktree,
            gone,
            ran,
            failed,
            forced,
        } => {
            line.doc.release.retain(|p| p != place);
            line.doc.failed_releases.retain(|f| f.place != *place);
            let (place, worktree) = (place.clone(), worktree.clone());
            line.log(
                now,
                match gone {
                    true => Event::Gone {
                        place,
                        worktree,
                        ran: *ran,
                        failed: failed.clone(),
                    },
                    false => Event::Released {
                        place,
                        worktree,
                        accepted: forced.clone(),
                    },
                },
            );
        }
        Change::ReleaseFailed {
            host,
            place,
            failed,
            tries,
            stopped,
            preview,
        } => {
            if !preview {
                line.doc.failed_releases.retain(|f| f.place != *place);
                line.doc.failed_releases.push(FailedRelease {
                    place: place.clone(),
                    failed: failed.clone(),
                    tries: *tries,
                    at: now.into(),
                    stopped: *stopped,
                    host: Some(host.clone()),
                });
                if *stopped {
                    line.doc.release.retain(|p| p != place);
                }
            }
            line.log(
                now,
                Event::ReleaseFailed {
                    place: place.clone(),
                    failed: failed.clone(),
                    tries: *tries,
                    held: *stopped,
                },
            );
        }
        Change::TakesGiven { given } => line.doc.owed_takes.retain(|o| !given.contains(o)),
        Change::ReleaseDecided { places } => line.doc.release.extend(places.iter().cloned()),
        Change::ChecksAsked {
            ask,
            revision,
            checks,
        } => match line.doc.asked.iter().position(|a| a.id == *ask) {
            // One asked for again is the last asked.
            Some(at) => {
                let mut a = line.doc.asked.remove(at);
                a.checks.clone_from(checks);
                line.doc.asked.push(a);
            }
            None => {
                line.doc.next_place += 1;
                line.doc.asked.push(AskedChecks {
                    id: ask.clone(),
                    revision: revision.clone(),
                    checks: checks.clone(),
                    runs: Vec::new(),
                    failed: BTreeMap::new(),
                    run_logs: BTreeMap::new(),
                    not_run_runs: 0,
                    published: false,
                    error: None,
                });
            }
        },
        Change::AskOpened { ask, afresh } => {
            if let Some(a) = line.doc.asked.iter_mut().find(|a| a.id == *ask) {
                for c in &mut a.checks {
                    c.wanted = false;
                }
                if *afresh {
                    a.not_run_runs = 0;
                }
            }
        }
        Change::AskFailed { ask, error } => {
            if let Some(a) = line.doc.asked.iter_mut().find(|a| a.id == *ask) {
                a.error.clone_from(error);
            }
        }
    }
}

/// The runs of `combination` are opened, and it is under test: each run, the
/// one that the deciding host takes with it, then the test.
fn test_began(
    line: &mut Line,
    by: Writer<'_>,
    combination: &str,
    every_check: bool,
    runs: &[SystemRun],
    taken: Option<&Taken>,
) {
    let now = by.at;
    let Some(c) = line.candidate_mut(combination) else {
        return;
    };
    c.state = CandidateState::Testing;
    c.every_check = every_check;
    c.opened = Some(now.into());
    c.runs = runs.to_vec();
    if let Some((taken, r)) = taken.and_then(|t| Some((t, c.runs.get_mut(t.run)?))) {
        r.state = RunState::Claimed;
        r.place = Some(taken.place.clone());
        r.claim = taken.by.as_deref().map(|h| Claim::new(h, now));
    }
    let c = c.clone();
    if taken.is_some() {
        line.doc.next_place += 1;
    }
    for (run, r) in c.runs.iter().enumerate() {
        line.log(
            now,
            Event::Opened {
                combination: c.revision.clone(),
                system: r.system.clone(),
                run,
            },
        );
        if r.state == RunState::Claimed {
            line.log(
                now,
                Event::Claimed {
                    combination: c.revision.clone(),
                    system: r.system.clone(),
                    host: by.host.into(),
                    unanswered: None,
                },
            );
        }
    }
    line.sub_mut(c.newest()).tested = Some(Tested {
        combination: c.revision.clone(),
        on: c.on.clone(),
        submissions: c.submissions.clone(),
    });
    line.log(
        now,
        Event::Testing {
            combination: c.revision.clone(),
            submissions: c.submissions.clone(),
            place: taken.map(|t| t.place.clone()).unwrap_or_default(),
        },
    );
}

/// What the reading of run `run`'s report said beside its outcomes, each a
/// line of the branch's log.
fn read_said(line: &mut Line, by: Writer<'_>, run: &RunRef, read: &RunRead) {
    let Some(combination) = line.owner(&run.owner).map(|x| x.revision) else {
        return;
    };
    let mut said = Vec::new();
    if let Some(d) = &read.detail {
        said.push(Event::Detail {
            combination: combination.clone(),
            system: d.system.clone(),
            detail: d.said.clone(),
            kept_out: d.kept_out.clone(),
            refusals_unread: d.refusals_unread.clone(),
            refused: d.refused.clone(),
        });
    }
    for (task, tests) in &read.quarantined {
        said.push(Event::Quarantined {
            combination: combination.clone(),
            task: task.clone(),
            tests: tests.clone(),
        });
    }
    if let Some(why) = &read.quarantine_unread {
        said.push(Event::QuarantineUnread {
            combination: combination.clone(),
            why: why.clone(),
        });
    }
    if !read.unproven.is_empty() {
        said.push(Event::Unproven {
            combination: combination.clone(),
            tasks: read.unproven.iter().map(|u| u.task.clone()).collect(),
            keys: read.unproven.clone(),
        });
    }
    if !read.uncounted.is_empty() {
        said.push(Event::Uncounted {
            combination,
            tasks: read.uncounted.clone(),
            host: by.host.into(),
        });
    }
    for event in said {
        line.log(by.at, event);
    }
    if let Some(c) = line.candidate_mut(&run.owner) {
        c.ran += read.ran;
        c.replayed += read.replayed;
    }
}

/// The run that `run` names, to change it, with what it runs at.
fn run_of<'l>(line: &'l mut Line, run: &RunRef) -> Option<(sluice_seams::Rev, &'l mut SystemRun)> {
    let x = line.owner_mut(&run.owner)?;
    let revision = x.revision;
    Some((revision, x.runs.get_mut(run.run)?))
}

/// Queue the word of `outcome` for the reader of submission `id`.
fn owe(line: &mut Line, id: u64, outcome: DecidedRecord) {
    line.push_outcome(OutboxItem {
        id: format!("{id}:{}", outcome.word()),
        submission: id,
        outcome,
    });
}

/// The places that runs of `c` on `host` hold and have not let go.
fn places_left(c: &Candidate, host: &str) -> Vec<String> {
    c.runs
        .iter()
        .filter(|r| r.state != RunState::Closed && r.holder().is_none_or(|h| h == host))
        .filter_map(|r| r.place.clone())
        .collect()
}

fn submitted(line: &mut Line, now: &str, new: &NewSubmission) {
    let id = new.submission;
    let landing = line.doc.landing.as_ref();
    let waits = landing.is_some_and(|l| l.refused.is_some());
    line.subs.insert(
        id,
        Submission {
            schema: SUBMISSION_SCHEMA.into(),
            id,
            branch: line.branch.clone(),
            head: new.head.clone(),
            from: new.from.clone(),
            submitted: now.into(),
            after: new.after.clone(),
            priority: new.priority,
            attempt: new.attempt,
            state: match waits {
                true => State::Waiting,
                false => State::Queued,
            },
            tested: None,
            result: None,
            failed: Vec::new(),
            run_logs: Vec::new(),
            conflict: None,
            withdrawn: None,
            landed_as: None,
            landed_elsewhere: false,
            was: None,
            carried_from: None,
            held: None,
            subject: new.subject.clone(),
            beside: None,
            covered_by: None,
            act: new.group,
            trace: new.trace.clone(),
            drive: new.drive.clone(),
            under_test_ms: 0,
            under_test_since: None,
            runs_with_no_outcome: 0,
            span: new.span.clone(),
            step: Some(InStep::new(QueueStep::Intake, now)),
            sent_back: None,
        },
    );
    line.log(
        now,
        Event::Submitted {
            id,
            head: new.head.clone(),
        },
    );
}

fn closed(line: &mut Line, now: &str, run: &RunRef) {
    let Some((combination, r)) = run_of(line, run) else {
        return;
    };
    r.state = RunState::Closed;
    r.closed = Some(now.into());
    let (system, place) = (r.system.clone(), r.place.clone());
    if let Some(place) = place {
        line.doc.release.retain(|p| *p != place);
    }
    line.log(
        now,
        Event::Closed {
            combination,
            system,
            run: run.run,
        },
    );
}

fn blamed(line: &mut Line, now: &str, id: u64, combination: &str) {
    let Some(c) = line.candidate(combination).cloned() else {
        return;
    };
    let s = line.sub_mut(id);
    s.state = State::Failed;
    s.sent_back = Some(SentBack {
        name: WayBack::Blamed,
        at: now.into(),
    });
    s.tested = Some(Tested {
        combination: c.revision.clone(),
        on: c.on.clone(),
        submissions: c.submissions.clone(),
    });
    s.result = Some(c.result_word().into());
    s.failed = c.failed.clone();
    s.run_logs = c.run_logs.clone();
    line.log(
        now,
        Event::Blamed {
            id,
            combination: c.revision.clone(),
        },
    );
    let logs = c
        .failed
        .iter()
        .filter_map(|f| {
            f.log.clone().map(|text| TaskLog {
                task: f.task.clone(),
                text,
            })
        })
        .collect();
    owe(
        line,
        id,
        DecidedRecord::Failed {
            failed: c.failed.iter().map(|f| f.task.clone()).collect(),
            combination: c.revision.clone(),
            submissions: c.submissions.clone(),
            timed_out: c.state == CandidateState::TimedOut,
            logs,
        },
    );
}

/// The submissions of `intent` land. Each of a landing through the queue
/// names the combination whose verdict it lands on; each of one beside it,
/// the verdict that covered the branch.
fn landing_started(line: &mut Line, intent: &LandingIntent) {
    for c in &intent.commits {
        let verdict = line.doc.candidates.iter().find(|x| x.revision == c.tested);
        let tested = verdict.filter(|_| !intent.beside).map(|x| Tested {
            combination: x.revision.clone(),
            on: x.on.clone(),
            submissions: x.submissions.clone(),
        });
        let s = line.sub_mut(c.id);
        s.state = State::Landing;
        s.result = tested.as_ref().map(|_| "passed".into());
        s.tested = tested;
        if intent.beside {
            s.covered_by.clone_from(&intent.covering);
        } else {
            s.failed.clear();
            s.run_logs.clear();
        }
    }
    // Every submission was read to land beside the queue, so each one in
    // intake is taken in.
    if intent.beside {
        line.take_in();
    }
}

/// The forge refused the landing that stands: held with its words, which are
/// logged and told once for each of them, and counted each time.
fn landing_refused(line: &mut Line, now: &str, words: &str) {
    let Some(landing) = line.doc.landing.as_mut() else {
        return;
    };
    let ids = landing.ids.clone();
    let again = landing.refused.as_ref().is_some_and(|r| r.words == words);
    if !again {
        landing.refused = Some(LandingRefused {
            words: words.into(),
            at: now.into(),
        });
    }
    // Nothing is formed or landed while the refusal stands, so the rest wait.
    for s in line.subs.values_mut() {
        if !s.state.is_out() && !ids.contains(&s.id) {
            s.state = State::Waiting;
        }
    }
    for id in &ids {
        let s = line.sub_mut(*id);
        if s.state == State::Landing {
            s.state = State::Refused;
        }
        s.keep_way_back(QueueStep::Land, WayBack::RefusedPush, now);
        if !again {
            owe(
                line,
                *id,
                DecidedRecord::Refused {
                    words: words.into(),
                },
            );
        }
    }
    if !again {
        line.log(
            now,
            Event::ForgeRefused {
                ids,
                words: words.into(),
            },
        );
    }
}

fn landed(line: &mut Line, by: Writer<'_>, landed: &super::Landed) {
    let ids: Vec<u64> = landed.commits.iter().map(|c| c.id).collect();
    line.doc.landing = None;
    for taker in &landed.followed_by {
        line.doc.owed_takes.retain(|o| o.branch != *taker);
        line.doc.owed_takes.push(OwedTake {
            branch: taker.clone(),
            head: landed.to.clone(),
        });
    }
    let mut heads = Vec::new();
    for c in &landed.commits {
        let s = line.sub_mut(c.id);
        s.state = State::Landed;
        s.landed_as = Some(c.commit.clone());
        // Work landed beside carries the verdict that covered it, as its
        // landing commit names it.
        let mut covered_by = None;
        if landed.beside {
            s.beside = Some(Beside::Landed);
            heads.push(s.head.clone());
            covered_by = s.covered_by.clone();
        }
        owe(
            line,
            c.id,
            DecidedRecord::Landed {
                landed_as: c.commit.clone(),
                beside: landed.beside,
                covered_by,
            },
        );
    }
    line.log(
        by.at,
        Event::Landed {
            ids: ids.clone(),
            to: landed.to.clone(),
            beside: landed.beside,
        },
    );
    // Every combination formed before a landing beside is the same one on
    // the revision that it made, carrying its work; its runs and its verdict
    // stand.
    if landed.beside {
        for c in &mut line.doc.candidates {
            if c.on == landed.from {
                c.on = landed.to.clone();
                c.carries.extend(heads.iter().cloned());
            }
        }
    }
    // The combinations behind what landed hold exactly the tree they held:
    // they extend the new revision, with their runs. One that landed whole
    // while under test, on a deeper one's verdict, lets its places go.
    let mut release = Vec::new();
    line.doc.candidates.retain_mut(|c| {
        if c.on == landed.from && c.submissions.starts_with(&ids) {
            c.submissions.drain(..ids.len());
            c.on = landed.to.clone();
            if c.submissions.is_empty() {
                release.extend(places_left(c, by.host));
                return false;
            }
        }
        true
    });
    line.doc.release.extend(release);
    line.doc.base = Some(landed.to.clone());
    line.doc.verified = landed.covered;
    line.doc.covered_by = landed.covering.clone().filter(|_| landed.covered);
    // Every later read of the branch must contain it.
    line.doc.landed = Some(landed.to.clone());
}

/// A cause that stands counts one more write, and a new one is logged.
fn write_refused(line: &mut Line, now: &str, cause: &RefusedWrite, by: &str) {
    let causes = &mut line.doc.refused_writes;
    if let Some(standing) = causes.iter_mut().find(|c| c.key() == cause.key()) {
        *standing = cause.clone();
        return;
    }
    causes.push(cause.clone());
    line.log(
        now,
        Event::Protected {
            reference: cause.reference.clone(),
            from: cause.from.clone(),
            to: cause.to.clone(),
            by: by.into(),
            host: Some(cause.host.clone()),
        },
    );
}
