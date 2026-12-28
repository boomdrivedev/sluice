//! What a run's report, or what a pool's job handed over, is read as: the
//! outcome of each check of the run, and why where it has none.

use std::collections::BTreeMap;

use sluice_seams::{
    FailedBy, NotRun, Outcome, Refused, RunReport, SettingsRefusal, SignedRun, Source, StartFailed,
    TaskResult, TaskTests,
};

use super::checks::{
    first_run, given_checks, lost, outcomes_of, placed_checks, unjudged_in, with_none,
    NOT_BORNE_OUT, UNCOUNTED, UNPROVEN,
};
use super::runs::{Counted, Ending};
use super::signed::{SignedResults, Stands};
use super::{Change, CheckRead, Detail, Draft, RunRead, RunRef};
use crate::line::RunOwner;
use crate::policy::Rules;
use crate::records::{
    AskedChecks, CheckOutcome, Ended, FailedTask, ResultKind, ResultLine, UnprovenKey,
};
use crate::verdict::{self, Files};

/// What a run printed, kept.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    /// What the run printed, what each failed task printed of its own first;
    /// none where that was gone before it was read.
    pub output: Option<super::Printed>,
    /// Where the output of the other run of a flaky task is kept, by the
    /// task.
    pub other: BTreeMap<String, String>,
}

/// The report of a run, of the checks that it was given alone, with what was
/// read for it before the turn. The event that ends the run records its
/// results first
/// (`every-check-run-is-recorded-before-the-verdict-is-read@aaa509c822d5`).
#[derive(Clone, Debug)]
pub struct Report {
    /// The report. The passes that the run kept no proof of are among its
    /// checks not run, and those whose key the tree does not bear out for a
    /// file that it lacks are left out.
    pub report: RunReport,
    /// The system that it ran on.
    pub system: Option<String>,
    /// The policy's name for the system of the host that read it.
    pub home: Option<String>,
    /// The tasks whose proof the run kept; `None` on a branch in one host's
    /// own files, which asks for none.
    pub proven: Option<Vec<String>>,
    /// The tasks whose key the tree does not bear out for another cause.
    pub refused: Vec<Refused>,
    /// The checks of the report whose tasks declare outputs.
    pub makes_files: Vec<String>,
    /// The tasks whose key names a file that the tree does not hold, the one
    /// that the branch would hold on first.
    pub lacking: Vec<Refused>,
    /// Each pass and each replay that the run kept no proof of.
    pub unkept: Vec<NotRun>,
    /// Each replay among them.
    pub unkept_replays: Vec<NotRun>,
    /// It kept the proof of a pass that ran.
    pub proved: bool,
    /// The results recorded under its keys and on its combination, its own
    /// with them, as the gate reads them.
    pub results: Vec<ResultLine>,
    /// Its own results as this host signed them, on a branch whose gate reads
    /// signed results.
    pub signed: Vec<SignedRun>,
    /// The repository's list of quarantined tests.
    pub list: verdict::List,
    /// What it printed, once that is kept; `None` until then, and for a run
    /// that keeps nothing.
    pub kept: Option<Kept>,
    /// Whether it pushed the files that its results name; `None` where they
    /// name none.
    pub files_pushed: Option<bool>,
}

