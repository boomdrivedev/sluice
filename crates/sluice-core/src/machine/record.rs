//! What each named change of a decision does to the state of a branch: the
//! one place that changes it. The function decides over the state as this
//! changes it, and the reader of the store's events makes the same changes.

use std::collections::{BTreeMap, BTreeSet};

use sluice_seams::{
    Brought, CoveringVerdict, KeptHere, KeptSubmitter, NotRun, OpenAct, Printed, Rev, RunDetail,
    RunHandle, Submitter, TaskLog,
};

use super::checks::{seconds_between, NOT_RUN_BOUND};
use super::{form, wire, RunRef};
use crate::line::Line;
use crate::policy::POLICY_PATH;
use crate::records::{
    AskedCheck, AskedChecks, Beside, BranchHold, Candidate, CandidateState, CheckOutcome, Claim,
    ConflictRecord, CopyBehind, DecidedRecord, Ended, Event, FailedRelease, FailedTask, FlakyKey,
    GateHold, HeldEntry, InStep, KeyHold, LandingCommitRecord, LandingIntent, LandingRefused,
    ListAsk, LostRun, OutboxItem, ProofMissing, QueueStep, Recorded, RecordedTests, RefusedWrite,
    RunLog, RunState, SentBack, State, StoodOn, Submission, SystemRun, Tested, UnprovenKey,
    WayBack, Withdrawal, KEPT_LIST_ASKS, SETTINGS_CHECK, SUBMISSION_SCHEMA,
};
use crate::refused_writes::{command_of, ends};
use crate::{proof, start_failures};

/// Who writes a change, and when.
#[derive(Clone, Copy, Debug)]
pub(super) struct Writer<'a> {
    /// The time of the decision.
    pub at: &'a str,
    /// The host that made it.
    pub host: &'a str,
    /// The id of that host's copy of the store.
    pub client: &'a str,
}

/// The files that the changes of a decision name by their digest.
pub trait Files {
    /// The bytes of a small file that a change names, where this computer
    /// holds them.
    fn read(&self, digest: &str) -> Option<Vec<u8>>;

    /// Where what a run printed is read, on `host` or, for none, in the
    /// drive's registry.
    fn output(&self, digest: &str, host: Option<&str>) -> Option<Printed>;
}

impl Files for Brought {
    fn read(&self, digest: &str) -> Option<Vec<u8>> {
        self.small.get(digest).cloned()
    }

    fn output(&self, digest: &str, _: Option<&str>) -> Option<Printed> {
        let printed = self.outputs.get(digest)?;
        Some(printed.located(&self.folder, digest))
    }
}

/// A result that a decision records before the end of its run, which reads
/// it.
#[derive(Clone, Debug)]
struct Heard {
    check: String,
    key: String,
    failed: bool,
    replayed: bool,
    host: Option<String>,
    system: Option<String>,
    tests: Option<String>,
}

/// A start that failed, before the end of the run that it was of.
#[derive(Clone, Debug)]
struct Unstarted {
    host: String,
    system: Option<String>,
    asked: bool,
    step: String,
    words: String,
}

/// One decision as it is read, with what an earlier change of it says of a
/// later one.
#[derive(Clone, Debug, Default)]
pub(super) struct Reading {
    results: Vec<Heard>,
    /// The run whose results it records, by the claim that it read.
    of: Option<RunRef>,
    /// The runs that the decision says are lost.
    lost: BTreeSet<RunRef>,
    /// The runs whose claim lapsed in it, with who held each.
    lapsed: BTreeMap<RunRef, String>,
    /// The runs that it ends.
    ended: BTreeSet<RunRef>,
    /// The start that failed on a host, whose run's end comes later.
    unstarted: Option<Unstarted>,
    /// The combination whose test begins, and which is not said yet.
    began: Option<String>,
    /// Sluice made the branch.
    created: bool,
    /// What the settings check refused of a combination that no run was
    /// opened for.
    refused: Option<(String, Vec<sluice_seams::SettingsRefusal>)>,
    /// The decision says anew what the branch waits on of its own settings.
    gate_said: bool,
    /// It ended that wait.
    gate_ended: bool,
    /// It moves the queue, so what was submitted before it is taken in.
    took_in: bool,
}

/// Whether `change` moves the queue, as the lead alone does once it has read
/// what was submitted.
fn moves_queue(change: &form::Change) -> bool {
    use form::Change as C;
    matches!(
        change,
        C::Conflicted { .. }
            | C::Combined { .. }
            | C::CombinationDropped { .. }
            | C::RunOpened { .. }
            | C::Judged { .. }
            | C::Blamed { .. }
            | C::LandingStarted { .. }
            | C::Landed { .. }
            | C::BranchMoved { .. }
            | C::KeyHeld { .. }
    )
}

fn rev(r: &form::Revision) -> Rev {
    Rev(r.0.clone())
}

fn rev_or_none(r: &form::RevisionOrNone) -> Option<Rev> {
    r.0.clone().map(Rev)
}

fn number(n: &form::Submission) -> u64 {
    n.0.try_into().unwrap_or_default()
}

fn numbers(all: &[form::Submission]) -> Vec<u64> {
    all.iter().map(number).collect()
}

fn counted<T: TryFrom<i64> + Default>(n: &form::Count) -> T {
    T::try_from(n.0).unwrap_or_default()
}

fn counted_or_none(n: &form::CountOrNone) -> Option<u64> {
    n.0.and_then(|n| n.try_into().ok())
}

fn names(checks: &[form::Check]) -> Vec<String> {
    checks.iter().map(|c| c.0.clone()).collect()
}

impl Reading {
    /// Of an event that rests on the claim of `run`, where it rests on one.
    /// Reads `change`, which `by` made, into `line`.
    pub(super) fn apply(
        &mut self,
        line: &mut Line,
        by: Writer<'_>,
        files: &dyn Files,
        change: &form::Change,
    ) {
        use form::Change as C;
        let now = by.at;
        self.took_in |= moves_queue(change);
        match change {
            C::Submitted { .. } => submitted(line, now, change),
            C::Withdrawn {
                submission,
                by,
                handed_over_to,
            } => {
                let id = number(submission);
                let Some(s) = line.subs.get_mut(&id) else {
                    return;
                };
                s.state = State::Withdrawn;
                s.withdrawn = Some(Withdrawal {
                    by: by.0.clone(),
                    at: now.into(),
                    handed_over_to: handed_over_to.0.clone(),
                });
                line.log(
                    now,
                    Event::Withdrawn {
                        id,
                        by: by.0.clone(),
                        handed_over_to: handed_over_to.0.clone(),
                    },
                );
            }
            C::Amended {
                submission,
                after,
                priority,
            } => {
                let (id, after) = (number(submission), numbers(after));
                let Some(s) = line.subs.get_mut(&id) else {
                    return;
                };
                s.after.clone_from(&after);
                s.priority = priority.0;
                line.log(
                    now,
                    Event::Amended {
                        id,
                        after,
                        priority: priority.0,
                    },
                );
            }
            C::Conflicted {
                submission,
                paths,
                with,
                ..
            } => conflicted(line, by, number(submission), paths, &numbers(with)),
            C::Combined {
                combination,
                every_check,
                on,
                revision,
                submissions,
                ..
            } => {
                // Said again, it keeps its runs, and is under test.
                if let Some(c) = line.candidate_mut(&combination.0) {
                    c.every_check = every_check.0;
                    c.state = CandidateState::Testing;
                    c.passed_at = None;
                    return;
                }
                line.doc.next_candidate += 1;
                line.doc.candidates.push(Candidate {
                    id: combination.0.clone(),
                    on: rev(on),
                    submissions: numbers(submissions),
                    revision: rev(revision),
                    state: CandidateState::Formed,
                    runs: Vec::new(),
                    opened: None,
                    failed: Vec::new(),
                    run_logs: Vec::new(),
                    every_check: every_check.0,
                    ran: 0,
                    replayed: 0,
                    not_run_runs: 0,
                    passed_at: None,
                    carries: Vec::new(),
                    stood_on: Vec::new(),
                    not_asked: Vec::new(),
                    quarantined: Vec::new(),
                });
            }
            C::CombinationDropped { combination, .. } => {
                line.doc.candidates.retain(|c| c.id != combination.0);
            }
            C::RunOpened {
                checks,
                follows,
                no_replay,
                run,
                system,
                ..
            } => {
                let Some(run) = wire::run_ref(&run.0) else {
                    return;
                };
                let follows = follows.0.as_deref().and_then(wire::run_ref);
                self.opened(
                    line,
                    now,
                    &run,
                    SystemRun {
                        system: system.0.clone(),
                        checks: names(checks),
                        state: RunState::Open,
                        place: None,
                        run: None,
                        no_replay: no_replay.0,
                        declined: BTreeMap::new(),
                        lost: None,
                        opened: Some(now.into()),
                        claim: None,
                        running: None,
                        ended: None,
                        closed: None,
                        follows: follows.map(|f| f.run),
                        no_executor: false,
                        counted: false,
                    },
                );
            }
            C::RunClaimed {
                by: holder,
                place,
                run,
            } => {
                if let Some(run) = wire::run_ref(&run.0) {
                    self.claimed(line, by, &run, &holder.0, place.0.as_deref());
                }
            }
            C::RunDispatched {
                dispatched_at,
                run,
                unanswered,
                ..
            } => {
                let run = wire::run_ref(&run.0);
                let Some((combination, r)) = run.and_then(|run| run_of(line, &run)) else {
                    return;
                };
                let Some(claim) = r.claim.as_mut() else {
                    return;
                };
                claim.dispatched = Some(dispatched_at.0.clone());
                let (host, system) = (claim.by.clone(), r.system.clone());
                line.log(
                    now,
                    Event::Claimed {
                        combination,
                        system,
                        host,
                        unanswered: unanswered.0.clone(),
                    },
                );
            }
            C::RunStarted {
                handle,
                run,
                started_at,
            } => {
                if let Some(run) = wire::run_ref(&run.0) {
                    started(line, now, &run, &handle.0, &started_at.0);
                }
            }
            C::ResultRecorded {
                check,
                host,
                key,
                kind,
                outcome,
                system,
                tests,
                ..
            } => {
                self.results.push(Heard {
                    check: check.0.clone(),
                    key: key.0.clone(),
                    failed: matches!(outcome, form::Outcome::Fail),
                    replayed: matches!(kind, form::ResultKind::Replayed),
                    host: host.0.clone(),
                    system: system.0.clone(),
                    tests: tests.0.as_ref().map(|f| f.digest.0.clone()),
                });
            }
            C::RunEnded {
                run,
                outcomes,
                output,
                ..
            } => {
                if let Some(combination) = wire::dropped_of(&run.0) {
                    not_asked(line, now, combination, outcomes);
                } else if let Some(combination) = wire::settings_of(&run.0) {
                    let why = outcomes.iter().find_map(|e| e.why.0.as_deref());
                    let refused = refused_of(printed_of(output, files).as_ref(), why);
                    self.refused = Some((combination.into(), refused));
                } else if let Some(run) = wire::run_ref(&run.0) {
                    self.ended(line, by, files, &run, change);
                }
            }
            C::RunLost {
                counts,
                host,
                not_run,
                run,
                system,
            } => {
                let Some(run) = wire::run_ref(&run.0) else {
                    return;
                };
                let lost = LostRun {
                    host: host.0.clone(),
                    system: system.0.clone(),
                    not_run: not_run.iter().map(not_run_of).collect(),
                };
                self.lost(line, now, run, lost, counts.0);
            }
            C::ClaimLapsed { host, run } => {
                let run = wire::run_ref(&run.0);
                let Some((combination, r)) = run.as_ref().and_then(|run| run_of(line, run)) else {
                    return;
                };
                // The holder lets its own checkout go.
                r.place = None;
                r.counted = true;
                line.log(
                    now,
                    Event::Lapsed {
                        combination,
                        host: host.0.clone(),
                    },
                );
                if let Some(run) = run {
                    if let Some(x) = line.owner_mut(&run.owner) {
                        *x.not_run_runs += 1;
                    }
                    self.lapsed.insert(run, host.0.clone());
                }
            }
            C::RunClosed { run } => {
                let Some(run) = wire::run_ref(&run.0) else {
                    return;
                };
                // One that closes as it ends left no checkout.
                if self.ended.contains(&run) {
                    if let Some((_, r)) = run_of(line, &run) {
                        r.place = None;
                    }
                }
                closed(line, now, &run);
            }
            C::RunUnplaceable { run, .. } => {
                let run = wire::run_ref(&run.0);
                if let Some((_, r)) = run.and_then(|run| run_of(line, &run)) {
                    r.no_executor = true;
                }
            }
            C::RunDeclined { host, run, why } => {
                let run = wire::run_ref(&run.0);
                let Some((combination, r)) = run.and_then(|run| run_of(line, &run)) else {
                    return;
                };
                r.declined.insert(host.0.clone(), why.0.clone());
                let system = r.system.clone();
                line.log(
                    now,
                    Event::Declined {
                        combination,
                        system,
                        host: host.0.clone(),
                        why: why.0.clone(),
                    },
                );
            }
            C::Judged {
                combination,
                failed,
                result,
                window,
                ..
            } => {
                let of = |(c, _): &(String, Vec<_>)| *c == combination.0;
                let refused = self.refused.take().filter(of).map(|(_, all)| all);
                let window = counted(window);
                judged(line, now, &combination.0, failed, result, window, refused);
            }
            C::Blamed {
                combination,
                submission,
            } => {
                blamed(line, by, number(submission), &combination.0);
                line.doc.window = (line.doc.window / 2).max(1);
            }
            C::LandingStarted {
                beside,
                commits,
                covering,
                from,
                to,
            } => {
                let tested = |c: &form::Commit| {
                    let id = c.tested.0.as_deref();
                    let found = id.and_then(|id| line.candidate(id));
                    found.map_or_else(|| rev(&c.commit), |x| x.revision.clone())
                };
                let intent = LandingIntent {
                    ids: commits.iter().map(|c| number(&c.submission)).collect(),
                    from: rev(from),
                    to: rev(to),
                    commits: commits
                        .iter()
                        .map(|c| LandingCommitRecord {
                            id: number(&c.submission),
                            commit: rev(&c.commit),
                            tested: tested(c),
                        })
                        .collect(),
                    beside: beside.0,
                    covering: covering.0.as_ref().map(|v| CoveringVerdict {
                        at: rev(&v.revision),
                        result: "passed".into(),
                        ran: counted(&v.ran),
                        replayed: counted(&v.replayed),
                    }),
                    refused: None,
                };
                landing_started(line, &intent);
                line.log(
                    now,
                    Event::Landing {
                        ids: intent.ids.clone(),
                        from: intent.from.clone(),
                        to: intent.to.clone(),
                    },
                );
                line.doc.landing = Some(intent);
            }
            C::LandingRefused { words, .. } => landing_refused(line, by, &words.0),
            C::LandingDropped { found, .. } => landing_dropped(line, now, rev_or_none(found)),
            C::Landed { commits, how } => match how {
                form::LandedHow::Elsewhere => found_landed(line, by, commits),
                form::LandedHow::Tested | form::LandedHow::Beside => landed(line, by),
            },
            C::BranchMoved { from, to } => self.moved(line, now, rev(from), rev(to)),
            C::BranchCreated { made_from } => {
                self.created = true;
                line.doc.made_from = Some(made_from.0.clone());
                line.doc.held = None;
            }
            C::BranchSetAside { .. } => set_aside(line),
            C::BranchHeld { lacks, read } => {
                let (read, lacks) = (rev(read), rev(lacks));
                line.log(
                    now,
                    Event::Held {
                        read: read.clone(),
                        lacks: lacks.clone(),
                    },
                );
                line.doc.held = Some(BranchHold {
                    read,
                    lacks,
                    since: now.into(),
                });
            }
            C::BranchAccepted { lacked, revision } => {
                line.doc.held = None;
                line.doc.landed = Some(rev(revision));
                line.log(
                    now,
                    Event::Accepted {
                        revision: rev(revision),
                        lacked: rev(lacked),
                    },
                );
            }
            C::KeyHeld { of, .. } => match of {
                form::HoldOf::Settings => self.gate_held(line, now, change),
                form::HoldOf::Key => key_held(line, now, change),
            },
            C::KeyHoldEnded {
                check,
                of,
                revision,
            } => match of {
                form::HoldOf::Settings => self.gate_hold_ended(line, now, rev(revision)),
                form::HoldOf::Key => key_hold_ended(line, now, &check.0, rev(revision)),
            },
            C::LeadTaken {
                client, host, take, ..
            } => {
                line.log(
                    now,
                    Event::Took {
                        by: host.0.clone(),
                        from: line.doc.lead.clone(),
                    },
                );
                line.doc.lead = Some(host.0.clone());
                line.doc.take = counted(take);
                if !line.doc.clients.contains(&client.0) {
                    line.doc.clients.push(client.0.clone());
                }
            }
            C::ActStarted { act, kind, target } => line.doc.open_acts.push(OpenAct {
                id: act.0.clone(),
                kind: kind.into(),
                target: target.0.clone(),
            }),
            C::ActEnded { act, .. } => line.doc.open_acts.retain(|open| open.id != act.0),
            C::ReleaseDecided { places } => {
                line.doc.release.extend(places.iter().map(|p| p.0.clone()));
            }
            C::ChecksAsked {
                again,
                ask,
                checks,
                revision,
            } => asked(line, now, (&ask.0, again.0), checks, rev(revision)),
            C::AskFailed { ask, error } => {
                if let Some(a) = line.doc.asked.iter_mut().find(|a| a.id == ask.0) {
                    a.error = Some(error.0.clone());
                }
            }
            C::StartFailed {
                asked,
                host,
                step,
                system,
                words,
                ..
            } => {
                self.say_unstarted(line, now, None);
                self.unstarted = Some(Unstarted {
                    host: host.0.clone(),
                    system: system.0.clone(),
                    asked: asked.0,
                    step: step.0.clone(),
                    words: words.0.clone(),
                });
            }
            C::StartedAgain {
                asked,
                host,
                system,
                ..
            } => {
                let standing = &mut line.doc.start_failures;
                let of = (host.0.as_str(), system.0.as_deref(), asked.0);
                let events = start_failures::end_one(standing, of, now);
                for event in events {
                    line.log(now, event);
                }
            }
            _ => told(line, now, change),
        }
    }