/// The end that `read` gives `run`, one of the runs of `c`.
pub(super) fn reported(
    draft: &mut Draft,
    c: &RunOwner,
    run: &RunRef,
    rules: &Rules,
    read: &Report,
) -> Ending {
    let r = &c.runs[run.run];
    let now = draft.turn.at.clone();
    let host = draft.turn.host.clone();
    let system = read.system.as_deref();
    let mut report = read.report.clone();
    note_proof(draft, &host, read);
    for t in report.tasks.iter().chain(&report.dependencies) {
        if read.proven.as_ref().is_none_or(|p| p.contains(&t.task)) {
            draft.change(Change::ResultRecorded {
                owner: c.id.clone(),
                result: Box::new(t.clone()),
                executor: Box::new(report.executor.clone()),
                system: read.system.clone(),
                signer: read.signed.first().map(|s| s.signer.clone()),
            });
        }
    }
    for signed in &read.signed {
        draft.change(Change::ResultSigned {
            run: run.clone(),
            signed: Box::new(signed.clone()),
        });
    }
    if c.asked() {
        // No branch is held for a check that was asked for: it has no
        // result, saying so, and is tried again within the bound.
        report.not_run.extend(read.lacking.iter().map(not_run_of));
    }
    let checks = &given_checks(c, r, rules);
    let mut v = verdict::read(
        &report,
        &c.revision,
        &read.results,
        rules,
        system,
        read.home.as_deref(),
        read.proven.as_deref(),
        checks,
        &placed_checks(c, r, rules),
        &read.list,
        Files {
            now: &now,
            making: &read.makes_files,
        },
    );
    let unproven_by_key = !v.unproven.is_empty();
    if rules.signed {
        let not_borne = not_borne_out(c, (run, &now), rules, read, &report, &mut v);
        report.not_run.extend(not_borne);
    }
    // A check failed under a key that the check profile refused says why, in
    // the profile's words, on the submission blamed for it.
    for f in &mut v.failed {
        let refused = |r: &&Refused| r.task == f.task && r.key == f.hash;
        if let Some(r) = read.refused.iter().find(refused) {
            f.unsigned = Some(r.why.clone());
        }
    }
    let mut said = RunRead {
        executor: Some(Box::new(report.executor.clone())),
        detail: detail(read),
        quarantined: v
            .quarantined
            .iter()
            .map(|q| (q.task.clone(), q.tests.clone()))
            .collect(),
        quarantine_unread: v.quarantine_unread.clone(),
        unproven: v.unproven.clone(),
        saved_ms: v.saved_ms,
        ran: v.ran,
        replayed: v.replayed,
        checks: checks_read(read),
        ..RunRead::default()
    };
    // A replay that no counted pass proves, or with no result on this
    // combination, counts for nothing, and its follow-up runs it with no
    // replay (`a-replay-counts-only-through-a-trusted-pass-for-its-key`).
    let mut why: Option<String> = v.unproven.first().map(|u| match unproven_by_key {
        true => UNPROVEN.into(),
        false => u.why.clone(),
    });
    // Checks whose results this host signed with a key that the policy does
    // not list are missing, never failed: the follow-up is open to a host
    // whose results count.
    if !v.missing.is_empty() && v.failed.is_empty() && !v.timed_out {
        why.get_or_insert_with(|| UNCOUNTED.into());
        said.uncounted.clone_from(&v.missing);
    }
    // On a revision that no verdict covers, a report that holds none of its
    // checks is no pass (`an-uncovered-revision-runs-every-required-check`).
    if c.every_check && !checks.is_empty() && report.tasks.is_empty() {
        v.passed = false;
        let unnamed = report.not_run.is_empty()
            && v.unjudged.is_empty()
            && v.none.is_empty()
            && v.failed.is_empty();
        for check in checks.iter().filter(|c| unnamed && c.starts_with('#')) {
            v.none.push(NotRun {
                task: check.clone(),
                reason: verdict::NO_OUTCOME.into(),
                key: None,
                file: None,
            });
        }
    }
    // A check whose key names a file that the tree does not hold has no
    // outcome, in the profile's words
    // (`a-key-the-tree-does-not-bear-out-holds-the-branch`).
    let mut none: Vec<NotRun> = Vec::new();
    for r in read.lacking.iter().filter(|_| !c.asked()) {
        v.none.retain(|n| n.task != r.task);
        none.push(not_run_of(r));
        v.passed = false;
    }
    if let Some(n) = v.none.first().or(none.first()) {
        why.get_or_insert_with(|| n.reason.clone());
    }
    // Each check of an asked run is read alone, so one that failed leaves
    // the rest to be tried again. Beside a check of a combination that
    // failed on its own result, one that the report holds nothing for keeps
    // no outcome, and nobody is blamed for it.
    let judged = (!v.failed.is_empty() && !c.asked()) || v.timed_out;
    let mut not_run: Vec<NotRun> = report.not_run.iter().chain(&v.unjudged).cloned().collect();
    match judged {
        true => none.append(&mut v.none),
        false => not_run.append(&mut v.none),
    }
    if !not_run.is_empty() {
        match draft.count(run, &not_run, judged, system, &host) {
            Counted::Failed(named) => {
                v.passed = false;
                v.failed.extend(named);
            }
            Counted::Lost(left) => {
                draft.change(Change::RunLost {
                    run: run.clone(),
                    lost: left,
                    counts: true,
                });
                why.get_or_insert_with(|| not_run[0].reason.clone());
                none.extend(not_run);
            }
        }
    }
    let failed_or_cut = !v.passed && (v.timed_out || !v.failed.is_empty());
    let kept = read.kept.as_ref().filter(|_| failed_or_cut);
    let output = kept.and_then(|kept| kept.output.clone());
    point_at_flakes(draft, c, read, &report, &mut v.failed);
    said.passed = v.passed;
    Ending {
        ended: Ended {
            outcomes: outcomes_of(checks, &v, &report, &none),
            timed_out: v.timed_out,
            why: why.filter(|_| !v.timed_out && v.failed.is_empty()),
            never_cached: never_cached(&report),
            files_pushed: read.files_pushed,
            ..with_none(&[], &now)
        },
        failed: v.failed,
        output,
        read: Some(said),
        page: None,
    }
}