    /// The end of the decision: what no later change of it said more of.
    /// Then the state of each submission is read from what the branch holds,
    /// and what waits for a hold is told of it.
    pub(super) fn finish(&mut self, line: &mut Line, by: Writer<'_>) {
        let now = by.at;
        // The end of the run stands in a later event.
        let results = std::mem::take(&mut self.results);
        let of = self.of.as_ref().and_then(|run| line.owner(&run.owner));
        if let Some(of) = of {
            say_results(line, now, &of.revision, &results);
        }
        self.say_unstarted(line, now, None);
        self.say_began(line, now, None);
        let leads = line.doc.lead.as_deref().is_none_or(|lead| lead == by.host);
        if self.took_in && leads {
            line.take_in();
        }
        line.derive_states();
        tell_held(line);
        line.keep_under_test(now);
        line.keep_steps(now);
        line.doc.prune_asked();
        *self = Reading::default();
    }

    /// The test of a combination began, in `place` where this decision takes
    /// a run of it.
    fn say_began(&mut self, line: &mut Line, now: &str, place: Option<&str>) {
        let Some(c) = self
            .began
            .take()
            .and_then(|id| line.candidate(&id).cloned())
        else {
            return;
        };
        line.log(
            now,
            Event::Testing {
                combination: c.revision,
                submissions: c.submissions,
                place: place.unwrap_or_default().into(),
            },
        );
    }

    /// The start that failed was that of `run`, or, for none, of the runner
    /// that lists a tree's tasks.
    fn say_unstarted(&mut self, line: &mut Line, now: &str, run: Option<&RunRef>) {
        let Some(failed) = self.unstarted.take() else {
            return;
        };
        let first = line.doc.first_combination().cloned();
        let claim = run.and_then(|run| run_of(line, run)?.1.claim.clone());
        let unstarted = start_failures::Unstarted {
            host: &failed.host,
            system: failed.system.as_deref(),
            asked: failed.asked,
            step: &failed.step,
            words: &failed.words,
            claimed: claim.as_ref().map(|c| c.at.as_str()),
            first: first.as_ref(),
        };
        let standing = &mut line.doc.start_failures;
        let events = match run {
            Some(_) => start_failures::note(standing, &unstarted, now),
            None => start_failures::note_unread(standing, &unstarted, now),
        };
        for event in events {
            line.log(now, event);
        }
    }

    /// A run is opened. A run that stands is opened again with other checks,
    /// or since a computer that lives may take it.
    fn opened(&mut self, line: &mut Line, now: &str, run: &RunRef, mut opened: SystemRun) {
        let every_check = !line.doc.verified;
        if let Some((_, r)) = run_of(line, run) {
            r.checks = opened.checks;
            r.no_executor = false;
            return;
        }
        // Runs in a row are counted from an ask that found none going.
        if let Some(a) = line.doc.asked.iter_mut().find(|a| a.id == run.owner) {
            let ours = |r: &SystemRun| r.state.done() || r.opened.as_deref() == Some(now);
            if opened.follows.is_none() && a.runs.iter().all(ours) {
                a.not_run_runs = 0;
            }
        }
        let mut tested = None;
        if let Some(c) = line.candidate_mut(&run.owner) {
            if c.state == CandidateState::Formed {
                c.every_check = every_check;
                c.opened = Some(now.into());
                self.began = Some(c.id.clone());
                tested = Some((
                    c.newest(),
                    Tested {
                        combination: c.revision.clone(),
                        on: c.on.clone(),
                        submissions: c.submissions.clone(),
                    },
                ));
            }
            c.state = CandidateState::Testing;
            c.passed_at = None;
        }
        if let Some((id, tested)) = tested {
            if let Some(s) = line.subs.get_mut(&id) {
                s.tested = Some(tested);
            }
        }
        let Some(x) = line.owner_mut(&run.owner) else {
            return;
        };
        // Why the run before it had no outcome goes with the run that
        // follows it.
        if let Some(before) = opened.follows.and_then(|i| x.runs.get_mut(i)) {
            opened.lost = before.lost.take();
        }
        let system = opened.system.clone();
        x.runs.push(opened);
        let (run, combination) = (x.runs.len() - 1, x.revision.clone());
        line.log(
            now,
            Event::Opened {
                combination,
                system,
                run,
            },
        );
    }

    fn claimed(
        &mut self,
        line: &mut Line,
        by: Writer<'_>,
        run: &RunRef,
        holder: &str,
        place: Option<&str>,
    ) {
        let now = by.at;
        // A branch that one computer decides keeps no claim of its own runs.
        let claims = line.doc.lead.is_some() || holder.starts_with("pool/");
        let Some((combination, r)) = run_of(line, run) else {
            return;
        };
        r.state = RunState::Claimed;
        r.place = place.map(str::to_string);
        r.claim = claims.then(|| Claim::new(holder, now));
        r.declined.remove(holder);
        r.no_executor = false;
        let system = r.system.clone();
        line.doc.next_place += 1;
        // A pool's claim is said once its job is started.
        if holder.starts_with("pool/") {
            return;
        }
        line.log(
            now,
            Event::Claimed {
                combination: combination.clone(),
                system,
                host: holder.into(),
                unanswered: None,
            },
        );
        if self.began.as_ref() == Some(&run.owner) {
            self.say_began(line, now, place);
        }
    }

    /// `run` left checks not run, and counts toward the runs in a row that
    /// did so where the decision says that it does.
    fn lost(&mut self, line: &mut Line, now: &str, run: RunRef, lost: LostRun, counts: bool) {
        let Some((combination, r)) = run_of(line, &run) else {
            return;
        };
        let not_run = lost.not_run.clone();
        r.lost = Some(lost);
        r.counted = counts;
        line.log(
            now,
            Event::Lost {
                combination,
                not_run,
            },
        );
        if counts {
            if let Some(x) = line.owner_mut(&run.owner) {
                *x.not_run_runs += 1;
            }
        }
        self.lost.insert(run);
    }

    /// The branch was found at another revision, or again at its own.
    fn moved(&mut self, line: &mut Line, now: &str, from: Rev, to: Rev) {
        let held = line.doc.held.take().is_some();
        let base = line.doc.base.as_ref() == Some(&to);
        if self.created {
            line.doc.landed = Some(to);
            return;
        }
        // Found again where it was before it was held, its verdict covers it
        // as before.
        if held && base {
            return;
        }
        if line.doc.base.is_some() && from != to {
            line.log(
                now,
                Event::Moved {
                    from,
                    to: to.clone(),
                },
            );
        }
        if let Some(at) = line.doc.base.take() {
            let verified = line.doc.verified;
            asks_stood_on(line, StoodOn { at, verified });
        }
        line.doc.base = Some(to);
        line.doc.verified = false;
        // Nor is a verdict that covers it named.
        line.doc.covered_by = None;
    }
}

impl Reading {
    /// A run ended, with the results that this decision records of it. Said
    /// again of a run that ended, its end is read as this one.
    fn ended(
        &mut self,
        line: &mut Line,
        by: Writer<'_>,
        files: &dyn Files,
        run: &RunRef,
        change: &form::Change,
    ) {
        let form::Change::RunEnded {
            detail,
            kept_out,
            never_cached,
            outcomes: ends,
            output,
            page,
            pushed,
            timed_out,
            untaken,
            why,
            ..
        } = change
        else {
            return;
        };
        let now = by.at;
        self.say_unstarted(line, now, Some(run));
        let results = std::mem::take(&mut self.results);
        let Some((combination, r)) = run_of(line, run) else {
            return;
        };
        let (system, before) = (r.system.clone(), r.lost.clone());
        let again = r.state.done();
        let r_of_host = r.holder().is_none_or(|h| !h.starts_with("pool/"));
        let mut outcomes: BTreeMap<String, CheckOutcome> = ends
            .iter()
            .map(|e| (e.check.0.clone(), outcome_of(e)))
            .collect();
        let printed = printed_of(output, files);
        // A pool's job that refused the tree decides nothing by it.
        let mut settings = Vec::new();
        if let Some(read) = outcomes.get(SETTINGS_CHECK) {
            let end = ends.iter().find(|e| e.check.0 == SETTINGS_CHECK);
            let why = end.and_then(|e| e.why.0.as_deref());
            let why = why.filter(|_| *read == CheckOutcome::Failed);
            settings = refused_of(printed.as_ref(), why);
            if *read != CheckOutcome::Failed {
                outcomes.remove(SETTINGS_CHECK);
            }
        }
        let any_failed = outcomes.values().any(|o| *o == CheckOutcome::Failed);
        let undecided = outcomes
            .values()
            .any(|o| matches!(o, CheckOutcome::None { .. } | CheckOutcome::Unproven));
        // Beside what failed, why says what the run's reader is told of it.
        let beside = why.0.clone().filter(|_| any_failed && !undecided);
        let ended = Ended {
            at: now.into(),
            outcomes,
            timed_out: timed_out.0,
            why: why.0.clone().filter(|_| beside.is_none()),
            untaken: untaken.0,
            never_cached: names(never_cached),
            settings,
            unproven: unproven_of(ends, &results),
            quarantine_unread: beside
                .as_deref()
                .and_then(|w| wire::Told::read(w).quarantine_unread),
            files_pushed: *pushed,
        };
        if again {
            if let Some((_, r)) = run_of(line, run) {
                let at = r.ended.take().map_or_else(|| now.into(), |e| e.at);
                r.ended = Some(Ended { at, ..ended });
            }
            return;
        }
        let log = printed
            .filter(|printed| !printed.nothing())
            // A pool's job says what it printed on its own page.
            .or_else(|| {
                let run = page.0.clone().filter(|_| any_failed)?;
                Some(Printed {
                    run: Some(run),
                    ..Printed::default()
                })
            });
        let failed = failed_of(ends, &ended, &results, system.as_deref(), log.as_ref());
        let said = Said {
            detail: detail.0.as_ref().map(|d| RunDetail {
                took_ms: counted_or_none(&d.took_ms),
                estimate_ms: counted_or_none(&d.estimate_ms),
                changed: d.changed.iter().map(|p| p.0.clone()).collect(),
            }),
            kept_out: names(kept_out),
            beside: beside.as_deref().map(wire::Told::read).unwrap_or_default(),
        };
        said_of(
            line,
            by,
            &combination,
            &ended,
            &results,
            said,
            files,
            &run.owner,
        );
        line.add_failed(&run.owner, run.run, failed);
        // What a run read failed printed is kept, or was gone before it was
        // read; a pool's own log alone says what its job printed.
        let of_host = r_of_host && !self.lapsed.contains_key(run);
        let last = undecided
            && line
                .owner_mut(&run.owner)
                .is_some_and(|x| *x.not_run_runs >= NOT_RUN_BOUND);
        let read_failed = any_failed || ended.timed_out || last;
        let gone = of_host && read_failed && ended.settings.is_empty();
        if log.is_some() || gone {
            let passed = |check: &String| {
                let end = ended.outcomes.get(check);
                matches!(end, Some(CheckOutcome::Passed))
            };
            let (run_log, checks) = log.map(|l| (l.run, l.checks)).unwrap_or_default();
            let of = RunLog {
                system: system.clone(),
                log: run_log,
                passed: checks.into_iter().filter(|(c, _)| passed(c)).collect(),
            };
            line.add_run_log(&run.owner, run.run, of);
        }
        // A run that decided nothing counts on each submission it held.
        line.count_no_outcome(&run.owner, &ended);
        let decided = ended.outcomes.values();
        let decided = decided
            .into_iter()
            .any(|o| !matches!(o, CheckOutcome::None { .. }));
        let words = ended.why.clone();
        let Some((_, r)) = run_of(line, run) else {
            return;
        };
        r.state = RunState::Ended;
        // Why its last run had no outcome goes once a report is read.
        r.lost = match self.lapsed.get(run) {
            Some(host) if !decided => Some(LostRun {
                host: host.clone(),
                system: system.clone(),
                not_run: left_not_run(&ended),
            }),
            _ => before.filter(|_| self.lost.contains(run) || !decided),
        };
        r.ended = Some(ended);
        line.log(
            now,
            Event::Ended {
                combination,
                system,
                run: run.run,
                why: words,
            },
        );
        self.ended.insert(run.clone());
    }

    /// The branch waits on what its own settings lack. Said anew in one
    /// decision, each such check takes the place of those before it.
    fn gate_held(&mut self, line: &mut Line, now: &str, change: &form::Change) {
        let form::Change::KeyHeld {
            check,
            combination,
            revision,
            submissions,
            why,
            ..
        } = change
        else {
            return;
        };
        let entry = HeldEntry {
            check: check.0.clone(),
            why: why.0.clone(),
        };
        let ids = numbers(submissions);
        let first = !std::mem::replace(&mut self.gate_said, true);
        if let Some(hold) = &mut line.doc.gate_held {
            if first {
                hold.entries.clear();
                hold.at = rev(revision);
                hold.ids = ids;
            }
            hold.entries.push(entry);
            return;
        }
        let found = combination.0.as_deref().and_then(|id| line.candidate(id));
        let found = found.map_or_else(|| rev(revision), |c| c.revision.clone());
        line.log(
            now,
            Event::GateHeld {
                entries: vec![entry.clone()],
                combination: found,
                ids: ids.clone(),
            },
        );
        line.doc.gate_held = Some(GateHold {
            entries: vec![entry],
            at: rev(revision),
            ids,
            since: now.into(),
        });
    }

    /// The wait on what the branch's own settings lack ended, once for each
    /// check that one decision says it of.
    fn gate_hold_ended(&mut self, line: &mut Line, now: &str, at: Rev) {
        if std::mem::replace(&mut self.gate_ended, true) {
            return;
        }
        let Some(hold) = line.doc.gate_held.take() else {
            return;
        };
        let revision = someone_waits(line, &hold.ids).then_some(at);
        line.log(
            now,
            Event::GateHoldEnded {
                entries: hold.entries,
                revision,
            },
        );
    }
}

/// Whether one of the submissions `ids` still waits in the queue. A wait
/// that ends with nobody left to wait ended at no revision that mends it.
fn someone_waits(line: &Line, ids: &[u64]) -> bool {
    let queued = |id: &u64| line.subs.get(id).is_some_and(|s| !s.state.is_out());
    ids.iter().any(queued)
}

/// The wait on the file that a check's key names ended.
fn key_hold_ended(line: &mut Line, now: &str, check: &str, at: Rev) {
    let Some(hold) = line.doc.key_held.take_if(|h| h.check == check) else {
        return;
    };
    let revision = someone_waits(line, &hold.ids).then_some(at);
    line.log(
        now,
        Event::KeyHoldEnded {
            check: hold.check,
            revision,
        },
    );
}