/// What `read` says of single checks beside their outcomes.
fn checks_read(read: &Report) -> BTreeMap<String, CheckRead> {
    let mut checks: BTreeMap<String, CheckRead> = BTreeMap::new();
    for t in &read.report.tasks {
        let (
            Source::Ran { .. },
            Some(TaskTests::Read {
                failed,
                flaky,
                passed,
            }),
        ) = (&t.source, &t.tests)
        else {
            continue;
        };
        let held = |tests: &[String]| -> Vec<String> {
            let held = |test: &&String| read.list.holds(&t.task, test);
            tests.iter().filter(held).cloned().collect()
        };
        let mut quarantined_failed = held(failed);
        quarantined_failed.extend(held(flaky));
        let of = CheckRead {
            quarantined_passed: held(passed),
            quarantined_failed,
            ..CheckRead::default()
        };
        if of != CheckRead::default() {
            checks.insert(t.task.clone(), of);
        }
    }
    for r in &read.lacking {
        checks
            .entry(r.task.clone())
            .or_default()
            .lacks
            .clone_from(&r.file);
    }
    for n in read.unkept.iter().chain(&read.unkept_replays) {
        checks.entry(n.task.clone()).or_default().unkept = Some(n.key.clone().unwrap_or_default());
    }
    checks
}

fn not_run_of(r: &Refused) -> NotRun {
    NotRun {
        task: r.task.clone(),
        reason: r.why.clone(),
        key: Some(r.key.clone()),
        file: None,
    }
}

/// The passes that the host kept no proof of begin or go on as its fault,
/// or that fault ends, where it kept the proof of a pass that ran.
fn note_proof(draft: &mut Draft, host: &str, read: &Report) {
    if !read.unkept.is_empty() {
        draft.change(Change::ProofMissing {
            host: host.into(),
            unkept: read.unkept.clone(),
        });
    } else if read.proved && draft.line.doc.proof_missing.iter().any(|p| p.host == host) {
        draft.change(Change::ProofKept { host: host.into() });
    }
}

/// What the runner said of the run, and what its executor refused it. No
/// verdict reads it (`a-runners-own-figures-are-shown-and-never-read`).
fn detail(read: &Report) -> Option<Box<Detail>> {
    let report = &read.report;
    let detail = Detail {
        system: read.system.clone(),
        said: report.detail.clone().unwrap_or_default(),
        kept_out: report.kept_out.clone(),
        refusals_unread: report.refusals_unread.clone(),
        refused: report.refused.clone(),
    };
    detail.says().then(|| Box::new(detail))
}

/// The tests of `report` that its runner never caches, as a run's end keeps
/// them (`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on`).
fn never_cached(report: &RunReport) -> Vec<String> {
    let tasks = report.tasks.iter().map(|t| &t.task);
    tasks
        .filter(|t| report.never_cached.contains(t))
        .cloned()
        .collect()
}

/// What the landing asks of each check that reads passed is asked here
/// first, so a pass that nothing stands for on this combination is run again
/// and blames no entry there
/// (`a-check-the-run-did-not-judge-has-no-outcome`). A replay is unproven
/// once, since its follow-up runs with no replay; any other is returned, as
/// a check that was not run. One by a signer that the gate counts no pass
/// of is left for the landing to say why.
fn not_borne_out(
    c: &RunOwner,
    (run, now): (&RunRef, &str),
    rules: &Rules,
    read: &Report,
    report: &RunReport,
    v: &mut verdict::Verdict,
) -> Vec<NotRun> {
    let r = &c.runs[run.run];
    let signed = SignedResults {
        results: &read.results,
        combination: &c.revision,
        rules,
        home: read.home.as_deref(),
        list: &read.list,
        files: Files {
            now,
            making: &read.makes_files,
        },
    };
    let on = signed.on(r.system.as_deref());
    let (first, mut uncached) = first_run(&c.runs, r);
    uncached.extend(report.never_cached.iter().map(String::as_str));
    let held = given_checks(c, first, rules);
    let mut not_borne = Vec::new();
    for t in &report.tasks {
        if v.failed.iter().any(|f| f.task == t.task)
            || v.unproven.iter().any(|u| u.task == t.task)
            || v.missing.contains(&t.task)
        {
            continue;
        }
        let places = rules.places_of_task(&t.task, &held);
        let stands = signed.stands(
            &on,
            &t.task,
            places.as_ref(),
            uncached.contains(t.task.as_str()),
        );
        if !stands.runs_again() {
            continue;
        }
        let refusal = |r: &&Refused| r.task == t.task && r.key == t.hash;
        let unkept = |n: &&NotRun| n.task == t.task;
        let (why, key) = match (&stands, read.refused.iter().find(refusal)) {
            (Stands::NoAnswer(no), _) => (no.why().into(), None),
            (_, Some(r)) => (r.why.clone(), Some(r.key.clone())),
            (_, None) => match read.unkept_replays.iter().find(unkept) {
                Some(n) => (n.reason.clone(), n.key.clone()),
                None => (NOT_BORNE_OUT.into(), None),
            },
        };
        v.passed = false;
        let rests = matches!(t.source, Source::Replayed { .. });
        if (rests || matches!(stands, Stands::NoAnswer(_))) && !r.no_replay {
            v.unproven.push(UnprovenKey {
                task: t.task.clone(),
                key: t.hash.clone(),
                why,
            });
        } else {
            not_borne.push(NotRun {
                task: t.task.clone(),
                reason: why,
                key,
                file: None,
            });
        }
    }
    not_borne
}