/// Each check that a run ended with no outcome for, with why.
fn left_not_run(ended: &Ended) -> Vec<NotRun> {
    let none = ended.outcomes.iter().filter_map(|(task, o)| match o {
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

/// What the settings check refused, as what the run `printed` holds it. A
/// computer that does not hold that reads the words `why` of the run's end.
fn refused_of(printed: Option<&Printed>, why: Option<&str>) -> Vec<sluice_seams::SettingsRefusal> {
    match printed {
        Some(printed) if !printed.settings.is_empty() => printed.settings.clone(),
        _ => vec![sluice_seams::SettingsRefusal {
            file: match why {
                Some(_) => String::new(),
                None => POLICY_PATH.into(),
            },
            line: None,
            gate: None,
            entry: None,
            why: why
                .unwrap_or("what the check refused is kept on the computer that ran it")
                .into(),
            rule: None,
            sluice: None,
        }],
    }
}

/// What the end of a run says that it printed, where this computer holds it.
fn printed_of(output: &form::FileOrNone, files: &dyn Files) -> Option<Printed> {
    let file = output.0.as_ref()?;
    files.output(&file.digest.0, file.host.0.as_deref())
}

fn outcome_of(e: &form::CheckEnd) -> CheckOutcome {
    match e.outcome {
        form::EndOutcome::Passed => CheckOutcome::Passed,
        form::EndOutcome::Failed => CheckOutcome::Failed,
        form::EndOutcome::Unproven => CheckOutcome::Unproven,
        form::EndOutcome::None => CheckOutcome::None {
            why: e.why.0.clone().unwrap_or_default(),
        },
    }
}

/// Each check that failed in a run, from its own end: with the key of its
/// result where it has one, or else with why it was not run or with the
/// tasks that failed it. The verdict says each of them whole.
fn failed_of(
    ends: &[form::CheckEnd],
    ended: &Ended,
    results: &[Heard],
    system: Option<&str>,
    log: Option<&Printed>,
) -> Vec<FailedTask> {
    let failed = |check: &str| ended.outcomes.get(check) == Some(&CheckOutcome::Failed);
    let of = |check: &str| results.iter().rev().find(|r| r.check == check && r.failed);
    let failing: Vec<String> = results
        .iter()
        .filter(|r| r.failed && failed(&r.check))
        .map(|r| r.check.clone())
        .collect();
    let mut all = Vec::new();
    for e in ends {
        if !failed(&e.check.0) || e.check.0 == SETTINGS_CHECK {
            continue;
        }
        let result = of(&e.check.0);
        let why = e.why.0.clone();
        // A check that has a result under no failed key is failed by the
        // tasks that it depends on.
        let failed_by = match (result, &why) {
            (None, None) if !ended.timed_out => match &e.failed_by.0 {
                Some(by) => vec![by.clone()],
                None => failing.clone(),
            },
            _ => Vec::new(),
        };
        let more = counted(&e.failed_by_left_out);
        let left_out = if failed_by.is_empty() { 0 } else { more };
        let own = |r: &Heard| r.system.clone();
        all.push(FailedTask {
            task: e.check.0.clone(),
            hash: result.map(|r| r.key.clone()).unwrap_or_default(),
            log: log
                .filter(|_| failed_by.is_empty())
                .and_then(|l| l.of(&e.check.0)),
            flaky: None,
            system: result.and_then(own).or(system.map(str::to_string)),
            not_run: why.clone().filter(|_| result.is_none()),
            failed_by,
            failed_by_left_out: left_out,
            unsigned: why.filter(|_| result.is_some()),
            unsigned_pass: None,
            settings: Vec::new(),
        });
    }
    // A task that a check was failed by comes before it.
    let by: BTreeSet<String> = all.iter().flat_map(|f| f.failed_by.clone()).collect();
    all.sort_by_key(|f| !by.contains(&f.task));
    all
}

/// A line for each result of a run of `combination`.
fn say_results(line: &mut Line, now: &str, combination: &Rev, results: &[Heard]) {
    for r in results {
        let (task, hash) = (r.check.clone(), r.key.clone());
        let outcome = match r.failed {
            true => sluice_seams::Outcome::Fail,
            false => sluice_seams::Outcome::Pass,
        };
        let combination = combination.clone();
        line.log(
            now,
            match r.replayed {
                false => Event::Ran {
                    combination,
                    task,
                    hash,
                    outcome,
                    host: r.host.clone().unwrap_or_default(),
                },
                true => Event::Replayed {
                    combination,
                    task,
                    hash,
                    outcome,
                    from_run_at: None,
                },
            },
        );
    }
}

/// Each replay among `ends` that no counted pass proves, with the key that
/// `results` gives it.
fn unproven_of(ends: &[form::CheckEnd], results: &[Heard]) -> Vec<UnprovenKey> {
    let of = |e: &&form::CheckEnd| matches!(e.outcome, form::EndOutcome::Unproven);
    let key = |check: &str| {
        let r = results.iter().find(|r| r.check == check);
        r.map(|r| r.key.clone()).unwrap_or_default()
    };
    let read = |e: &form::CheckEnd| UnprovenKey {
        task: e.check.0.clone(),
        key: key(&e.check),
        why: e.why.0.clone().unwrap_or_default(),
    };
    ends.iter().filter(of).map(read).collect()
}

/// What a run's end says beside its outcomes.
struct Said {
    detail: Option<RunDetail>,
    kept_out: Vec<String>,
    beside: wire::Told,
}

/// The lines of a run's end that no outcome gives, and the counts of what it
/// ran and replayed.
#[allow(clippy::too_many_arguments)]
fn said_of(
    line: &mut Line,
    by: Writer<'_>,
    combination: &Rev,
    ended: &Ended,
    results: &[Heard],
    said: Said,
    files: &dyn Files,
    owner: &str,
) {
    let now = by.at;
    say_results(line, now, combination, results);
    let beside = said.beside;
    if let Some(why) = beside.quarantine_unread {
        line.log(
            now,
            Event::QuarantineUnread {
                combination: combination.clone(),
                why,
            },
        );
    }
    let of_executor = beside.refused.is_some() || beside.refusals_unread.is_some();
    if said.detail.is_some() || !said.kept_out.is_empty() || of_executor {
        line.log(
            now,
            Event::Detail {
                combination: combination.clone(),
                system: results.iter().find_map(|r| r.system.clone()),
                detail: said.detail.unwrap_or_default(),
                kept_out: said.kept_out,
                refusals_unread: beside.refusals_unread,
                refused: beside.refused,
            },
        );
    }
    // A check that passed with failed tests passed since each of them is in
    // quarantine.
    let mut quarantined = Vec::new();
    for r in results.iter().filter(|r| r.failed) {
        if ended.outcomes.get(&r.check) != Some(&CheckOutcome::Passed) {
            continue;
        }
        let tests = r.tests.as_deref().and_then(|d| files.read(d));
        let tests = tests.and_then(|b| serde_json::from_slice::<RecordedTests>(&b).ok());
        let tests = tests.map(|t| t.failed().to_vec()).unwrap_or_default();
        line.log(
            now,
            Event::Quarantined {
                combination: combination.clone(),
                task: r.check.clone(),
                tests: tests.clone(),
            },
        );
        quarantined.push((r.check.clone(), tests));
    }
    let unproven = ended.unproven.clone();
    if !unproven.is_empty() {
        line.log(
            now,
            Event::Unproven {
                combination: combination.clone(),
                tasks: unproven.iter().map(|u| u.task.clone()).collect(),
                keys: unproven,
            },
        );
    }
    let uncounted = |o: &CheckOutcome| matches!(o, CheckOutcome::None { why } if why == super::checks::UNCOUNTED);
    let tasks: Vec<String> = ended
        .outcomes
        .iter()
        .filter(|(_, o)| uncounted(o))
        .map(|(task, _)| task.clone())
        .collect();
    if !tasks.is_empty() {
        line.log(
            now,
            Event::Uncounted {
                combination: combination.clone(),
                tasks,
                host: by.host.into(),
            },
        );
    }
    if let Some(c) = line.candidate_mut(owner) {
        let replayed = results.iter().filter(|r| r.replayed).count();
        c.ran += results.len() - replayed;
        c.replayed += replayed;
        c.quarantined.extend(quarantined);
    }
}

fn not_run_of(n: &form::NotRun) -> NotRun {
    NotRun {
        task: n.task.0.clone(),
        reason: n.reason.0.clone(),
        key: n.key.0.clone(),
        file: None,
    }
}

/// The run that `run` names, to change it, with what it runs at.
pub(super) fn run_of<'l>(line: &'l mut Line, run: &RunRef) -> Option<(Rev, &'l mut SystemRun)> {
    let x = line.owner_mut(&run.owner)?;
    let revision = x.revision;
    Some((revision, x.runs.get_mut(run.run)?))
}

/// Queue the word of `outcome` for the reader of submission `id`.
fn owe(line: &mut Line, id: u64, outcome: DecidedRecord) {
    owe_as(line, id, format!("{id}:{}", outcome.word()), outcome);
}

/// `outcome` of submission `id` is owed to whoever asked for it, under
/// `key`.
fn owe_as(line: &mut Line, id: u64, key: String, outcome: DecidedRecord) {
    let sub = line.subs.get(&id);
    let host = sub.and_then(|s| s.from.host.clone());
    let drive = sub.and_then(|s| s.drive.clone());
    line.push_outcome(OutboxItem {
        id: key,
        submission: id,
        host,
        drive,
        refused: false,
        outcome,
    });
}

/// Each submission that the hold on a key keeps waiting is told of it once
/// (`a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`).
fn tell_held(line: &mut Line) {
    let kept = line.kept_by_hold();
    let Some(hold) = &mut line.doc.key_held else {
        return;
    };
    let untold: Vec<u64> = kept
        .into_iter()
        .filter(|id| !hold.told.contains(id))
        .collect();
    hold.told.extend(&untold);
    let hold = hold.clone();
    for id in untold {
        owe_as(line, id, hold.notice_key(id), hold.told_as());
    }
}

/// The checks that a combination drops with their tasks: no result of them
/// is asked for.
fn not_asked(line: &mut Line, now: &str, combination: &str, outcomes: &[form::CheckEnd]) {
    let Some(c) = line.candidate_mut(combination) else {
        return;
    };
    c.not_asked = outcomes.iter().map(|e| e.check.0.clone()).collect();
    let (combination, checks) = (c.revision.clone(), c.not_asked.clone());
    line.log(
        now,
        Event::NotAsked {
            combination,
            checks,
        },
    );
}

fn submitted(line: &mut Line, now: &str, change: &form::Change) {
    let form::Change::Submitted {
        after,
        agent,
        attempt,
        drive,
        from_head,
        group,
        head,
        host,
        priority,
        subject,
        submission,
        submitted_at,
        takes,
        work,
        ..
    } = change
    else {
        return;
    };
    let id = number(submission);
    let landing = line.doc.landing.as_ref();
    let waits = landing.is_some_and(|l| l.refused.is_some());
    line.subs.insert(
        id,
        Submission {
            schema: SUBMISSION_SCHEMA.into(),
            id,
            uid: None,
            branch: line.branch.clone(),
            head: rev(head),
            from: Submitter {
                agent: agent.0.clone(),
                worktree: work.0.clone(),
                path: None,
                head: from_head.0.clone(),
                host: host.0.clone(),
                session: None,
            },
            submitted: submitted_at.0.clone(),
            after: numbers(after),
            priority: priority.0,
            attempt: counted(attempt),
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
            held: None,
            subject: subject.0.clone(),
            beside: None,
            covered_by: None,
            act: group.0.as_deref().and_then(|g| g.parse().ok()),
            trace: None,
            drive: drive.0.clone(),
            takes: takes.0.as_ref().map(|t| t.branch.0.clone()),
            under_test_ms: 0,
            under_test_since: None,
            runs_with_no_outcome: 0,
            span: None,
            step: Some(InStep::new(QueueStep::Intake, now)),
            sent_back: None,
        },
    );
    line.log(
        now,
        Event::Submitted {
            id,
            head: rev(head),
        },
    );
}

fn conflicted(line: &mut Line, by: Writer<'_>, id: u64, paths: &[form::Path], with: &[u64]) {
    let now = by.at;
    let paths: Vec<String> = paths.iter().map(|p| p.0.clone()).collect();
    let met = with.iter().filter_map(|id| line.subs.get(id));
    let contested: Vec<sluice_seams::Contested> = met
        .map(|s| sluice_seams::Contested {
            id: s.id,
            from: Submitter {
                path: None,
                session: None,
                ..s.from.clone()
            },
        })
        .collect();
    let Some(s) = line.subs.get_mut(&id) else {
        return;
    };
    s.state = State::Conflict;
    s.sent_back = Some(SentBack {
        name: WayBack::Conflicting,
        at: now.into(),
    });
    s.conflict = Some(ConflictRecord {
        paths: paths.clone(),
        with: contested.clone(),
    });
    line.log(
        now,
        Event::Conflict {
            id,
            paths: paths.clone(),
            with: with.to_vec(),
        },
    );
    owe(
        line,
        id,
        DecidedRecord::Conflict {
            paths,
            with: contested,
        },
    );
}

fn started(line: &mut Line, now: &str, run: &RunRef, handle: &str, since: &str) {
    let Some((combination, r)) = run_of(line, run) else {
        return;
    };
    r.state = RunState::Running;
    // A pool's job that names no handle of its own is known by its claim.
    let by_claim = r.holder().is_some_and(|h| h == handle);
    r.run = (!by_claim).then(|| RunHandle(handle.into()));
    r.running = Some(since.into());
    let system = r.system.clone();
    // How long a pool took from its dispatch to the start is kept for its
    // usual start.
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

/// A combination's verdict, with each check that failed. One that passed
/// and is read again as failed is so for the passes that no signed result
/// bears out.
fn judged(
    line: &mut Line,
    now: &str,
    combination: &str,
    failed: &[form::FailedCheck],
    result: &form::CombinationResult,
    window: usize,
    refused: Option<Vec<sluice_seams::SettingsRefusal>>,
) {
    let branch = line.branch.clone();
    let Some(c) = line.candidate(combination) else {
        return;
    };
    let mut all: Vec<FailedTask> = Vec::new();
    for f in failed {
        let mut f = failed_task(f);
        // What the run said of it that a verdict does not: where its output
        // is, and what the settings check refused.
        let of_run = c
            .failed
            .iter()
            .find(|own| own.task == f.task && own.hash == f.hash && own.system == f.system);
        f.log = of_run.and_then(|own| own.log.clone());
        // One that passed here and is blamed for an earlier fail names what
        // it printed as it passed.
        if f.log.is_none() && f.flaky.is_some() {
            let runs = c.run_logs.iter().filter(|r| r.system == f.system);
            f.log = runs
                .rev()
                .find_map(|r| r.passed.get(&f.task).or(r.log.as_ref()).cloned());
        }
        if f.task == SETTINGS_CHECK {
            let ends = c.runs.iter().filter_map(|r| r.ended.as_ref());
            f.settings = match &refused {
                Some(refused) => refused.clone(),
                None => ends.flat_map(|e| e.settings.clone()).collect(),
            };
        }
        if let Some(k) = f.flaky.as_mut().filter(|k| k.other.branch == branch) {
            k.other.log = kept_log(line, c, &f.task, &k.other.combination);
        }
        all.push(f);
    }
    let unsigned: Vec<String> = all
        .iter()
        .filter(|f| f.unsigned_pass.is_some())
        .map(|f| f.task.clone())
        .collect();
    let Some(c) = line.candidate_mut(combination) else {
        return;
    };
    c.failed = all;
    c.state = match result {
        form::CombinationResult::Passed => CandidateState::Passed,
        form::CombinationResult::Failed => CandidateState::Failed,
        form::CombinationResult::TimedOut => CandidateState::TimedOut,
        form::CombinationResult::NotPassed => CandidateState::NotPassed,
    };
    c.passed_at = (c.state == CandidateState::Passed).then(|| now.into());
    let event = match unsigned.is_empty() {
        true => Event::Result {
            combination: c.revision.clone(),
            result: c.result_word().into(),
            failed: c.failed.iter().map(|f| f.task.clone()).collect(),
        },
        false => Event::Unsigned {
            combination: c.revision.clone(),
            checks: unsigned,
        },
    };
    line.doc.window = window;
    line.log(now, event);
}

/// Where the output of `task` in a combination of this branch is kept.
fn kept_log(line: &Line, own: &Candidate, task: &str, combination: &Rev) -> Option<String> {
    let of = |failed: &[FailedTask]| {
        let f = failed.iter().find(|f| f.task == task)?;
        f.log.clone()
    };
    let formed = line.doc.candidates.iter();
    let blamed = line.subs.values().filter(|s| {
        let tested = s.tested.as_ref();
        tested.is_some_and(|t| t.combination == *combination)
    });
    formed
        .filter(|c| c.revision == *combination && c.id != own.id)
        .find_map(|c| of(&c.failed))
        .or_else(|| blamed.into_iter().find_map(|s| of(&s.failed)))
}

fn failed_task(f: &form::FailedCheck) -> FailedTask {
    FailedTask {
        task: f.task.0.clone(),
        hash: f.hash.0.clone().unwrap_or_default(),
        log: None,
        flaky: f.flaky.0.as_ref().map(|k| FlakyKey {
            here: outcome(&k.here),
            at: k.at.0.clone(),
            host: k.host.0.clone(),
            other: Recorded {
                outcome: outcome(&k.other.outcome),
                at: k.other.at.0.clone(),
                branch: k.other.branch.0.clone(),
                combination: rev(&k.other.revision),
                host: k.other.host.0.clone(),
                worktree: None,
                log: None,
            },
        }),
        system: f.system.0.clone(),
        not_run: f.not_run.0.clone(),
        failed_by: names(&f.failed_by),
        failed_by_left_out: counted(&f.failed_by_left_out),
        unsigned: f.unsigned.0.clone(),
        unsigned_pass: f.unsigned_pass.0.clone(),
        settings: Vec::new(),
    }
}

fn outcome(o: &form::Outcome) -> sluice_seams::Outcome {
    match o {
        form::Outcome::Pass => sluice_seams::Outcome::Pass,
        form::Outcome::Fail => sluice_seams::Outcome::Fail,
    }
}

/// A landing that was decided does not go on. One that the remote refused
/// with the branch where it was expected goes for a submission that left.
fn landing_dropped(line: &mut Line, now: &str, found: Option<Rev>) {
    let Some(landing) = line.doc.landing.clone() else {
        return;
    };
    line.doc.landing = None;
    for id in &landing.ids {
        let held = |s: &&mut Submission| matches!(s.state, State::Landing | State::Refused);
        if let Some(s) = line.subs.get_mut(id).filter(held) {
            s.state = State::Queued;
            s.tested = None;
            s.result = None;
            s.covered_by = None;
        }
    }
    // The branch refused nothing where it stands as it was expected.
    if found.as_ref() == Some(&landing.from) {
        return;
    }
    line.log(
        now,
        Event::Refused {
            ids: landing.ids,
            expected: landing.from,
            found,
        },
    );
}

/// The branch held the work of `commits` already.
fn found_landed(line: &mut Line, by: Writer<'_>, commits: &[form::Commit]) {
    let now = by.at;
    let ids = commits.iter().map(|c| number(&c.submission)).collect();
    let Some(to) = commits.last().map(|c| rev(&c.commit)) else {
        return;
    };
    for c in commits {
        let id = number(&c.submission);
        let Some(s) = line.subs.get_mut(&id) else {
            continue;
        };
        s.state = State::Landed;
        s.landed_as = Some(rev(&c.commit));
        s.landed_elsewhere = true;
        s.held = None;
        owe(
            line,
            id,
            DecidedRecord::Landed {
                landed_as: rev(&c.commit),
                beside: false,
                covered_by: None,
            },
        );
    }
    line.log(now, Event::FoundLanded { ids, to });
}

/// The branch was moved aside with every commit on it: the name's queue
/// begins anew, and counts on.
fn set_aside(line: &mut Line) {
    let doc = &mut line.doc;
    doc.base = None;
    doc.landed = None;
    doc.verified = false;
    doc.covered_by = None;
    doc.candidates.clear();
    doc.landing = None;
    doc.held = None;
    doc.key_held = None;
    doc.gate_held = None;
    doc.made_from = None;
    doc.asked.clear();
    doc.merged = None;
    doc.after_merge_asks.clear();
}

fn key_held(line: &mut Line, now: &str, change: &form::Change) {
    let form::Change::KeyHeld {
        check,
        combination,
        file,
        revision,
        submissions,
        why,
        ..
    } = change
    else {
        return;
    };
    let ids = numbers(submissions);
    // More submissions wait for the hold that stands.
    if let Some(hold) = &mut line.doc.key_held {
        if hold.check == check.0 && hold.file == file.0 {
            hold.ids = ids;
            return;
        }
    }
    let found = combination.0.as_deref().and_then(|id| line.candidate(id));
    let found = found.map_or_else(|| rev(revision), |c| c.revision.clone());
    line.log(
        now,
        Event::KeyHeld {
            check: check.0.clone(),
            file: file.0.clone(),
            combination: found,
            ids: ids.clone(),
        },
    );
    line.doc.key_held = Some(KeyHold {
        check: check.0.clone(),
        file: file.0.clone(),
        why: why.0.clone(),
        at: rev(revision),
        ids,
        since: now.into(),
        told: Vec::new(),
    });
}

/// Checks were asked for. Said with none, the ask has the runs that it
/// wanted, and its last step went on.
fn asked(
    line: &mut Line,
    now: &str,
    (id, again): (&str, bool),
    checks: &[form::AskedCheck],
    revision: Rev,
) {
    let at = line.doc.asked.iter().position(|a| a.id == id);
    if checks.is_empty() {
        if let Some(a) = at.map(|at| &mut line.doc.asked[at]) {
            a.error = None;
            for c in &mut a.checks {
                c.wanted = false;
            }
        }
        return;
    }
    let listed = checks.iter().filter(|c| c.listed.0);
    let listed: Vec<String> = listed.map(|c| c.check.0.clone()).collect();
    if !listed.is_empty() {
        list_asked(line, now, id, &revision, listed);
    }
    let mut a = match at {
        // One asked for again is the last asked.
        Some(at) => line.doc.asked.remove(at),
        None => {
            line.doc.next_place += 1;
            AskedChecks {
                id: id.into(),
                revision,
                again,
                checks: Vec::new(),
                runs: Vec::new(),
                failed: BTreeMap::new(),
                run_logs: BTreeMap::new(),
                not_run_runs: 0,
                stood_on: Vec::new(),
                error: None,
            }
        }
    };
    for c in checks {
        let check = AskedCheck {
            check: c.check.0.clone(),
            tasks: names(&c.tasks),
            at: now.into(),
            by: c.by.0.clone(),
            wanted: c.wanted.0,
            listed: c.listed.0,
            others: c.others.0,
        };
        match a.checks.iter_mut().find(|x| x.check == check.check) {
            Some(x) => x.asked_again(check),
            None => a.checks.push(check),
        }
    }
    line.doc.asked.push(a);
}

/// The branch's own list, `checks` of it, is asked for at `revision` by the
/// ask `id`. The first of such asks at a commit takes the place of what still
/// waits of the list at every other one.
fn list_asked(line: &mut Line, now: &str, id: &str, revision: &Rev, checks: Vec<String>) {
    if !line.doc.list_asked_at(revision) {
        let older = line.doc.asked.iter_mut();
        for a in older.filter(|a| a.id != id && !a.again) {
            a.list_moves_on(now);
        }
        line.doc.after_merge_asks.push(ListAsk {
            revision: revision.clone(),
            checks: Vec::new(),
        });
        let over = line.doc.after_merge_asks.len();
        let over = over.saturating_sub(KEPT_LIST_ASKS);
        line.doc.after_merge_asks.drain(..over);
    }
    let mut asks = line.doc.after_merge_asks.iter_mut().rev();
    if let Some(ask) = asks.find(|a| a.revision == *revision) {
        for check in checks {
            if !ask.checks.contains(&check) {
                ask.checks.push(check);
            }
        }
    }
}

/// What a computer says of itself or of its own copy of the branch: no
/// verdict reads it.
fn told(line: &mut Line, now: &str, change: &form::Change) {
    use form::Change as C;
    match change {
        C::PlaceReleased {
            failed,
            forced,
            gone,
            place,
            ran,
            worktree,
        } => {
            line.doc.release.retain(|p| *p != place.0);
            line.doc.failed_releases.retain(|f| f.place != place.0);
            let (place, worktree) = (place.0.clone(), worktree.0.clone());
            line.log(
                now,
                match gone.0 {
                    true => Event::Gone {
                        place,
                        worktree,
                        ran: ran.0,
                        failed: failed.0.clone(),
                    },
                    false => Event::Released {
                        place,
                        worktree,
                        accepted: forced.0.clone(),
                    },
                },
            );
        }
        C::ReleaseFailed {
            failed,
            host,
            place,
            stopped,
            tries,
        } => {
            // A preview's place is none of the branch's to let go.
            let preview = place.0.strip_prefix(wire::PREVIEW);
            if preview.is_none() {
                line.doc.failed_releases.retain(|f| f.place != place.0);
                line.doc.failed_releases.push(FailedRelease {
                    place: place.0.clone(),
                    failed: failed.0.clone(),
                    tries: counted(tries),
                    at: now.into(),
                    stopped: stopped.0,
                    // Named where other hosts hold checkouts of the branch.
                    host: line.doc.lead.as_ref().map(|_| host.0.clone()),
                });
                if stopped.0 {
                    line.doc.release.retain(|p| *p != place.0);
                }
            }
            line.log(
                now,
                Event::ReleaseFailed {
                    place: preview.unwrap_or(&place.0).into(),
                    failed: failed.0.clone(),
                    tries: counted(tries),
                    held: stopped.0,
                },
            );
        }
        C::CopyBehind {
            holds,
            host,
            lacks,
            why,
        } => {
            let since = line.doc.copies.get(&host.0).map(|e| e.since.clone());
            line.log(
                now,
                Event::CopyBehind {
                    host: host.0.clone(),
                    at: rev_or_none(holds),
                    lacks: rev(lacks),
                    why: why.0.clone(),
                },
            );
            let copy = CopyBehind {
                at: rev_or_none(holds),
                lacks: rev(lacks),
                why: why.0.clone(),
                since: since.unwrap_or_else(|| now.into()),
            };
            line.doc.copies.insert(host.0.clone(), copy);
        }
        C::CopyLevelled { holds, host, .. } => {
            line.doc.copies.remove(&host.0);
            if let Some(at) = rev_or_none(holds) {
                line.log(
                    now,
                    Event::CopyLevelled {
                        host: host.0.clone(),
                        at,
                    },
                );
            }
        }
        C::WriteRefused {
            command,
            first_at,
            from,
            host,
            last_at,
            ref_,
            times,
            to,
        } => {
            let cause = RefusedWrite {
                host: host.0.clone(),
                reference: ref_.0.clone(),
                command: command_of(&command.0),
                times: counted(times),
                first: first_at.0.clone(),
                last: last_at.0.clone(),
                from: rev(from),
                to: rev_or_none(to),
            };
            // A cause that stands counts one more write, and a new one is
            // logged.
            let causes = &mut line.doc.refused_writes;
            if let Some(standing) = causes.iter_mut().find(|c| c.key() == cause.key()) {
                *standing = cause;
                return;
            }
            causes.push(cause.clone());
            line.log(
                now,
                Event::Protected {
                    reference: cause.reference,
                    from: cause.from,
                    to: cause.to,
                    by: command.0.clone(),
                    host: Some(cause.host),
                },
            );
        }
        C::WriteRefusalEnded {
            command,
            host,
            ref_,
            ..
        } => {
            let causes = &mut line.doc.refused_writes;
            let key = (host.0.as_str(), ref_.0.as_str(), command.0.as_str());
            let Some(at) = causes.iter().position(|c| c.key() == key) else {
                return;
            };
            let cause = causes.remove(at);
            // It ended a day after its last write, or now, where the host
            // had more than are kept.
            let ended = ends(&cause)
                .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
                .filter(|t| t.as_str() <= now)
                .unwrap_or_else(|| now.into());
            line.log(
                &ended,
                Event::ProtectedEnded {
                    host: cause.host,
                    reference: cause.reference,
                    command: cause.command,
                    times: cause.times,
                    first: cause.first,
                    last: cause.last,
                },
            );
        }
        C::ProofMissing {
            host,
            runs,
            since_at,
            why,
        } => {
            let standing = &mut line.doc.proof_missing;
            let same = |p: &&mut ProofMissing| p.host == host.0 && p.why == why.0;
            if let Some(p) = standing.iter_mut().find(same) {
                p.runs = counted(runs);
                return;
            }
            standing.push(ProofMissing {
                host: host.0.clone(),
                why: why.0.clone(),
                since: since_at.0.clone(),
                runs: counted(runs),
            });
            line.log(
                now,
                Event::ProofMissing {
                    host: host.0.clone(),
                    why: why.0.clone(),
                },
            );
        }
        C::ReadRefused {
            asked,
            host,
            of,
            remote,
            said,
            ..
        } => line.log(
            now,
            Event::ReadRefused {
                host: host.0.clone(),
                remote: remote.0.clone(),
                asked: asked.0.clone(),
                said: said.0.clone(),
                intake: matches!(of, form::ReadOf::Intake),
                pool: matches!(of, form::ReadOf::Pool),
            },
        ),
        C::ReadAgain {
            host,
            of,
            remote,
            rounds,
            since_at,
            ..
        } => line.log(
            now,
            Event::ReadAgain {
                host: host.0.clone(),
                remote: remote.0.clone(),
                since: since_at.0.clone(),
                stood: proof::stood(&since_at.0, now),
                rounds: counted(rounds),
                intake: matches!(of, form::ReadOf::Intake),
                pool: matches!(of, form::ReadOf::Pool),
            },
        ),
        C::OutcomeNotDelivered {
            key,
            submission,
            why,
        } => {
            let refused = line.doc.outbox.iter_mut().find(|o| o.id == key.0);
            if let Some(item) = refused {
                item.refused = true;
            }
            line.log(
                now,
                Event::Pending {
                    id: number(submission),
                    notification: key.0.clone(),
                    why: why.0.clone(),
                },
            );
        }
        C::ProofKept {
            host,
            runs,
            since_at,
            why,
        } => {
            let standing = &mut line.doc.proof_missing;
            standing.retain(|p| p.host != host.0 || p.why != why.0);
            line.log(
                now,
                Event::ProofKept {
                    host: host.0.clone(),
                    why: why.0.clone(),
                    since: since_at.0.clone(),
                    stood: proof::stood(&since_at.0, now),
                    runs: counted(runs),
                },
            );
        }
        _ => {}
    }
}

/// What the events say of `change` beside the records, so that a later part
/// of one decision reads it.
pub(super) fn note(line: &mut Line, change: &super::Change) {
    match change {
        super::Change::WithdrawalAsked { submission, by } => {
            line.doc.named.asked_out(*submission, "", by);
        }
        super::Change::ReorderAsked {
            submission,
            after,
            priority,
            ..
        } => {
            if let Some(waiting) = line.doc.named.waiting.get_mut(submission) {
                waiting.reorder.push(super::log::Reorder {
                    after: after.clone(),
                    priority: *priority,
                    unknown: Vec::new(),
                });
            }
        }
        super::Change::ReorderRefused { submission, .. }
        | super::Change::Amended { submission, .. } => {
            if let Some(waiting) = line.doc.named.waiting.get_mut(submission) {
                if !waiting.reorder.is_empty() {
                    waiting.reorder.remove(0);
                }
            }
        }
        super::Change::AcceptAsked {
            revision, lacked, ..
        } => {
            line.doc.named.accepts = Some(super::log::Accepts {
                revision: revision.0.clone(),
                lacked: lacked.0.clone(),
            });
        }
        super::Change::BranchAccepted { .. } => line.doc.named.accepts = None,
        super::Change::Landed(landed) if line.doc.named.lead.is_some() => {
            line.doc.named.before = Some(landed.from.0.clone());
        }
        super::Change::BranchMoved { .. } => line.doc.named.before = None,
        _ => kept_here(line, change),
    }
}

/// What this computer alone keeps of the branch, since no other reads it:
/// no event of the drive's store says it.
pub(crate) fn kept_here(line: &mut Line, change: &super::Change) {
    if let super::Change::Submitted(new) = change {
        line.submitters.extend(submitter_kept(new));
        if let Some(s) = line.subs.get_mut(&new.submission) {
            s.from.path.clone_from(&new.from.path);
            s.from.session.clone_from(&new.from.session);
            s.from.head.clone_from(&new.from.head);
            s.trace.clone_from(&new.trace);
            s.span.clone_from(&new.span);
        }
    }
}

/// Where the outcome of `new` is told on this computer, and what telemetry
/// follows it by; none where it has neither. A branch that was submitted by
/// name is kept with neither, which tells it from a worktree's work.
fn submitter_kept(new: &super::NewSubmission) -> Option<KeptSubmitter> {
    let kept = KeptSubmitter {
        submission: new.submission,
        head: new.head.clone(),
        by_name: new.from.by_name(),
        session: new.from.session.clone(),
        path: new.from.path.clone(),
        trace: new.trace.clone(),
        span: new.span.clone(),
    };
    let says = kept.session.is_some()
        || kept.path.is_some()
        || kept.trace.is_some()
        || kept.span.is_some()
        || (kept.by_name && new.takes.is_none());
    says.then_some(kept)
}

/// Writes what `host` alone keeps of a branch into `files`, the documents of
/// its submissions as the store's events give them: each submission's
/// submitter, where the submission names that host and that head, and what
/// its work waits behind while it is in the queue.
pub fn with_kept(files: &mut BTreeMap<String, Vec<u8>>, host: &str, kept: &KeptHere) {
    let numbers = kept.submitters.keys().chain(kept.waits_behind.keys());
    for id in numbers.collect::<BTreeSet<_>>() {
        let names = [
            crate::records::submission_file(*id),
            crate::records::finished_name(*id),
        ];
        for name in names {
            let Some(bytes) = files.get_mut(&name) else {
                continue;
            };
            let Ok(mut s) = serde_json::from_slice::<Submission>(bytes) else {
                continue;
            };
            let submitter = kept.submitters.get(id);
            if let Some(by) = submitter
                .filter(|by| by.head == s.head && s.from.host.as_deref().is_none_or(|h| h == host))
            {
                s.from.session.clone_from(&by.session);
                s.from.path.clone_from(&by.path);
                if by.by_name && s.from.head.is_none() {
                    s.from.head = Some(s.from.worktree.clone());
                }
                s.trace.clone_from(&by.trace);
                s.span.clone_from(&by.span);
            }
            if let Some((behind, why)) = kept.waits_behind.get(id) {
                if s.beside.is_none() && !s.state.is_out() {
                    s.beside = Some(Beside::Behind {
                        behind: *behind,
                        why: *why,
                    });
                }
            }
            *bytes = crate::records::to_document(&s);
        }
    }
}

fn blamed(line: &mut Line, by: Writer<'_>, id: u64, combination: &str) {
    let now = by.at;
    let Some(c) = line.candidate(combination).cloned() else {
        return;
    };
    let Some(s) = line.subs.get_mut(&id) else {
        return;
    };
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
        let Some(s) = line.subs.get_mut(&c.id) else {
            continue;
        };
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
fn landing_refused(line: &mut Line, by: Writer<'_>, words: &str) {
    let now = by.at;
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
        let Some(s) = line.subs.get_mut(id) else {
            continue;
        };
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

/// Keeps `at`, which the branch leaves, with each revision that checks are
/// asked for at and that has a run open.
fn asks_stood_on(line: &mut Line, at: StoodOn) {
    let open = |a: &&mut AskedChecks| a.runs.iter().any(|r| r.ended.is_none());
    for a in line.doc.asked.iter_mut().filter(open) {
        a.stood_on.push(at.clone());
    }
}

/// The landing that was decided is on the branch.
fn landed(line: &mut Line, by: Writer<'_>) {
    let Some(landed) = line.doc.landing.take() else {
        return;
    };
    let ids: Vec<u64> = landed.commits.iter().map(|c| c.id).collect();
    let mut heads = Vec::new();
    for c in &landed.commits {
        let Some(s) = line.subs.get_mut(&c.id) else {
            continue;
        };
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
    let before = StoodOn {
        at: landed.from.clone(),
        verified: line.doc.verified,
    };
    // Every combination formed before a landing beside is the same one on
    // the revision that it made, carrying its work; its runs and its verdict
    // stand.
    if landed.beside {
        for c in &mut line.doc.candidates {
            if c.on == landed.from {
                c.stood_on.push(before.clone());
                c.on = landed.to.clone();
                c.carries.extend(heads.iter().cloned());
            }
        }
    }
    // The combinations behind what landed hold exactly the tree they held:
    // they extend the new revision, with their runs.
    line.doc.candidates.retain_mut(|c| {
        if c.on == landed.from && c.submissions.starts_with(&ids) {
            c.submissions.drain(..ids.len());
            c.stood_on.push(before.clone());
            c.on = landed.to.clone();
            if c.submissions.is_empty() {
                return false;
            }
        }
        true
    });
    asks_stood_on(line, before);
    line.doc.base = Some(landed.to.clone());
    line.doc.verified = true;
    line.doc.covered_by = landed.covering;
    // Every later read of the branch must contain it.
    line.doc.landed = Some(landed.to.clone());
    // The checks that run after each merge are asked for there.
    line.doc.merged = Some(landed.to.clone());
}