/// Where each flaky task of `failed` has this run's own result, and where
/// what the other run printed is kept. The time and the host are those of
/// the newest line of the kind that this run reported for the task; neither
/// for a result with no line.
fn point_at_flakes(
    draft: &Draft,
    c: &RunOwner,
    read: &Report,
    report: &RunReport,
    failed: &mut [FailedTask],
) {
    for f in failed {
        let Some(k) = &mut f.flaky else {
            continue;
        };
        let kind = report
            .tasks
            .iter()
            .chain(&report.dependencies)
            .find(|t| t.task == f.task && t.hash == f.hash)
            .map(|t| match t.source {
                Source::Ran { .. } => ResultKind::Ran,
                Source::Replayed { .. } => ResultKind::Replayed,
            });
        let this = read
            .results
            .iter()
            .filter(|l| {
                Some(l.kind) == kind
                    && l.task == f.task
                    && l.hash == f.hash
                    && l.branch == draft.line.branch
                    && l.combination == c.revision
                    && l.worktree.is_none()
                    && l.system == read.system
            })
            .max_by(|a, b| a.at.cmp(&b.at));
        k.at = this.map(|l| l.at.clone());
        k.host = this.and_then(|l| l.host.clone());
        let other = read.kept.as_ref().and_then(|k| k.other.get(&f.task));
        k.other.log = other.cloned();
    }
}

/// One check's result as a pool's sign job signed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedResult {
    /// The check.
    pub check: String,
    /// Its outcome.
    pub outcome: Outcome,
    /// It was replayed from the runner's cache.
    pub replayed: bool,
}

/// What the words begin with of a run whose pool has what its job left no
/// more ([`Unsigned::Refused`]).
pub const GONE: &str = "its signed result is gone: ";

/// What the words begin with of a run whose signature's proof is larger than
/// an event holds ([`Unsigned::Refused`]).
pub const PROOF_TOO_LARGE: &str = "the proof of its signature has ";

/// Whether `why` is of a pool's run whose result was refused.
pub(super) fn says_refused(why: &str) -> bool {
    [GONE, PROOF_TOO_LARGE].iter().any(|w| why.starts_with(w))
}

/// What a pool's run that its record ends with nothing signed came to, as
/// the record reads what its run job handed over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unsigned {
    /// The run started and was lost before it reported, or its job handed
    /// over no report and no why, or a signed result that counts for nothing,
    /// a lapsed claim: each check it ends with
    /// no outcome counts toward the runs in a row, as a host's lost run's
    /// does (`a-pools-job-start-is-its-claim-and-a-lost-job-lapses`,
    /// `a-run-whose-executor-stopped-has-no-outcome`).
    Lost,
    /// What its job left is no result that can be recorded, since the pool
    /// has it no more or its proof is too large: the run was lost, and its
    /// record says that its result was refused.
    Refused,
    /// Nothing of its own says that it was lost: it counts toward the runs in
    /// a row only by the report that its job handed over, and one whose tests
    /// never began has none, so it counts toward nothing
    /// (`a-run-whose-gate-never-started-blames-no-one`).
    Uncounted,
    /// Its report passed and its runner planned no task, so there was
    /// nothing to sign: where the run was given no check by name, it ends
    /// with no outcome and none named, as a host's such run does, and its
    /// reader says what that comes to.
    PlannedNone,
    /// Its job read that its tree fails the settings check for these, and
    /// started no task. The job's word is unsigned, so its checks stay
    /// undecided until the host that leads the branch reads the tree too
    /// (`a-pools-refusal-blames-only-once-a-host-reads-the-same`).
    Settings(Vec<SettingsRefusal>),
}

/// What a pool's job handed over at the end of its run, of the checks that
/// the run was given alone.
#[derive(Clone, Debug)]
pub struct JobEnd {
    /// The claim that the job ran under.
    pub claim: String,
    /// What its sign job signed.
    pub signed: Vec<SignedResult>,
    /// What it left with no result, each with why.
    pub left: Vec<NotRun>,
    /// Why a check has no result where nothing else says so.
    pub why: String,
    /// What it came to where nothing was signed.
    pub unsigned: Unsigned,
    /// The run could not start, at this step.
    pub unstarted: Option<StartFailed>,
    /// The run started.
    pub started: bool,
    /// The run's report, where it kept one, its checks with no result those
    /// of the run alone.
    pub report: Option<RunReport>,
    /// Which tasks failed a check that an asked run was given.
    pub failed_by: Vec<FailedBy>,
    /// Where the pool keeps the job's log.
    pub at: Option<String>,
    /// Its results as its sign job signed them.
    pub signature: Option<SignedRun>,
    /// Whether its sign job pushed the files that its results name, by the
    /// policy of its workflow's own commit; `None` where they name none.
    pub files_pushed: Option<bool>,
}

/// The end that `job` gives `run`, one of the runs of `c`, which was `given`
/// those checks.
pub(super) fn job_ended(
    draft: &mut Draft,
    c: &RunOwner,
    run: &RunRef,
    given: &[String],
    job: &JobEnd,
) -> Ending {
    let now = draft.turn.at.clone();
    let r = &c.runs[run.run];
    // A run that could not start is the pool's fault on its system, and one
    // that started ends that fault there.
    let pool = crate::start_failures::pool_of(&job.claim);
    match (pool, &job.unstarted) {
        (Some(host), Some(failed)) => draft.change(Change::StartFailed {
            run: run.clone(),
            host,
            failed: failed.clone(),
        }),
        (Some(host), None) if job.started => draft.started_again(host, r.system.clone()),
        _ => {}
    }
    record_signed(draft, c, run, job);
    let mut outcomes = signed_outcomes(job);
    let ask = draft.line.doc.asked.iter().find(|a| a.id == c.id);
    let timed_out = match (ask, &job.report) {
        (Some(ask), Some(report)) => fill(report, ask, given, job, &mut outcomes),
        (None, Some(report)) => {
            leave_unfinished(report, given, job, &mut outcomes);
            false
        }
        // The ask itself tells what a tag of it stands for.
        (Some(ask), None) if !job.signed.is_empty() => {
            for task in ask.tasks_of_all(given.iter().filter(|c| c.starts_with('#'))) {
                let why = job.why.clone();
                outcomes.entry(task).or_insert(CheckOutcome::None { why });
            }
            false
        }
        (_, None) => false,
    };
    // A tag that was given is read by the checks it names, which the report
    // or the ask tells of; a check that the job signed nothing of has no
    // outcome, nor has a tag that neither tells of.
    let told_of = job.report.is_some() || ask.is_some();
    let mut none: Vec<NotRun> = Vec::new();
    for check in given {
        outcomes.entry(check.clone()).or_insert_with(|| {
            if check.starts_with('#') && !job.signed.is_empty() && told_of {
                return CheckOutcome::Passed;
            }
            none.push(NotRun {
                task: check.clone(),
                reason: job.why.clone(),
                key: None,
                file: None,
            });
            CheckOutcome::None {
                why: job.why.clone(),
            }
        });
    }
    // Where nothing says what a run given no check by name came to, every
    // check of the run has no outcome, but for one whose report passed with
    // no task planned.
    let nothing = outcomes.is_empty() && job.unsigned != Unsigned::PlannedNone;
    if nothing {
        none = lost(given, &job.why);
        outcomes = with_none(&none, &now).outcomes;
    }
    // An asked run's checks are each read alone.
    let judged = !c.asked() && outcomes.values().any(|o| *o == CheckOutcome::Failed);
    // A run that handed over a report started, and nothing of its revision
    // changes before its follow-up, so each check that it leaves with no
    // outcome counts toward the runs in a row, whatever it was left out for
    // (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@639a26718cf8`).
    // So does each of a lost run. Beside a check of a combination that
    // failed, one left out keeps no outcome, and nobody is blamed for it.
    let reported = job.report.is_some() && !judged;
    if reported {
        none = unjudged_in(&outcomes);
        // One whose key names a file that the tree does not hold holds the
        // branch instead ([`super::holds::lacks`]). An ask holds none.
        none.retain(|n| c.asked() || !lacks_a_file(job, &n.task));
    }
    let mut failed = Vec::new();
    let began = !draft.named() || job.unstarted.is_none();
    let gone = matches!(job.unsigned, Unsigned::Lost | Unsigned::Refused);
    let lapsed = job.unsigned == Unsigned::Lost && !job.started && job.report.is_none();
    if draft.named() && lapsed && began && !none.is_empty() {
        // The job handed over nothing, so nobody knows that its run started.
        draft.change(Change::ClaimLapsed {
            run: run.clone(),
            host: job.claim.clone(),
        });
    } else if (gone || reported) && began && !none.is_empty() {
        match draft.count(run, &none, judged, r.system.as_deref(), &job.claim) {
            Counted::Lost(lost) => {
                draft.change(Change::RunLost {
                    run: run.clone(),
                    lost,
                    counts: true,
                });
            }
            Counted::Failed(named) => {
                for n in &named {
                    outcomes.insert(n.task.clone(), CheckOutcome::Failed);
                }
                failed.extend(named);
            }
        }
    }
    failed.extend(failed_by(job, r.system.as_deref(), &outcomes));
    // A job that kept nothing of its run is a run that was lost.
    let told = draft.named() && job.unstarted.is_none() && (job.report.is_some() || !gone);
    let undecided = outcomes
        .values()
        .any(|o| matches!(o, CheckOutcome::None { .. }));
    Ending {
        ended: Ended {
            outcomes,
            timed_out,
            files_pushed: job.files_pushed,
            why: undecided.then(|| job.why.clone()),
            never_cached: job.report.as_ref().map(never_cached).unwrap_or_default(),
            settings: match &job.unsigned {
                Unsigned::Settings(refused) => refused.clone(),
                Unsigned::Lost
                | Unsigned::Refused
                | Unsigned::Uncounted
                | Unsigned::PlannedNone => Vec::new(),
            },
            ..with_none(&[], &now)
        },
        failed,
        output: None,
        read: told.then(|| RunRead {
            executor: job.report.as_ref().map(|r| Box::new(r.executor.clone())),
            checks: job.left.iter().filter_map(lacking).collect(),
            ..RunRead::default()
        }),
        page: job.at.clone(),
    }
}

/// What was read of a check that was left out for a file its key names.
fn lacking(n: &NotRun) -> Option<(String, CheckRead)> {
    let lacks = Some(n.file.clone()?);
    let read = CheckRead {
        lacks,
        ..CheckRead::default()
    };
    Some((n.task.clone(), read))
}

/// Whether `job` left `check` out for a file that its key names and that the
/// combination's tree does not hold.
fn lacks_a_file(job: &JobEnd, check: &str) -> bool {
    job.left.iter().any(|n| n.task == check && n.file.is_some())
}

/// Records each result that the sign job of `job` signed, and its
/// signature beside them, by which a later read verifies them again.
fn record_signed(draft: &mut Draft, c: &RunOwner, run: &RunRef, job: &JobEnd) {
    let (Some(signature), Some(report)) = (&job.signature, &job.report) else {
        return;
    };
    let signed = |t: &&TaskResult| job.signed.iter().any(|s| s.check == t.task);
    for t in report
        .tasks
        .iter()
        .chain(&report.dependencies)
        .filter(signed)
    {
        draft.change(Change::ResultRecorded {
            owner: c.id.clone(),
            result: Box::new(t.clone()),
            executor: Box::new(report.executor.clone()),
            system: c.runs.get(run.run).and_then(|r| r.system.clone()),
            signer: Some(signature.signer.clone()),
        });
    }
    draft.change(Change::ResultSigned {
        run: run.clone(),
        signed: Box::new(signature.clone()),
    });
}

/// What a job signed of each check, and each check that it left out with
/// why.
fn signed_outcomes(job: &JobEnd) -> BTreeMap<String, CheckOutcome> {
    let mut outcomes: BTreeMap<String, CheckOutcome> = job
        .signed
        .iter()
        .map(|s| {
            let outcome = match s.outcome {
                _ if s.replayed => CheckOutcome::Unproven,
                Outcome::Pass => CheckOutcome::Passed,
                Outcome::Fail => CheckOutcome::Failed,
            };
            (s.check.clone(), outcome)
        })
        .collect();
    for n in &job.left {
        outcomes
            .entry(n.task.clone())
            .or_insert_with(|| CheckOutcome::None {
                why: n.reason.clone(),
            });
    }
    outcomes
}

/// Each check that a task it depends on failed, named with that task, and
/// each such task.
fn failed_by(
    job: &JobEnd,
    system: Option<&str>,
    outcomes: &BTreeMap<String, CheckOutcome>,
) -> Vec<FailedTask> {
    let named = |task: &String, failed_by| FailedTask {
        task: task.clone(),
        hash: String::new(),
        log: None,
        flaky: None,
        system: system.map(str::to_string),
        not_run: None,
        failed_by,
        failed_by_left_out: 0,
        unsigned: None,
        unsigned_pass: None,
        settings: Vec::new(),
    };
    let mut all = Vec::new();
    for f in &job.failed_by {
        let failed = |t: &&String| outcomes.get(*t) == Some(&CheckOutcome::Failed);
        let by: Vec<String> = f.by.iter().filter(failed).cloned().collect();
        if by.is_empty() {
            continue;
        }
        all.extend(by.iter().map(|t| named(t, Vec::new())));
        all.push(named(&f.task, by));
    }
    all
}

/// `outcomes`, what the job of a combination's run signed or left out, with
/// no outcome for each check that its `report` says did not finish: one not
/// run, one missing, and one that a task it depends on failed. A run that its
/// time limit ended names no check that it never reached, so each of `given`
/// with no outcome of its own has none, a tag among them. The report is
/// read from the signed statement, whose outcomes say what failed, so here
/// it fails nothing. Where nothing has an outcome yet, no check
/// that was given has one, and the caller says so.
fn leave_unfinished(
    report: &RunReport,
    given: &[String],
    job: &JobEnd,
    outcomes: &mut BTreeMap<String, CheckOutcome>,
) {
    if outcomes.is_empty() {
        return;
    }
    let failed_by = report.failed_by.iter().map(|f| &f.task);
    let mut left = report.not_run.clone();
    left.extend(report.missing.iter().chain(failed_by).map(|task| NotRun {
        task: task.clone(),
        reason: job.why.clone(),
        key: None,
        file: None,
    }));
    if report.timed_out {
        left.extend(lost(given, &job.why));
    }
    for n in left {
        outcomes
            .entry(n.task)
            .or_insert(CheckOutcome::None { why: n.reason });
    }
}

/// `outcomes`, what the job of an asked run signed or left out of the checks
/// `given`, with what its report says of the rest: a check that a failed
/// task failed, those that a time limit cut off, and each task that a name
/// of the ask stands for that has no result. Whether the time limit ended
/// the run.
fn fill(
    report: &RunReport,
    ask: &AskedChecks,
    given: &[String],
    job: &JobEnd,
    outcomes: &mut BTreeMap<String, CheckOutcome>,
) -> bool {
    let failed = |o: Option<&CheckOutcome>| o == Some(&CheckOutcome::Failed);
    for f in &job.failed_by {
        if f.by.iter().any(|by| failed(outcomes.get(by))) {
            outcomes.insert(f.task.clone(), CheckOutcome::Failed);
        }
    }
    for task in ask.tasks_of_all(given) {
        outcomes
            .entry(task)
            .or_insert_with(|| match report.timed_out {
                true => CheckOutcome::Failed,
                false => CheckOutcome::None {
                    why: job.why.clone(),
                },
            });
    }
    report.timed_out
}
