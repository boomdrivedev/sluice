//! Reading a gate over a run's recorded results.

use std::collections::{BTreeMap, BTreeSet};

use sluice_seams::{
    Enforced, NotRun, Outcome, QuarantineRow, QuarantineState, Rev, RunReport, Source,
};

use crate::policy::{Flaky, Rules};
use crate::records::{
    FailedTask, FlakyKey, Recorded, RecordedTests, ResultKind, ResultLine, UnprovenKey,
};
use crate::told;

/// The repository's list of quarantined tests, as a branch's gate reads it
/// (`a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum List {
    /// The branch's policy has no `[quarantine]` table: its gate reads no
    /// list, and every failure counts.
    Off,
    /// The quarantined tests, by task: a test found flaky and waiting for
    /// an approval, or released, is in none.
    Read(BTreeMap<String, BTreeSet<String>>),
    /// The list could not be read, with why: every failure counts, and a
    /// verdict that failed a check says why.
    Unread(String),
}

impl List {
    /// The list `rows` give: each quarantined test, by its task.
    pub fn of(rows: &[QuarantineRow]) -> List {
        let mut by_task: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for row in rows
            .iter()
            .filter(|r| r.state == QuarantineState::Quarantined)
        {
            by_task
                .entry(told::name(&row.task))
                .or_default()
                .insert(told::name(&row.test));
        }
        List::Read(by_task)
    }

    /// Whether `test` is quarantined for `task`. A report can name both
    /// as its tool does, and the list has the names that the events keep.
    pub fn holds(&self, task: &str, test: &str) -> bool {
        match self {
            List::Read(by_task) => {
                let tests = by_task.get(&told::name(task));
                tests.is_some_and(|tests| tests.contains(&told::name(test)))
            }
            List::Off | List::Unread(_) => false,
        }
    }

    /// The failed tests that excuse a fail of `task` whose report recorded
    /// `tests`: each of them, where it names one failed test at least and
    /// every one is quarantined for `task`; `None` for any other fail, one
    /// with no report or an unread one among them, and under `Off` and
    /// `Unread`.
    pub fn excuses(&self, task: &str, tests: Option<&RecordedTests>) -> Option<Vec<String>> {
        let failed = tests?.failed();
        (!failed.is_empty() && failed.iter().all(|t| self.holds(task, t))).then(|| failed.to_vec())
    }
}

/// A required check whose failed results the gate passed over: its task,
/// and each quarantined test that failed in them.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct QuarantinedCheck {
    pub task: String,
    pub tests: Vec<String>,
}

/// The checks of a reading whose tasks declare outputs, so that a pass of one
/// makes files, and when it is read.
#[derive(Clone, Copy, Debug)]
pub struct Files<'a> {
    pub now: &'a str,
    pub making: &'a [String],
}

impl Files<'_> {
    /// No check makes a file, whatever the time.
    pub const NONE: Files<'static> = Files {
        now: "",
        making: &[],
    };

    pub fn makes(&self, task: &str) -> bool {
        self.making.iter().any(|t| t == task)
    }
}

/// Why a pass answers no check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoAnswer {
    /// Its run was asked for with `--again`.
    Again,
    /// It names no file.
    NoFiles,
    /// Its run did not push the files that it names.
    NotPushed,
    /// It was signed more than [`ANSWERS_FOR`] ago.
    Old,
}

impl NoAnswer {
    pub fn why(self) -> &'static str {
        match self {
            NoAnswer::Again => "the pass of its key is of a run by --again, which answers no check",
            NoAnswer::NoFiles => "the pass of its key names no file, and the check makes files",
            NoAnswer::NotPushed => "the run that passed its key pushed no files",
            NoAnswer::Old => "the pass of its key was signed more than 7 days ago",
        }
    }
}

/// How long after its signature a pass of a check that makes files answers
/// for another revision (`a-result-belongs-to-its-key-and-its-system@824260cddb62`).
pub const ANSWERS_FOR: chrono::Duration = chrono::Duration::days(7);

/// Whether what was signed at `at` is at most [`ANSWERS_FOR`] old at `now`. A
/// time that does not read is no such.
pub fn recent(at: &str, now: &str) -> bool {
    let read = |t: &str| chrono::DateTime::parse_from_rfc3339(t).ok();
    let age = read(now).zip(read(at)).map(|(now, at)| now - at);
    age.is_some_and(|age| age <= ANSWERS_FOR)
}

/// Whether the pass `r` answers its check for the revision `for_revision` at
/// `now`. On a branch that pushes its runs' files, one of a check that makes
/// files names them, and its run pushed them; and it answers for another
/// revision than its own for 7 days alone
/// (`a-run-ends-with-the-push-of-its-cache-entries@76a42a521111`). Every other
/// pass answers, but for one of a run by `--again`. A run's end and a landing
/// both ask it.
pub fn answers(
    r: &ResultLine,
    makes_files: bool,
    for_revision: &Rev,
    now: &str,
    rules: &Rules,
) -> Result<(), NoAnswer> {
    if r.again {
        return Err(NoAnswer::Again);
    }
    if !makes_files || !rules.pushes {
        return Ok(());
    }
    let made = r.made.as_ref().filter(|made| !made.files.is_empty());
    let made = made.ok_or(NoAnswer::NoFiles)?;
    if !made.pushed {
        return Err(NoAnswer::NotPushed);
    }
    match r.combination == *for_revision || recent(&r.at, now) {
        true => Ok(()),
        false => Err(NoAnswer::Old),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub passed: bool,
    pub timed_out: bool,
    pub failed: Vec<FailedTask>,
    pub ran: usize,
    pub replayed: usize,
    /// What the run's replays saved, in milliseconds: for each replay a
    /// counted pass proves, the time its key took when it last ran, the
    /// `took_ms` of the newest such pass by `at`; nothing for a replay no
    /// counted pass proves, which runs again, or whose newest pass
    /// recorded no time.
    pub saved_ms: u64,
    /// The tasks the run replayed with no trusted pass recorded for their
    /// key, which count for nothing, each with its key and why.
    pub unproven: Vec<UnprovenKey>,
    /// On a branch whose records are on its remote, the tasks the run ran
    /// with no result the gate counts for their key, the run's own signed
    /// result among none: missing, never failed.
    pub missing: Vec<String>,
    /// The required checks the runner skipped for tasks they depend on
    /// that ran and failed, every one of which reads passed under its key:
    /// never run, judged by nothing, and read as a check that could not
    /// run, with why.
    pub unjudged: Vec<NotRun>,
    /// The checks the run's report holds no outcome for, each with why:
    /// never failed, nobody blamed.
    pub none: Vec<NotRun>,
    /// The checks that read passed only by passing over failed results
    /// whose report named quarantined tests alone, each with those tests.
    pub quarantined: Vec<QuarantinedCheck>,
    /// Why the gate could not read the list of quarantined tests, where it
    /// could not and a check failed: each failure counted.
    pub quarantine_unread: Option<String>,
}

/// Why a check the run's report holds nothing for has no outcome.
pub const NO_OUTCOME: &str = "the run's report holds no outcome for it";

/// The gate read over one finished run. `results` is the repository's
/// results log, which already holds this run's results: a verdict is
/// read only from what is recorded
/// (`every-check-run-is-recorded-before-the-verdict-is-read`).
///
/// A check reads as its key reads across every recorded result
/// (`a-result-belongs-to-its-key-and-its-system`): a pass only passes, a
/// fail only fails, and both read as the policy's `flaky` says, the same
/// for every candidate of the branch
/// (`a-flaky-key-reads-as-the-policy-says-whatever-came-first`). Only ran
/// results held to this run's limits and run under its executor's grant
/// are read with it, on a branch whose records are on its remote as on
/// one in a host's own files: a fail with no container engine says nothing
/// of a pass with one, a fail under one grant nothing of a pass under
/// another, and a result recorded with no grant is weighed only with
/// others recorded with none
/// (`a-keys-results-are-weighed-only-under-one-grant`). A task the report
/// names as never cached may read more than its key holds, so only its
/// results on `revision`, the commit the run tested, are read
/// (`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on`). A run
/// that hit its time limit reads as failed
/// (`a-run-past-its-time-limit-ends-and-reads-as-failed`), and so does one
/// that left a required check without a result.
///
/// Only results the gate trusts are read: a ran result by its recorded
/// executor. A replay is an observation of no one
/// (`an-outcome-is-observed-and-a-replay-says-it-is-one`): it counts only
/// when a trusted ran pass under this run's limits and grant is recorded
/// for its key (`a-replay-counts-only-through-a-trusted-pass-for-its-key`),
/// and otherwise is unproven, for the round to run again with no replay.
/// An unproven replay is named with its key and why no counted pass
/// proves it, the first that holds of: no run of its key is recorded; its
/// runner never caches it, and no run of its key is recorded on
/// `revision`, whose results alone the rest are read of; its key ran only
/// on another system; no result of its key is by a signer
/// the branch counts, on a branch whose records are on its remote, or by
/// a run the branch trusts, on one in a host's own files; no such result
/// of its key was held to this run's limits; none so held was run under
/// this run's grant; and no result the branch counts for its key is a
/// pass. A check left with no trusted result reads as missing: on a
/// branch whose records are on its remote, a check this run ran whose own
/// result does not count there, signed with a key the branch's policy
/// does not list, is missing until a result the gate counts settles it
/// (`a-run-counts-only-through-a-signer-the-gate-trusts`), and no pass.
/// There, `proven` names the tasks whose keys the candidate's tree bears
/// out, the only ones signed: one it leaves out was signed by no one, so
/// it is failed under its key, no pass, never missing. A pass the run
/// kept no proof of never reaches it: the step moves it from the run's
/// checks to those it left not run before anything is recorded, so it has
/// no outcome here (`a-check-the-run-did-not-judge-has-no-outcome`).
///
/// A task a required check depends on that ran and failed, which the
/// runner skipped the check for, is read under its own key exactly as a
/// check is, and counted among those run
/// (`a-task-that-failed-a-check-fails-it-under-its-own-key`); the skipped
/// check, which no run gave a key, is never read under one. The check is
/// failed by those of its tasks that read failed, named with them and
/// with no key of its own. Where none reads failed and one is missing, so
/// is the check's outcome, until the run is counted. Where every one
/// reads passed, as `flaky = "pass"` reads a key with a pass and a fail,
/// nothing judged the check: it is unjudged, read as a check that could
/// not run.
///
/// Only results on the run's `system` are read, a pass on one system
/// never standing for another
/// (`a-pass-on-one-system-never-stands-for-another`), each read on its
/// system as [`ResultLine::system_as_read`] reads it for `unnamed`, the
/// host's own, as the landing reads it.
///
/// A check the report leaves missing, and a check the run was given, of
/// `given`, that the report names nowhere, has no outcome, [`NO_OUTCOME`],
/// never a failed task (`a-check-the-run-did-not-judge-has-no-outcome`);
/// a required check the runner keeps out of its CI mode, by its own word
/// in `kept_out`, is left without a result and is no pass, as before, and
/// so is a check the time limit cut off, in a run read as timed out. A tag
/// of `given` names no check until the runner expands it, so the report is
/// asked of no tag.
///
/// On a branch whose records are on its remote, a result counts only where
/// the places of its task admit its signer: the places `[runs_on]` gives the
/// task where it is one of `held`, the checks whose places the run is held
/// to, else those common to all of them ([`Rules::places_of_task`]). One of
/// another signer is as one by a signer the branch does not count, and a
/// replay it alone would prove says so, after that and before the run's
/// limits (`a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`).
/// `held` is apart from `given`, since a worktree's reading is asked for no
/// outcome of a check its report leaves out.
///
/// Under a `list` it read, a counted ran fail whose recorded report names a
/// failed test at least, each quarantined for its task, reads as a pass of
/// its key, and the check that reads passed names those tests in
/// `quarantined`: a key with a pass and such a fail reads passed, not
/// flaky, and such a fail proves no replay. Every other fail reads as
/// before, and so does every fail under `Off` and `Unread`; under `Unread`
/// a verdict that failed a check says why in `quarantine_unread`
/// (`a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`).
///
/// A replay is proven only by a pass that [`answers`] for its check, by the
/// checks of `files`; and a result of a run by `--again` weighs in no key.
#[allow(clippy::too_many_arguments)]
pub fn read(
    report: &RunReport,
    revision: &Rev,
    results: &[ResultLine],
    rules: &Rules,
    system: Option<&str>,
    unnamed: Option<&str>,
    proven: Option<&[String]>,
    given: &[String],
    held: &[String],
    list: &List,
    files: Files<'_>,
) -> Verdict {
    let flaky = rules.flaky;
    let answer = |r: &ResultLine| {
        let makes = files.makes(&r.task);
        answers(r, makes, revision, files.now, rules)
    };
    let trusted = |e: &Enforced| rules.trusts_run(&e.kind, e.confined);
    let on_system = |r: &ResultLine| r.system_as_read(unnamed) == system;
    // On a branch whose records are on its remote, a result counts through
    // its signer and the claims that signer may make
    // (`a-claim-counts-only-when-its-signer-may-make-it`), and this run's
    // own report counts once it is recorded signed; on one in a host's own
    // files, through its executor.
    let by_trusted = |r: &ResultLine| match (rules.signed, &r.executor) {
        (true, Some(e)) => r
            .signer
            .as_deref()
            .is_some_and(|s| rules.trusts_signed(s, e.confined, r.system_as_read(unnamed))),
        (false, Some(e)) => trusted(e),
        (_, None) => false,
    };
    // Whether the places of its task admit its signer.
    let admitted = |r: &ResultLine| {
        !rules.signed
            || r.signer
                .as_deref()
                .is_some_and(|s| rules.admits(rules.places_of_task(&r.task, held).as_ref(), s))
    };
    // On every branch, and only under this run's limits and grant.
    let counts = |r: &ResultLine| {
        by_trusted(r)
            && admitted(r)
            && r.executor
                .as_ref()
                .is_some_and(|e| same_limits(e, &report.executor))
    };
    // A result of a task never cached counts for its own commit alone.
    let on_commit =
        |r: &ResultLine| r.combination == *revision || !report.never_cached.contains(&r.task);
    // Why no counted pass proves a replay of `task` at `key`.
    let why_unproven = |task: &str, key: &str| -> &'static str {
        let ran: Vec<&ResultLine> = results
            .iter()
            .filter(|r| r.task == task && r.hash == key && r.kind == ResultKind::Ran)
            .filter(|r| !r.again)
            .collect();
        if ran.is_empty() {
            return "no run of its key is recorded";
        }
        let ran: Vec<&ResultLine> = ran.into_iter().filter(|r| on_commit(r)).collect();
        if ran.is_empty() {
            return "its runner never caches it, and no run of it on this commit is recorded";
        }
        let here: Vec<&ResultLine> = ran.into_iter().filter(|r| on_system(r)).collect();
        if here.is_empty() {
            return "its key ran only on another system";
        }
        let trusted_here: Vec<&ResultLine> = here.into_iter().filter(|r| by_trusted(r)).collect();
        if trusted_here.is_empty() {
            return if rules.signed {
                "no result of its key is signed by a signer the branch counts"
            } else {
                "no result of its key is by a run the branch trusts"
            };
        }
        let admitted_here: Vec<&ResultLine> =
            trusted_here.into_iter().filter(|r| admitted(r)).collect();
        if admitted_here.is_empty() {
            return "no result of its key is signed by a signer its [runs_on] admits";
        }
        let alike = |r: &ResultLine| {
            r.executor
                .as_ref()
                .is_some_and(|e| held_alike(e, &report.executor))
        };
        if !admitted_here.iter().any(|r| alike(r)) {
            return "no result of its key was held to this run's limits";
        }
        if !admitted_here.iter().any(|r| counts(r)) {
            return "no result of its key was run under this run's grant";
        }
        let passes = admitted_here.iter().rev().filter(|r| counts(r));
        let mut passes = passes.filter(|r| r.outcome == Outcome::Pass);
        if let Some(no) = passes.find_map(|r| answer(r).err()) {
            return no.why();
        }
        "no result the branch counts for its key is a pass"
    };
    let failed_task = |task: &str, hash: &str, flaky: Option<FlakyKey>| FailedTask {
        task: task.to_string(),
        hash: hash.to_string(),
        log: None,
        flaky,
        system: system.map(str::to_string),
        not_run: None,
        failed_by: Vec::new(),
        failed_by_left_out: 0,
        unsigned: None,
        unsigned_pass: None,
        settings: Vec::new(),
    };
    let mut failed = Vec::new();
    let mut unproven = Vec::new();
    let mut missing = Vec::new();
    let mut passed = Vec::new();
    let mut quarantined = Vec::new();
    let (mut ran, mut replayed, mut saved_ms) = (0, 0, 0);
    // A task a check was failed by is read as the check would be.
    for t in report.tasks.iter().chain(&report.dependencies) {
        let recorded: Vec<&ResultLine> = results
            .iter()
            .filter(|r| r.task == t.task && r.hash == t.hash && r.kind == ResultKind::Ran)
            .filter(|r| !r.again)
            .filter(|r| on_commit(r))
            .filter(|r| on_system(r))
            .filter(|r| counts(r))
            .collect();
        let this = match t.source {
            Source::Ran { .. } => {
                ran += 1;
                if rules.signed && recorded.is_empty() {
                    if proven.is_some_and(|p| !p.contains(&t.task)) {
                        failed.push(failed_task(&t.task, &t.hash, None));
                    } else {
                        missing.push(t.task.clone());
                    }
                    continue;
                }
                !rules.signed && trusted(&report.executor)
            }
            Source::Replayed { .. } => {
                replayed += 1;
                let proves = |r: &&ResultLine| r.outcome == Outcome::Pass && answer(r).is_ok();
                if !recorded.iter().any(proves) {
                    unproven.push(UnprovenKey {
                        task: t.task.clone(),
                        key: t.hash.clone(),
                        why: why_unproven(&t.task, &t.hash).to_string(),
                    });
                    continue;
                }
                // The time its key took when it last ran, read from the
                // newest pass counted for it.
                saved_ms += recorded
                    .iter()
                    .filter(|r| r.outcome == Outcome::Pass)
                    .max_by_key(|r| chrono::DateTime::parse_from_rfc3339(&r.at).ok())
                    .and_then(|r| r.took_ms)
                    .unwrap_or(0);
                // The pass it replays is already among the recorded.
                false
            }
        };
        // A fail whose report names quarantined tests alone reads as a
        // pass of its key, naming them.
        let own = t.tests.as_ref().map(RecordedTests::of);
        let mut excused: BTreeSet<String> = BTreeSet::new();
        let mut read_as = |outcome: Outcome, tests: Option<&RecordedTests>| match outcome {
            Outcome::Fail => match list.excuses(&t.task, tests) {
                Some(by) => {
                    excused.extend(by);
                    Outcome::Pass
                }
                None => Outcome::Fail,
            },
            Outcome::Pass => Outcome::Pass,
        };
        let mut key: Vec<Outcome> = recorded
            .iter()
            .map(|r| read_as(r.outcome, r.tests.as_ref()))
            .collect();
        if this {
            key.push(read_as(t.outcome, own.as_ref()));
        }
        let (mut pass, mut fail) = (false, false);
        for o in key {
            match o {
                Outcome::Pass => pass = true,
                Outcome::Fail => fail = true,
            }
        }
        let passes = match (pass, fail) {
            (true, true) => flaky == Flaky::Pass,
            (true, false) => true,
            _ => false,
        };
        if passes {
            passed.push(t.task.as_str());
            if !excused.is_empty() && !fail {
                quarantined.push(QuarantinedCheck {
                    task: t.task.clone(),
                    tests: excused.into_iter().collect(),
                });
            }
        } else {
            // Read as failed for holding both outcomes, so the
            // submitter is shown the result that contradicts this run's,
            // with the host that ran it. This run's own time and host are
            // its recorded line's, which the step reads.
            let flaky = (pass && fail)
                .then(|| recorded.iter().rev().find(|r| r.outcome != t.outcome))
                .flatten()
                .map(|r| FlakyKey {
                    here: t.outcome,
                    at: None,
                    host: None,
                    other: Recorded {
                        outcome: r.outcome,
                        at: r.at.clone(),
                        branch: r.branch.clone(),
                        combination: r.combination.clone(),
                        host: r.host.clone(),
                        worktree: r.worktree.clone(),
                        log: None,
                    },
                });
            failed.push(failed_task(&t.task, &t.hash, flaky));
        }
    }
    // A check its runner skipped for tasks it depends on that ran and
    // failed is failed by those that read failed.
    let read_failed: Vec<String> = failed.iter().map(|f| f.task.clone()).collect();
    let mut unjudged = Vec::new();
    for skipped in &report.failed_by {
        let by: Vec<String> = skipped
            .by
            .iter()
            .filter(|b| read_failed.contains(b))
            .cloned()
            .collect();
        if !by.is_empty() {
            failed.push(FailedTask {
                failed_by: by,
                failed_by_left_out: 0,
                ..failed_task(&skipped.task, "", None)
            });
        } else if let Some(dependency) = skipped.by.iter().find(|b| missing.contains(b)) {
            // It is run again with its dependency, on a host whose results
            // count.
            unjudged.push(NotRun {
                task: skipped.task.clone(),
                reason: format!(
                    "its dependency {dependency} failed, whose result does not count, so it \
                     never ran"
                ),
                key: None,
                file: None,
            });
        } else if let Some(first) = skipped
            .by
            .first()
            .filter(|_| skipped.by.iter().all(|b| passed.contains(&b.as_str())))
        {
            let quarantined_dependency = quarantined.iter().any(|q| q.task == *first);
            unjudged.push(NotRun {
                task: skipped.task.clone(),
                reason: if quarantined_dependency {
                    format!(
                        "its dependency {first} failed with quarantined tests alone, so it \
                         never ran"
                    )
                } else {
                    format!(
                        "its dependency {first} failed, and its key reads passed, \
                         as flaky = \"pass\" reads a key with a pass and a fail"
                    )
                },
                key: None,
                file: None,
            });
        } else {
            // A task the check was failed by that the run gave no
            // result of leaves the check without one.
            failed.push(failed_task(&skipped.task, "", None));
        }
    }
    // A required check the runner keeps out of its CI mode is left
    // without a result, and no pass; so is one the time limit cut off,
    // named as the limit left it in a run read as timed out.
    let mut none = Vec::new();
    for task in &report.missing {
        if report.kept_out.contains(task) || report.timed_out {
            failed.push(failed_task(task, "", None));
        } else {
            none.push(NotRun {
                task: task.clone(),
                reason: NO_OUTCOME.into(),
                key: None,
                file: None,
            });
        }
    }
    // A check given the run that its report names nowhere has no outcome
    // either.
    let named = |c: &str| {
        report.tasks.iter().any(|t| t.task == c)
            || report.dependencies.iter().any(|t| t.task == c)
            || report.missing.iter().any(|m| m == c)
            || report.not_run.iter().any(|n| n.task == c)
            || report.failed_by.iter().any(|f| f.task == c)
            || report.kept_out.iter().any(|k| k == c)
    };
    for check in given.iter().filter(|c| !c.starts_with('#')) {
        if !named(check) && !none.iter().any(|n| n.task == *check) {
            none.push(NotRun {
                task: check.clone(),
                reason: NO_OUTCOME.into(),
                key: None,
                file: None,
            });
        }
    }
    let quarantine_unread = match list {
        List::Unread(why) if !failed.is_empty() => Some(why.clone()),
        _ => None,
    };
    Verdict {
        passed: failed.is_empty()
            && unproven.is_empty()
            && missing.is_empty()
            && unjudged.is_empty()
            && none.is_empty()
            && !report.timed_out,
        timed_out: report.timed_out,
        failed,
        ran,
        replayed,
        saved_ms,
        unproven,
        missing,
        unjudged,
        none,
        quarantined,
        quarantine_unread,
    }
}

/// Whether two runs were held to the same limits and run under one
/// grant: the executor, the memory, the network, the container engine,
/// and what the executor let the run reach, so a key's results are
/// weighed together, and a replay proven, only under one grant
/// (`a-keys-results-are-weighed-only-under-one-grant`). Two results
/// recorded with no grant are under one, and a result with none is under
/// no grant a run records. The cores a run was given vary with the
/// instance's load, so they are not one of them.
pub(crate) fn same_limits(a: &Enforced, b: &Enforced) -> bool {
    held_alike(a, b) && a.grant == b.grant
}

/// Whether two runs were held to the same limits but for the grant: what
/// tells an unproven replay's two whys apart.
fn held_alike(a: &Enforced, b: &Enforced) -> bool {
    (&a.kind, a.confined, a.memory, a.network, a.docker)
        == (&b.kind, b.confined, b.memory, b.network, b.docker)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `a-run-ends-with-the-push-of-its-cache-entries@76a42a521111`,
    /// `a-result-belongs-to-its-key-and-its-system@824260cddb62`: on a branch
    /// that pushes, a pass of a check that makes files answers another
    /// revision where its run pushed the files that it names, for seven days
    /// from its signature; its own revision at any age. A check that makes no
    /// file and a branch that does not push ask nothing of it, and a pass by
    /// `--again` never answers.
    #[test]
    fn a_pass_of_a_check_that_makes_files_answers_for_seven_days() {
        use crate::records::{Made, RESULT_SCHEMA};
        let now = "2026-12-27T12:00:00Z";
        let (own, other) = (Rev::new("own"), Rev::new("other"));
        let files = BTreeMap::from([("k.tar.gz".to_string(), "d".repeat(64))]);
        let made = |files: &BTreeMap<String, String>, pushed| {
            Some(Made {
                files: files.clone(),
                pushed,
                signed: "e".repeat(64),
            })
        };
        let pushed = made(&files, true);
        let none = BTreeMap::new();
        let pushes = Rules {
            pushes: true,
            ..Rules::default()
        };
        let silent = Rules::default();
        let (week, more) = ("2026-12-20T12:00:00Z", "2026-12-20T11:59:59Z");
        use NoAnswer::*;
        for (what, makes, rules, made, at, of, again, answer) in [
            ("no file", false, &pushes, None, more, &other, false, Ok(())),
            ("no push", true, &silent, None, more, &other, false, Ok(())),
            (
                "no made",
                true,
                &pushes,
                None,
                now,
                &own,
                false,
                Err(NoFiles),
            ),
            (
                "none named",
                true,
                &pushes,
                made(&none, true),
                now,
                &own,
                false,
                Err(NoFiles),
            ),
            (
                "not pushed",
                true,
                &pushes,
                made(&files, false),
                now,
                &own,
                false,
                Err(NotPushed),
            ),
            (
                "a week",
                true,
                &pushes,
                pushed.clone(),
                week,
                &other,
                false,
                Ok(()),
            ),
            (
                "a second more",
                true,
                &pushes,
                pushed.clone(),
                more,
                &other,
                false,
                Err(Old),
            ),
            (
                "its own",
                true,
                &pushes,
                pushed.clone(),
                more,
                &own,
                false,
                Ok(()),
            ),
            (
                "again",
                true,
                &pushes,
                pushed.clone(),
                now,
                &own,
                true,
                Err(Again),
            ),
            (
                "again, no file",
                false,
                &silent,
                None,
                now,
                &own,
                true,
                Err(Again),
            ),
            (
                "no time",
                true,
                &pushes,
                pushed,
                "",
                &other,
                false,
                Err(Old),
            ),
        ] {
            let r = ResultLine {
                schema: RESULT_SCHEMA.into(),
                at: at.into(),
                kind: ResultKind::Ran,
                task: "a:test".into(),
                hash: "k".into(),
                outcome: Outcome::Pass,
                host: None,
                executor: None,
                branch: "main".into(),
                combination: of.clone(),
                worktree: None,
                system: None,
                signer: Some("box".into()),
                took_ms: None,
                attempts: None,
                tests: None,
                figures: Default::default(),
                made,
                again,
            };
            assert_eq!(answers(&r, makes, &own, now, rules), answer, "{what}");
        }
    }
    use crate::policy::CheckPlace;
    use crate::records::RESULT_SCHEMA;

    /// A run read on no named system.
    fn read(report: &RunReport, results: &[ResultLine], rules: &Rules) -> Verdict {
        super::read(
            report,
            &Rev::new("c"),
            results,
            rules,
            None,
            None,
            None,
            &[],
            &[],
            &List::Off,
            Files::NONE,
        )
    }

    /// A check in the report's missing, and a check the run was given that
    /// the report names nowhere, has no outcome, saying the report holds
    /// none for it, and is never a failed task; a required check the
    /// runner keeps out of its CI mode is left without a result, as before;
    /// a tag given is asked of no report.
    #[test]
    fn a_check_the_report_holds_nothing_for_has_no_outcome() {
        let pass = report(Source::Ran { host: "h".into() }, enforced("open", false));
        let run = RunReport {
            missing: vec!["b:test".into(), "k:test".into()],
            kept_out: vec!["k:test".into()],
            never_cached: Vec::new(),
            ..pass
        };
        let given: Vec<String> = ["a:test", "b:test", "c:test", "k:test", "#gate"]
            .iter()
            .map(|c| c.to_string())
            .collect();
        let v = super::read(
            &run,
            &Rev::new("c"),
            &[],
            &rules(&["open"]),
            None,
            None,
            None,
            &given,
            &[],
            &List::Off,
            Files::NONE,
        );
        assert!(!v.passed);
        let none: Vec<(&str, &str)> = v
            .none
            .iter()
            .map(|n| (n.task.as_str(), n.reason.as_str()))
            .collect();
        assert_eq!(
            none,
            [
                ("b:test", "the run's report holds no outcome for it"),
                ("c:test", "the run's report holds no outcome for it"),
            ]
        );
        let failed: Vec<&str> = v.failed.iter().map(|f| f.task.as_str()).collect();
        assert_eq!(failed, ["k:test"], "kept out of CI, as before");
        assert!(v.unproven.is_empty() && v.missing.is_empty() && v.unjudged.is_empty());

        let whole = report(Source::Ran { host: "h".into() }, enforced("open", false));
        let v = super::read(
            &whole,
            &Rev::new("c"),
            &[],
            &rules(&["open"]),
            None,
            None,
            None,
            &given[..1],
            &[],
            &List::Off,
            Files::NONE,
        );
        assert!(v.passed && v.none.is_empty(), "{v:?}");
    }

    /// A replay saves the time its key took at its newest counted pass by
    /// `at`, wherever that pass is in the log; one whose counted pass
    /// recorded no time saves nothing, and one no counted pass proves is
    /// unproven and saves nothing.
    #[test]
    fn a_replay_saves_the_time_its_key_last_took() {
        let replays = ["a:test", "b:test", "c:test"];
        let run = RunReport {
            tasks: replays
                .iter()
                .map(|t| TaskResult {
                    took_ms: Some(10),
                    attempts: None,
                    tests: None,
                    task: t.to_string(),
                    hash: format!("{t}-key"),
                    outcome: Outcome::Pass,
                    source: Source::Replayed { from_run_at: None },
                    figures: Default::default(),
                })
                .collect(),
            ..report(
                Source::Replayed { from_run_at: None },
                enforced("open", false),
            )
        };
        let pass = |task: &str, at: &str, took_ms| ResultLine {
            task: task.into(),
            hash: format!("{task}-key"),
            at: at.into(),
            took_ms,
            ..recorded(
                ResultKind::Ran,
                Some(enforced("open", false)),
                Outcome::Pass,
            )
        };
        let results = [
            pass("a:test", "2026-11-02T00:00:00Z", Some(6000)),
            pass("a:test", "2026-11-01T00:00:00Z", Some(4000)),
            pass("b:test", "2026-11-01T00:00:00Z", None),
        ];
        let v = read(&run, &results, &rules(&["open"]));
        assert_eq!(v.saved_ms, 6000, "{v:?}");
        assert_eq!(unproven(&v), ["c:test"]);
        assert_eq!(v.replayed, 3);
    }

    /// The tasks a verdict reads unproven.
    fn unproven(v: &Verdict) -> Vec<&str> {
        v.unproven.iter().map(|u| u.task.as_str()).collect()
    }
    use sluice_seams::TaskResult;

    fn rules(trust: &[&str]) -> Rules {
        Rules {
            trust: trust.iter().map(|t| t.to_string()).collect(),
            ..Rules::default()
        }
    }

    fn enforced(kind: &str, confined: bool) -> Enforced {
        Enforced {
            kind: kind.into(),
            confined,
            processors: None,
            memory: None,
            network: None,
            docker: false,
            grant: None,
        }
    }

    fn report(source: Source, executor: Enforced) -> RunReport {
        RunReport {
            detail: None,
            kept_out: Vec::new(),
            never_cached: Vec::new(),
            tasks: vec![TaskResult {
                took_ms: None,
                attempts: None,
                tests: None,
                task: "a:test".into(),
                hash: "h".into(),
                outcome: Outcome::Pass,
                source,
                figures: Default::default(),
            }],
            missing: Vec::new(),
            not_run: Vec::new(),
            dependencies: Vec::new(),
            failed_by: Vec::new(),
            timed_out: false,
            executor,
            refusals_unread: None,
            refused: None,
        }
    }

    fn recorded(kind: ResultKind, executor: Option<Enforced>, outcome: Outcome) -> ResultLine {
        ResultLine {
            schema: RESULT_SCHEMA.into(),
            at: "t".into(),
            kind,
            task: "a:test".into(),
            hash: "h".into(),
            outcome,
            host: None,
            executor,
            branch: "main".into(),
            combination: sluice_seams::Rev::new("c"),
            worktree: None,
            system: None,
            signer: None,
            took_ms: None,
            attempts: None,
            tests: None,
            figures: Default::default(),
            made: None,
            again: false,
        }
    }

    const REFUND: &str = "app::cli::a_refund_is_refused";
    const TOTALS: &str = "app::cli::totals_add_up";

    /// A list holding `tests` quarantined for `task`.
    fn quarantined(task: &str, tests: &[&str]) -> List {
        List::Read(BTreeMap::from([(
            task.to_string(),
            tests.iter().map(|t| t.to_string()).collect(),
        )]))
    }

    /// A report's tests that failed.
    fn failing(failed: &[&str]) -> Option<RecordedTests> {
        Some(RecordedTests::Read {
            failed: failed.iter().map(|t| t.to_string()).collect(),
            flaky: Vec::new(),
        })
    }

    /// This run's fail of `a:test`, recorded with `tests`, read on an open
    /// branch under `list`.
    fn fail_read(tests: Option<RecordedTests>, list: &List) -> Verdict {
        let mut run = report(Source::Ran { host: "h".into() }, enforced("open", false));
        run.tasks[0].outcome = Outcome::Fail;
        // The run's own result gives the report its line records.
        run.tasks[0].tests = tests.as_ref().map(|t| match t {
            RecordedTests::Read { failed, flaky } => sluice_seams::TaskTests::Read {
                failed: failed.clone(),
                flaky: flaky.clone(),
                passed: Vec::new(),
            },
            RecordedTests::Unread { why } => sluice_seams::TaskTests::Unread { why: why.clone() },
        });
        let mut line = recorded(
            ResultKind::Ran,
            Some(enforced("open", false)),
            Outcome::Fail,
        );
        line.tests = tests;
        super::read(
            &run,
            &Rev::new("c"),
            &[line],
            &rules(&["open"]),
            None,
            None,
            None,
            &[],
            &[],
            list,
            Files::NONE,
        )
    }

    /// A fail whose report names only quarantined tests reads as a pass of
    /// its key, the check naming them; its result keeps its fail.
    #[test]
    fn a_fail_of_only_quarantined_tests_passes_its_check() {
        let list = quarantined("a:test", &[REFUND, TOTALS]);
        let v = fail_read(failing(&[REFUND]), &list);
        assert!(v.passed, "{v:?}");
        assert!(v.failed.is_empty());
        assert_eq!(
            v.quarantined,
            [QuarantinedCheck {
                task: "a:test".into(),
                tests: vec![REFUND.into()],
            }]
        );
        assert_eq!(v.quarantine_unread, None);
    }

    /// A fail naming a quarantined test and one that is not fails its
    /// check, as it would with no quarantine, and names no quarantine.
    #[test]
    fn a_quarantined_and_another_failed_test_fail_their_check() {
        let v = fail_read(
            failing(&[REFUND, TOTALS]),
            &quarantined("a:test", &[REFUND]),
        );
        assert!(!v.passed);
        assert_eq!(v.failed[0].task, "a:test");
        assert!(v.quarantined.is_empty());
    }

    /// A fail whose report names no failed test fails: an empty report
    /// passes nothing.
    #[test]
    fn a_fail_whose_report_names_no_failed_test_fails() {
        let v = fail_read(failing(&[]), &quarantined("a:test", &[REFUND]));
        assert!(!v.passed && v.quarantined.is_empty());
    }

    /// A fail with no report, and one whose report could not be read, fail.
    #[test]
    fn a_fail_with_no_report_or_an_unread_one_fails() {
        let list = quarantined("a:test", &[REFUND]);
        assert!(!fail_read(None, &list).passed);
        let unread = Some(RecordedTests::Unread {
            why: "app.xml is not a JUnit report".into(),
        });
        let v = fail_read(unread, &list);
        assert!(!v.passed && v.quarantined.is_empty());
    }

    /// A test whose name has a path of a computer in it is quarantined by the
    /// name that the events keep, and its failure is excused as any other's.
    /// Another test of the same function, on another path, is not.
    #[test]
    fn a_quarantined_test_with_a_path_in_its_name_fails_no_check() {
        let raw = "reads[/Users/ann/x.csv]";
        let list = quarantined("a:test", &[&told::name(raw)]);
        assert!(fail_read(failing(&[raw]), &list).passed);
        assert!(fail_read(failing(&[&told::name(raw)]), &list).passed);
        assert!(!fail_read(failing(&["reads[/Users/bob/x.csv]"]), &list).passed);
    }

    /// A test quarantined for another task excuses nothing of this one.
    #[test]
    fn a_test_quarantined_for_another_task_excuses_nothing() {
        let v = fail_read(failing(&[REFUND]), &quarantined("b:test", &[REFUND]));
        assert!(!v.passed && v.quarantined.is_empty());
    }

    /// A test found flaky that waits for an approval, and one released, is
    /// on the list but not quarantined, so it excuses nothing.
    #[test]
    fn a_test_that_waits_for_an_approval_excuses_nothing() {
        let row = |test: &str, state| QuarantineRow {
            task: "a:test".into(),
            test: test.into(),
            state,
            branch: Some("main".into()),
            combination: Some("c".into()),
            found_at: "t".into(),
            quarantined_at: None,
            approvers: Vec::new(),
            passes: 0,
            released_at: None,
            moved: false,
            cause: None,
        };
        let list = List::of(&[
            row(REFUND, QuarantineState::Flaky),
            row(TOTALS, QuarantineState::Released),
        ]);
        assert!(!fail_read(failing(&[REFUND]), &list).passed);
        assert!(!fail_read(failing(&[TOTALS]), &list).passed);
        let list = List::of(&[row(REFUND, QuarantineState::Quarantined)]);
        assert!(fail_read(failing(&[REFUND]), &list).passed);
    }

    /// A key holding a pass and a fail of quarantined tests alone reads
    /// passed, not flaky, under `flaky = "fail"`; with no list it reads as
    /// a flaky key does.
    #[test]
    fn a_pass_and_an_excused_fail_read_passed_not_flaky() {
        let run = report(Source::Ran { host: "h".into() }, enforced("open", false));
        let pass = recorded(
            ResultKind::Ran,
            Some(enforced("open", false)),
            Outcome::Pass,
        );
        let mut fail = recorded(
            ResultKind::Ran,
            Some(enforced("open", false)),
            Outcome::Fail,
        );
        fail.tests = failing(&[REFUND]);
        let r = Rules {
            flaky: Flaky::Fail,
            ..rules(&["open"])
        };
        let results = [fail, pass];
        let list = quarantined("a:test", &[REFUND]);
        let v = super::read(
            &run,
            &Rev::new("c"),
            &results,
            &r,
            None,
            None,
            None,
            &[],
            &[],
            &list,
            Files::NONE,
        );
        assert!(v.passed, "{v:?}");
        assert!(v.failed.iter().all(|f| f.flaky.is_none()));
        assert_eq!(v.quarantined[0].tests, [REFUND]);
        let before = super::read(
            &run,
            &Rev::new("c"),
            &results,
            &r,
            None,
            None,
            None,
            &[],
            &[],
            &List::Off,
            Files::NONE,
        );
        assert!(!before.passed && before.failed[0].flaky.is_some());
    }

    /// A list that could not be read lets each failure count, and a verdict
    /// that failed a check says why; one that failed none says nothing.
    #[test]
    fn a_list_not_read_lets_each_failure_count_and_says_why() {
        let unread = List::Unread("sluice_local could not be read: it is not open".into());
        let v = fail_read(failing(&[REFUND]), &unread);
        assert!(!v.passed && v.quarantined.is_empty());
        assert_eq!(
            v.quarantine_unread.as_deref(),
            Some("sluice_local could not be read: it is not open")
        );
        let run = report(Source::Ran { host: "h".into() }, enforced("open", false));
        let pass = recorded(
            ResultKind::Ran,
            Some(enforced("open", false)),
            Outcome::Pass,
        );
        let v = super::read(
            &run,
            &Rev::new("c"),
            &[pass],
            &rules(&["open"]),
            None,
            None,
            None,
            &[],
            &[],
            &unread,
            Files::NONE,
        );
        assert!(v.passed && v.quarantine_unread.is_none());
    }

    /// With no `[quarantine]` table, a fail of a test that a list would hold
    /// quarantined fails as before, the verdict the same as one read with
    /// no report.
    #[test]
    fn a_branch_with_no_quarantine_table_reads_as_before() {
        let off = fail_read(failing(&[REFUND]), &List::Off);
        assert!(!off.passed && off.quarantined.is_empty() && off.quarantine_unread.is_none());
        assert_eq!(off, fail_read(None, &List::Off));
    }

    /// A runner's time and attempts decide nothing; a pass tried twice is
    /// a pass, not a flake (`a-runners-own-figures-are-shown-and-never-read`).
    #[test]
    fn a_runners_detail_decides_nothing() {
        let plain = report(Source::Ran { host: "h".into() }, enforced("sandbox", false));
        let mut detailed = plain.clone();
        detailed.tasks[0].took_ms = Some(123_000);
        detailed.tasks[0].attempts = Some(2);
        detailed.detail = Some(sluice_seams::RunDetail {
            took_ms: Some(250_000),
            estimate_ms: Some(580_000),
            changed: vec!["app/a.rs".into()],
        });
        let r = rules(&["sandbox"]);
        let mut with = recorded(
            ResultKind::Ran,
            Some(enforced("sandbox", false)),
            Outcome::Pass,
        );
        with.took_ms = Some(123_000);
        with.attempts = Some(2);
        let without = recorded(
            ResultKind::Ran,
            Some(enforced("sandbox", false)),
            Outcome::Pass,
        );
        let a = read(&plain, &[without], &r);
        let b = read(&detailed, &[with], &r);
        assert_eq!(a, b);
        assert!(b.passed);
        assert!(b.failed.iter().all(|f| f.flaky.is_none()));
    }

    /// A result line carries its runner's detail, and a line written
    /// before it reads without.
    #[test]
    fn result_lines_carry_detail_and_old_ones_read() {
        let mut t =
            report(Source::Ran { host: "h".into() }, enforced("open", false)).tasks[0].clone();
        t.took_ms = Some(2_003);
        t.attempts = Some(2);
        let l = ResultLine::of(
            "t",
            &t,
            &enforced("open", false),
            "main",
            &sluice_seams::Rev::new("c"),
            None,
            None,
        );
        assert_eq!((l.took_ms, l.attempts), (Some(2_003), Some(2)));
        let json = serde_json::to_string(&l).unwrap();
        assert!(json.contains("\"took_ms\":2003"));
        let old = r#"{"schema":"sluice/result@1","at":"t","kind":"ran","task":"a:test","hash":"h","outcome":"pass","branch":"main","combination":"c"}"#;
        let back: ResultLine = serde_json::from_str(old).unwrap();
        assert_eq!((back.took_ms, back.attempts), (None, None));
    }

    /// Five replays read against results holding, in turn, no run of the
    /// first key, a run of the second on another system alone, a run of
    /// the third by an executor or signer the branch does not count, a
    /// trusted run of the fourth held to other limits, and a counted fail
    /// of the fifth, are each unproven with their key and why.
    #[test]
    fn an_unproven_replay_says_why_by_its_key() {
        let replays = ["a:test", "b:test", "c:test", "d:test", "e:test"];
        let run = RunReport {
            tasks: replays
                .iter()
                .map(|t| TaskResult {
                    took_ms: None,
                    attempts: None,
                    tests: None,
                    task: t.to_string(),
                    hash: format!("{t}-key"),
                    outcome: Outcome::Pass,
                    source: Source::Replayed { from_run_at: None },
                    figures: Default::default(),
                })
                .collect(),
            ..report(
                Source::Replayed { from_run_at: None },
                enforced("open", false),
            )
        };
        let line = |task: &str, executor: Enforced, system: &str, outcome| ResultLine {
            task: task.into(),
            hash: format!("{task}-key"),
            system: Some(system.into()),
            signer: Some("box".into()),
            ..recorded(ResultKind::Ran, Some(executor), outcome)
        };
        let docker = Enforced {
            docker: true,
            ..enforced("open", false)
        };
        let results = [
            line("b:test", enforced("open", false), "macos", Outcome::Pass),
            ResultLine {
                signer: Some("stranger".into()),
                ..line(
                    "c:test",
                    enforced("container", false),
                    "linux",
                    Outcome::Pass,
                )
            },
            line("d:test", docker, "linux", Outcome::Pass),
            line("e:test", enforced("open", false), "linux", Outcome::Fail),
        ];
        let whys = |v: &Verdict| -> Vec<(String, String, String)> {
            v.unproven
                .iter()
                .map(|u| (u.task.clone(), u.key.clone(), u.why.clone()))
                .collect()
        };
        let expect = |whys: &[(&str, &str)]| -> Vec<(String, String, String)> {
            whys.iter()
                .map(|(t, why)| (t.to_string(), format!("{t}-key"), why.to_string()))
                .collect()
        };

        // A branch in a host's own files.
        let v = super::read(
            &run,
            &Rev::new("c"),
            &results,
            &rules(&["open"]),
            Some("linux"),
            None,
            None,
            &[],
            &[],
            &List::Off,
            Files::NONE,
        );
        assert!(!v.passed);
        assert_eq!(
            whys(&v),
            expect(&[
                ("a:test", "no run of its key is recorded"),
                ("b:test", "its key ran only on another system"),
                (
                    "c:test",
                    "no result of its key is by a run the branch trusts"
                ),
                (
                    "d:test",
                    "no result of its key was held to this run's limits"
                ),
                (
                    "e:test",
                    "no result the branch counts for its key is a pass"
                ),
            ])
        );

        // A branch whose records are on its remote, counting `box`'s
        // signed results held to this run's limits, as `d:test`'s pass is
        // there, so it proves it.
        let signed = Rules {
            trust: vec!["box".into()],
            signed: true,
            claims: [("box".to_string(), (false, None))].into_iter().collect(),
            ..Rules::default()
        };
        let mut results = results;
        results[2] = line("d:test", enforced("open", false), "linux", Outcome::Pass);
        let v = super::read(
            &run,
            &Rev::new("c"),
            &results,
            &signed,
            Some("linux"),
            None,
            None,
            &[],
            &[],
            &List::Off,
            Files::NONE,
        );
        assert_eq!(
            whys(&v),
            expect(&[
                ("a:test", "no run of its key is recorded"),
                ("b:test", "its key ran only on another system"),
                (
                    "c:test",
                    "no result of its key is signed by a signer the branch counts"
                ),
                (
                    "e:test",
                    "no result the branch counts for its key is a pass"
                ),
            ])
        );

        // `[runs_on]` keeps every check to the pool studio, whose signer is
        // not box: a key box alone ran says so, whatever its outcome, after
        // a signer the branch does not count and before the run's limits.
        let kept = Rules {
            runs_on: [("*".to_string(), vec![CheckPlace::Pool("studio".into())])].into(),
            stands: stands(),
            ..signed
        };
        let v = super::read(
            &run,
            &Rev::new("c"),
            &results,
            &kept,
            Some("linux"),
            None,
            None,
            &[],
            &replays.map(str::to_string),
            &List::Off,
            Files::NONE,
        );
        let outside = "no result of its key is signed by a signer its [runs_on] admits";
        assert_eq!(
            whys(&v),
            expect(&[
                ("a:test", "no run of its key is recorded"),
                ("b:test", "its key ran only on another system"),
                (
                    "c:test",
                    "no result of its key is signed by a signer the branch counts"
                ),
                ("d:test", outside),
                ("e:test", outside),
            ])
        );
    }

    /// What the signers of a policy with the pool of hosts `studio` stand
    /// for: `box` and `sessions` the hosts, `studio` them and its pool.
    fn stands() -> BTreeMap<String, BTreeSet<CheckPlace>> {
        let studio = CheckPlace::Pool("studio".into());
        BTreeMap::from([
            ("box".into(), BTreeSet::from([CheckPlace::Hosts])),
            ("sessions".into(), BTreeSet::from([CheckPlace::Hosts])),
            ("studio".into(), BTreeSet::from([CheckPlace::Hosts, studio])),
        ])
    }

    /// check-places' "A run another host reported" and "A check with no
    /// entry" (`a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`):
    /// a result counts only from a signer the places of its task admit, a
    /// task the run holds by name by its own places and one it reached
    /// through a tag by the tag's. One of any other signer is missing, a
    /// fail never failed; a check no key names counts from each.
    #[test]
    fn a_result_counts_only_from_a_signer_its_places_admit() {
        let read = |key: Option<&str>, held: &str, signer: &str, outcome: Outcome| {
            let rules = Rules {
                trust: vec!["sessions".into(), "studio".into()],
                signed: true,
                claims: ["sessions", "studio"]
                    .map(|s| (s.to_string(), (false, None)))
                    .into(),
                runs_on: key
                    .map(|k| (k.to_string(), vec![CheckPlace::Pool("studio".into())]))
                    .into_iter()
                    .collect(),
                stands: stands(),
                ..Rules::default()
            };
            let mut run = report(Source::Ran { host: "h".into() }, enforced("sandbox", false));
            run.tasks[0].outcome = outcome;
            let line = ResultLine {
                signer: Some(signer.into()),
                ..recorded(ResultKind::Ran, Some(enforced("sandbox", false)), outcome)
            };
            let held = [held.to_string()];
            super::read(
                &run,
                &Rev::new("c"),
                &[line],
                &rules,
                None,
                None,
                None,
                &[],
                &held,
                &List::Off,
                Files::NONE,
            )
        };
        let (pass, fail) = (Outcome::Pass, Outcome::Fail);
        // a:test held by name, and reached through the tag #gate.
        for check in ["a:test", "#gate"] {
            for outcome in [pass, fail] {
                let v = read(Some(check), check, "sessions", outcome);
                assert_eq!(v.missing, ["a:test"], "{check}: {outcome:?}");
                assert!(!v.passed && v.failed.is_empty(), "{check}: {v:?}");
            }
            assert!(read(Some(check), check, "studio", pass).passed, "{check}");
            let v = read(Some(check), check, "studio", fail);
            assert_eq!(v.failed.len(), 1, "{check}: {v:?}");
        }
        // A key names no task the run reached only through a tag, and a
        // check no key names counts from every signer.
        for (key, held) in [(Some("a:test"), "#gate"), (None, "a:test"), (None, "#gate")] {
            assert!(read(key, held, "sessions", pass).passed, "{key:?}, {held}");
            let v = read(key, held, "sessions", fail);
            assert_eq!(v.failed.len(), 1, "{key:?}, {held}: {v:?}");
        }
    }

    /// A result from an executor the gate does not trust never satisfies
    /// it; a replay counts only through a trusted pass recorded for its key,
    /// and is otherwise unproven
    /// (`a-replay-counts-only-through-a-trusted-pass-for-its-key`).
    #[test]
    fn only_trusted_results_are_read() {
        let ran = |kind| report(Source::Ran { host: "h".into() }, enforced(kind, false));
        assert!(read(&ran("sandbox"), &[], &rules(&["sandbox"])).passed);
        assert!(!read(&ran("open"), &[], &rules(&["confined", "sandbox"])).passed);
        assert!(read(&ran("container"), &[], &rules(&["container"])).passed);

        let replay = report(
            Source::Replayed { from_run_at: None },
            enforced("open", false),
        );
        let none = read(&replay, &[], &rules(&["open"]));
        assert!(!none.passed && none.failed.is_empty());
        assert_eq!(unproven(&none), ["a:test"]);
        let pass = |kind| recorded(ResultKind::Ran, Some(enforced(kind, false)), Outcome::Pass);
        let proven = read(&replay, &[pass("open")], &rules(&["open"]));
        assert!(proven.passed && proven.unproven.is_empty());
        // A pass by an executor the gate does not trust proves nothing,
        // and neither does an earlier replay.
        assert_eq!(
            unproven(&read(&replay, &[pass("open")], &rules(&["sandbox"]))),
            ["a:test"]
        );
        let replayed = recorded(ResultKind::Replayed, None, Outcome::Pass);
        assert_eq!(
            unproven(&read(&replay, &[replayed], &rules(&["open"]))),
            ["a:test"]
        );

        // An untrusted fail at the key is not read either; nor is a
        // trusted one from runs held to other limits.
        let open_fail = recorded(
            ResultKind::Ran,
            Some(enforced("open", false)),
            Outcome::Fail,
        );
        assert!(
            read(
                &ran("sandbox"),
                std::slice::from_ref(&open_fail),
                &rules(&["sandbox"])
            )
            .passed
        );
        assert!(
            read(
                &ran("sandbox"),
                std::slice::from_ref(&open_fail),
                &rules(&["sandbox", "open"])
            )
            .passed
        );
        let sandbox_fail = recorded(
            ResultKind::Ran,
            Some(enforced("sandbox", false)),
            Outcome::Fail,
        );
        assert!(!read(&ran("sandbox"), &[sandbox_fail], &rules(&["sandbox"])).passed);
    }

    /// A key's fail under one run's limits and its pass under another's
    /// are not flaky; under the same limits they are, whatever cores each
    /// was given (`a-flaky-key-reads-as-the-policy-says-whatever-came-first`).
    #[test]
    fn a_key_is_flaky_only_under_the_same_limits() {
        let docker = Enforced {
            docker: true,
            processors: Some(4),
            ..enforced("sandbox", false)
        };
        let run = report(Source::Ran { host: "h".into() }, docker.clone());
        let before = recorded(
            ResultKind::Ran,
            Some(enforced("sandbox", false)),
            Outcome::Fail,
        );
        assert!(read(&run, &[before], &rules(&["sandbox"])).passed);
        let same = recorded(
            ResultKind::Ran,
            Some(Enforced {
                processors: Some(8),
                ..docker
            }),
            Outcome::Fail,
        );
        assert!(!read(&run, &[same], &rules(&["sandbox"])).passed);
    }

    /// `executor` under `grant`.
    fn granted(executor: Enforced, grant: Option<&str>) -> Enforced {
        Enforced {
            grant: grant.map(str::to_string),
            ..executor
        }
    }

    /// A branch whose records are on its remote, counting `box`'s signed
    /// results, reading a key with a pass and a fail as `flaky` says.
    fn signed_by_box(flaky: Flaky) -> Rules {
        Rules {
            trust: vec!["box".into()],
            signed: true,
            claims: [("box".to_string(), (false, None))].into_iter().collect(),
            flaky,
            ..Rules::default()
        }
    }

    /// A key's fail is weighed against a run's pass only under the run's
    /// grant, on a signed branch as on a host's own; a fail recorded with
    /// no grant is weighed with no run that records one, and two lines
    /// recorded with none are weighed together as before
    /// (`a-keys-results-are-weighed-only-under-one-grant`).
    #[test]
    fn a_key_is_flaky_only_under_the_same_grant() {
        let sandbox = |grant| granted(enforced("sandbox", false), grant);
        let run = |grant| report(Source::Ran { host: "h".into() }, sandbox(grant));
        let fail = |grant| recorded(ResultKind::Ran, Some(sandbox(grant)), Outcome::Fail);
        let fails = flaky(&["sandbox"], Flaky::Fail);

        // A fail under a narrower profile.
        let v = read(&run(Some("sb1:g2")), &[fail(Some("sb1:g1"))], &fails);
        assert!(v.passed, "{v:?}");
        assert!(v.failed.iter().all(|f| f.flaky.is_none()));

        // A fail under the same grant.
        let v = read(&run(Some("sb1:g1")), &[fail(Some("sb1:g1"))], &fails);
        assert!(!v.passed);
        let k = v.failed[0].flaky.clone().expect("read as flaky");
        assert_eq!((k.here, k.other.outcome), (Outcome::Pass, Outcome::Fail));

        // A branch whose state is on its remote: the run's own signed pass
        // under its grant, and a counted signer's fail under another.
        let signed = |line: ResultLine| ResultLine {
            signer: Some("box".into()),
            ..line
        };
        let own = signed(recorded(
            ResultKind::Ran,
            Some(sandbox(Some("sb1:g2"))),
            Outcome::Pass,
        ));
        let v = read(
            &run(Some("sb1:g2")),
            &[signed(fail(Some("sb1:g1"))), own.clone()],
            &signed_by_box(Flaky::Fail),
        );
        assert!(v.passed, "{v:?}");
        let v = read(
            &run(Some("sb1:g2")),
            &[signed(fail(Some("sb1:g2"))), own],
            &signed_by_box(Flaky::Fail),
        );
        assert!(!v.passed, "the same grant's fail is weighed");

        // An old fail.
        let v = read(&run(Some("sb1:g2")), &[fail(None)], &fails);
        assert!(v.passed, "{v:?}");
        let v = read(&run(Some("open:1")), &[fail(None)], &fails);
        assert!(v.passed, "{v:?}");

        // Two old lines.
        let old_pass = recorded(ResultKind::Ran, Some(sandbox(None)), Outcome::Pass);
        let both = [old_pass, fail(None)];
        let v = read(&run(None), &both, &fails);
        assert!(!v.passed);
        assert!(v.failed[0].flaky.is_some());
        assert!(read(&run(None), &both, &flaky(&["sandbox"], Flaky::Pass)).passed);
    }

    /// On a branch in a host's own files and on a signed one, a replay
    /// whose only counted pass is under another grant is unproven, and one
    /// with a pass under its own grant is proven
    /// (`a-replay-counts-only-through-a-trusted-pass-for-its-key` and
    /// `a-keys-results-are-weighed-only-under-one-grant`).
    #[test]
    fn a_replay_is_proven_only_by_a_pass_under_its_grant() {
        let open = |grant| granted(enforced("open", false), grant);
        let replay = report(Source::Replayed { from_run_at: None }, open(Some("open:1")));
        let pass = |grant, signer: Option<&str>| ResultLine {
            signer: signer.map(str::to_string),
            ..recorded(ResultKind::Ran, Some(open(grant)), Outcome::Pass)
        };
        for (rules, signer) in [
            (rules(&["open"]), None),
            (signed_by_box(Flaky::Fail), Some("box")),
        ] {
            let v = read(&replay, &[pass(Some("sb1:g1"), signer)], &rules);
            assert_eq!(unproven(&v), ["a:test"], "signed: {}", rules.signed);
            assert!(!v.passed);
            let v = read(&replay, &[pass(None, signer)], &rules);
            assert_eq!(unproven(&v), ["a:test"], "signed: {}", rules.signed);
            let v = read(
                &replay,
                &[pass(Some("sb1:g1"), signer), pass(Some("open:1"), signer)],
                &rules,
            );
            assert!(v.passed && v.unproven.is_empty(), "{v:?}");
        }
    }

    /// A replay whose key holds a counted pass held to the run's limits
    /// under another grant is unproven for its grant, on a branch in a
    /// host's own files and on a signed one; one whose key holds only a
    /// counted signer's pass held to other limits, for its limits
    /// (`a-replay-counts-only-through-a-trusted-pass-for-its-key` and
    /// `a-keys-results-are-weighed-only-under-one-grant`).
    #[test]
    fn an_unproven_replay_names_another_grant() {
        let open = |grant| granted(enforced("open", false), grant);
        let replay = report(Source::Replayed { from_run_at: None }, open(Some("open:1")));
        let pass = |executor: Enforced, signer: Option<&str>| ResultLine {
            signer: signer.map(str::to_string),
            ..recorded(ResultKind::Ran, Some(executor), Outcome::Pass)
        };
        let why =
            |v: &Verdict| -> Vec<String> { v.unproven.iter().map(|u| u.why.clone()).collect() };
        let grant = "no result of its key was run under this run's grant";
        let limits = "no result of its key was held to this run's limits";

        let v = read(
            &replay,
            &[pass(open(Some("sb1:g1")), None)],
            &rules(&["open"]),
        );
        assert_eq!(why(&v), [grant]);
        let v = read(
            &replay,
            &[pass(open(Some("sb1:g1")), Some("box"))],
            &signed_by_box(Flaky::Fail),
        );
        assert_eq!(why(&v), [grant]);

        let docker = Enforced {
            docker: true,
            ..open(Some("open:1"))
        };
        let v = read(
            &replay,
            &[pass(docker, Some("box"))],
            &signed_by_box(Flaky::Fail),
        );
        assert_eq!(why(&v), [limits]);
    }

    /// On a branch whose state is on its remote, a counted signer's fail of
    /// a key held to no network is not weighed against a run held to
    /// `network = "localhost"` that passes it
    /// (`a-flaky-key-reads-as-the-policy-says-whatever-came-first`).
    #[test]
    fn a_signed_key_is_weighed_only_under_the_runs_limits() {
        let localhost = Enforced {
            network: Some(sluice_seams::Network::Localhost),
            ..granted(enforced("sandbox", false), Some("sb1:g1"))
        };
        let run = report(Source::Ran { host: "h".into() }, localhost.clone());
        let signed = |executor: Enforced, outcome| ResultLine {
            signer: Some("box".into()),
            ..recorded(ResultKind::Ran, Some(executor), outcome)
        };
        let unheld = Enforced {
            network: None,
            ..localhost.clone()
        };
        let results = [
            signed(unheld, Outcome::Fail),
            signed(localhost.clone(), Outcome::Pass),
        ];
        let v = read(&run, &results, &signed_by_box(Flaky::Fail));
        assert!(v.passed, "{v:?}");
        assert!(v.failed.is_empty());

        let results = [
            signed(localhost.clone(), Outcome::Fail),
            signed(localhost, Outcome::Pass),
        ];
        assert!(!read(&run, &results, &signed_by_box(Flaky::Fail)).passed);
    }

    /// A task read as failed for its key holding a pass and a fail names
    /// what this run observed and the newest result that says otherwise;
    /// one that failed on its own names neither.
    #[test]
    fn a_flaky_task_names_the_result_it_contradicts() {
        let rules = rules(&["sandbox"]);
        let run = report(Source::Ran { host: "h".into() }, enforced("sandbox", false));
        let fail = |at: &str, on: &str| ResultLine {
            at: at.into(),
            combination: sluice_seams::Rev::new(on),
            host: Some(format!("host-{on}")),
            ..recorded(
                ResultKind::Ran,
                Some(enforced("sandbox", false)),
                Outcome::Fail,
            )
        };
        let v = read(&run, &[fail("t1", "c1"), fail("t2", "c2")], &rules);
        assert!(!v.passed);
        let k = v.failed[0].flaky.clone().expect("read as flaky");
        assert_eq!(k.here, Outcome::Pass);
        assert_eq!(
            (k.other.outcome, k.other.at.as_str()),
            (Outcome::Fail, "t2")
        );
        assert_eq!(k.other.combination, sluice_seams::Rev::new("c2"));
        // The host of the run it contradicts, not this run's `h`; this
        // run's own are its recorded line's, which the step fills.
        assert_eq!(k.other.host.as_deref(), Some("host-c2"));
        assert_eq!((k.at, k.host), (None, None));

        let failing = RunReport {
            tasks: vec![TaskResult {
                outcome: Outcome::Fail,
                ..run.tasks[0].clone()
            }],
            ..run.clone()
        };
        let v = read(&failing, &[], &rules);
        assert_eq!(v.failed[0].flaky, None);
    }

    /// A pass on one system never stands for another
    /// (`a-pass-on-one-system-never-stands-for-another`), and a line that
    /// names no system is the host's own.
    #[test]
    fn a_pass_on_one_system_proves_nothing_on_another() {
        let replay = report(
            Source::Replayed { from_run_at: None },
            enforced("open", false),
        );
        let on = |system: Option<&str>| ResultLine {
            system: system.map(str::to_string),
            ..recorded(
                ResultKind::Ran,
                Some(enforced("open", false)),
                Outcome::Pass,
            )
        };
        let r = rules(&["open"]);
        let v = super::read(
            &replay,
            &Rev::new("c"),
            &[on(Some("linux-x64"))],
            &r,
            Some("macos-arm64"),
            None,
            None,
            &[],
            &[],
            &List::Off,
            Files::NONE,
        );
        assert_eq!(unproven(&v), ["a:test"]);
        let v = super::read(
            &replay,
            &Rev::new("c"),
            &[on(Some("linux-x64"))],
            &r,
            Some("linux-x64"),
            None,
            None,
            &[],
            &[],
            &List::Off,
            Files::NONE,
        );
        assert!(v.passed);
        // An old line is the host's own system.
        let v = super::read(
            &replay,
            &Rev::new("c"),
            &[on(None)],
            &r,
            Some("linux-x64"),
            Some("linux-x64"),
            None,
            &[],
            &[],
            &List::Off,
            Files::NONE,
        );
        assert!(v.passed);
        let v = super::read(
            &replay,
            &Rev::new("c"),
            &[on(None)],
            &r,
            Some("macos-arm64"),
            Some("linux-x64"),
            None,
            &[],
            &[],
            &List::Off,
            Files::NONE,
        );
        assert!(!v.passed);
        // A failure names its system.
        let fail = report(Source::Ran { host: "h".into() }, enforced("open", false));
        let fail = RunReport {
            tasks: vec![TaskResult {
                outcome: Outcome::Fail,
                ..fail.tasks[0].clone()
            }],
            ..fail
        };
        let v = super::read(
            &fail,
            &Rev::new("c"),
            &[],
            &r,
            Some("linux-arm64"),
            None,
            None,
            &[],
            &[],
            &List::Off,
            Files::NONE,
        );
        assert_eq!(v.failed[0].system.as_deref(), Some("linux-arm64"));
    }

    /// On a branch whose records are on its remote, a check this run ran
    /// whose own result does not count, signed with a key the branch does
    /// not list, is missing and no pass, never failed; a result the gate
    /// counts settles it (`a-run-counts-only-through-a-signer-the-gate-trusts`).
    #[test]
    fn a_check_with_no_counted_result_is_missing_never_failed() {
        let r = Rules {
            trust: vec!["box".into()],
            signed: true,
            claims: [("box".to_string(), (false, None))].into_iter().collect(),
            ..Rules::default()
        };
        let ran = report(Source::Ran { host: "h".into() }, enforced("open", false));
        let v = read(&ran, &[], &r);
        assert!(!v.passed);
        assert!(v.failed.is_empty());
        assert_eq!(v.missing, ["a:test"]);
        let mut by_box = recorded(
            ResultKind::Ran,
            Some(enforced("open", false)),
            Outcome::Pass,
        );
        by_box.signer = Some("box".into());
        let v = read(&ran, &[by_box], &r);
        assert!(v.passed);
        assert!(v.missing.is_empty());
    }
    /// A run of `root:integration`, skipped for `api:integration`, which
    /// ran and failed under the key `d`, held to `executor`.
    fn failed_by(executor: Enforced) -> RunReport {
        RunReport {
            tasks: Vec::new(),
            dependencies: vec![TaskResult {
                took_ms: None,
                attempts: None,
                tests: None,
                task: "api:integration".into(),
                hash: "d".into(),
                outcome: Outcome::Fail,
                source: Source::Ran { host: "h".into() },
                figures: Default::default(),
            }],
            failed_by: vec![sluice_seams::FailedBy {
                task: "root:integration".into(),
                by: vec!["api:integration".into()],
            }],
            ..report(Source::Ran { host: "h".into() }, executor)
        }
    }

    /// A result recorded under `task`'s key `hash`, by `executor`.
    fn at(task: &str, hash: &str, executor: Enforced, outcome: Outcome) -> ResultLine {
        ResultLine {
            task: task.into(),
            hash: hash.into(),
            ..recorded(ResultKind::Ran, Some(executor), outcome)
        }
    }

    /// `rules(trust)` reading a key with a pass and a fail as `flaky` says.
    fn flaky(trust: &[&str], flaky: Flaky) -> Rules {
        Rules {
            flaky,
            ..rules(trust)
        }
    }

    /// A task a check was failed by is read under its own key and counted
    /// among the run's; the check is failed by it, with no key of its own
    /// (`a-task-that-failed-a-check-fails-it-under-its-own-key`).
    #[test]
    fn a_check_is_failed_by_the_task_it_depends_on() {
        let v = read(&failed_by(enforced("open", false)), &[], &rules(&["open"]));
        assert!(!v.passed);
        assert_eq!(v.ran, 1);
        assert_eq!(v.failed.len(), 2);
        let (dep, check) = (&v.failed[0], &v.failed[1]);
        assert_eq!(
            (dep.task.as_str(), dep.hash.as_str()),
            ("api:integration", "d")
        );
        assert!(dep.failed_by.is_empty() && dep.flaky.is_none());
        assert_eq!(check.task, "root:integration");
        assert_eq!(check.hash, "");
        assert_eq!(check.failed_by, ["api:integration"]);
        assert!(check.flaky.is_none() && check.log.is_none() && check.not_run.is_none());
        assert!(v.unjudged.is_empty() && v.missing.is_empty());
    }

    /// A dependency whose key holds a trusted pass, under `flaky = "fail"`,
    /// is flaky, naming the pass, and fails the check.
    #[test]
    fn a_flaky_dependency_read_as_failed_fails_the_check() {
        let open = enforced("open", false);
        let pass = at("api:integration", "d", open.clone(), Outcome::Pass);
        let v = read(&failed_by(open), &[pass], &flaky(&["open"], Flaky::Fail));
        assert!(!v.passed);
        let k = v.failed[0].flaky.clone().expect("read as flaky");
        assert_eq!((k.here, k.other.outcome), (Outcome::Fail, Outcome::Pass));
        assert_eq!(v.failed[1].failed_by, ["api:integration"]);
    }

    /// The same under `flaky = "pass"` reads the dependency passed, so
    /// nothing judged the check: unjudged, saying why, and nothing failed
    /// (`a-check-the-run-did-not-judge-has-no-outcome`).
    #[test]
    fn a_flaky_dependency_read_as_passed_leaves_the_check_unjudged() {
        let open = enforced("open", false);
        let pass = at("api:integration", "d", open.clone(), Outcome::Pass);
        let v = read(&failed_by(open), &[pass], &flaky(&["open"], Flaky::Pass));
        assert!(!v.passed);
        assert!(v.failed.is_empty());
        assert_eq!(
            v.unjudged,
            [NotRun {
                task: "root:integration".into(),
                reason: "its dependency api:integration failed, and its key reads passed, \
                         as flaky = \"pass\" reads a key with a pass and a fail"
                    .into(),
                key: None,
                file: None,
            }]
        );
    }

    /// A dependency's pass under other limits is not weighed with its
    /// fail, so the check is failed by it.
    #[test]
    fn a_dependencys_pass_under_other_limits_is_not_weighed() {
        let docker = Enforced {
            docker: true,
            ..enforced("open", false)
        };
        let pass = at(
            "api:integration",
            "d",
            enforced("open", false),
            Outcome::Pass,
        );
        let v = read(&failed_by(docker), &[pass], &flaky(&["open"], Flaky::Pass));
        assert!(!v.passed && v.unjudged.is_empty());
        assert!(v.failed[0].flaky.is_none());
        assert_eq!(v.failed[1].failed_by, ["api:integration"]);
    }

    /// On a branch whose records are on its remote, a dependency whose
    /// result no listed key signed is missing, and the check has no outcome,
    /// so that a run elsewhere is given both; one whose key the tree did not
    /// bear out is failed under it, and fails the check.
    #[test]
    fn a_dependency_with_no_counted_result_leaves_its_check_with_no_outcome() {
        let r = Rules {
            trust: vec!["box".into()],
            signed: true,
            claims: [("box".to_string(), (false, None))].into_iter().collect(),
            ..Rules::default()
        };
        let run = failed_by(enforced("open", false));
        let v = read(&run, &[], &r);
        assert!(!v.passed);
        assert_eq!(v.missing, ["api:integration"]);
        assert!(v.failed.is_empty());
        let left: Vec<_> = v.unjudged.iter().map(|n| n.task.as_str()).collect();
        assert_eq!(left, ["root:integration"]);

        let v = super::read(
            &run,
            &Rev::new("c"),
            &[],
            &r,
            None,
            None,
            Some(&[]),
            &[],
            &[],
            &List::Off,
            Files::NONE,
        );
        assert!(v.missing.is_empty());
        assert_eq!(
            (v.failed[0].task.as_str(), v.failed[0].hash.as_str()),
            ("api:integration", "d")
        );
        assert_eq!(v.failed[1].failed_by, ["api:integration"]);

        let mut by_box = at(
            "api:integration",
            "d",
            enforced("open", false),
            Outcome::Fail,
        );
        by_box.signer = Some("box".into());
        let v = read(&run, &[by_box], &r);
        assert!(v.missing.is_empty());
        assert_eq!(v.failed[1].failed_by, ["api:integration"]);
    }

    /// A check failed by two, one read failed and one read passed,
    /// is failed by the first alone.
    #[test]
    fn a_check_failed_by_two_names_those_read_failed() {
        let open = enforced("open", false);
        let mut run = failed_by(open.clone());
        run.dependencies.push(TaskResult {
            task: "ui:integration".into(),
            hash: "u".into(),
            ..run.dependencies[0].clone()
        });
        run.failed_by[0].by.push("ui:integration".into());
        let pass = at("ui:integration", "u", open, Outcome::Pass);
        let v = read(&run, &[pass], &flaky(&["open"], Flaky::Pass));
        assert!(!v.passed);
        assert_eq!(v.ran, 2);
        let names: Vec<&str> = v.failed.iter().map(|f| f.task.as_str()).collect();
        assert_eq!(names, ["api:integration", "root:integration"]);
        assert_eq!(v.failed[1].failed_by, ["api:integration"]);
    }

    /// The skipped check's own key is never read: a pass or a fail
    /// recorded under its name makes it neither flaky nor passed.
    #[test]
    fn the_skipped_checks_own_key_is_never_read() {
        let open = enforced("open", false);
        let lines = [
            at("root:integration", "r", open.clone(), Outcome::Pass),
            at("root:integration", "", open.clone(), Outcome::Pass),
        ];
        let v = read(&failed_by(open), &lines, &flaky(&["open"], Flaky::Pass));
        assert!(!v.passed);
        let check = &v.failed[1];
        assert_eq!(check.task, "root:integration");
        assert_eq!((check.hash.as_str(), check.flaky.as_ref()), ("", None));
        assert_eq!(check.failed_by, ["api:integration"]);
        assert_eq!(v.ran, 1);
    }

    /// `a:test`, ran to `outcome`, under a report that names it never
    /// cached.
    fn live(outcome: Outcome) -> RunReport {
        let mut run = report(Source::Ran { host: "h".into() }, enforced("open", false));
        run.tasks[0].outcome = outcome;
        run.never_cached = vec!["a:test".into()];
        run
    }

    /// A result of `a:test`'s key recorded on the commit `on`.
    fn on_commit(on: &str, outcome: Outcome) -> ResultLine {
        ResultLine {
            combination: Rev::new(on),
            ..recorded(ResultKind::Ran, Some(enforced("open", false)), outcome)
        }
    }

    /// A branch whose records are on its remote, counting `box`'s signed
    /// results.
    fn signed_by_the_box() -> Rules {
        Rules {
            trust: vec!["box".into()],
            signed: true,
            claims: [("box".to_string(), (false, None))].into_iter().collect(),
            ..Rules::default()
        }
    }

    /// run-outcome's "A result of a test its runner never caches counts for
    /// its commit alone": two commits' results read apart, one commit's
    /// read as `flaky` says, and a cached test's are weighed across commits
    /// (`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on`).
    #[test]
    fn a_never_cached_check_is_weighed_within_its_commit() {
        for (ran, other) in [
            (Outcome::Pass, Outcome::Fail),
            (Outcome::Fail, Outcome::Pass),
        ] {
            for says in [Flaky::Fail, Flaky::Pass] {
                let rules = flaky(&["open"], says);
                let run = live(ran);

                let apart = read(&run, &[on_commit("earlier", other)], &rules);
                assert_eq!(apart.passed, ran == Outcome::Pass, "{ran:?} {says:?}");
                assert!(apart.failed.iter().all(|f| f.flaky.is_none()));

                // The same two on one commit, and of a test that is cached.
                let cached = RunReport {
                    never_cached: vec!["b:test".into()],
                    ..run.clone()
                };
                for (run, on) in [(&run, "c"), (&cached, "earlier")] {
                    let v = read(run, &[on_commit(on, other)], &rules);
                    assert_eq!(v.passed, says == Flaky::Pass, "{ran:?} {says:?} {on}");
                    if says == Flaky::Fail {
                        let k = v.failed[0].flaky.clone().expect("read as flaky");
                        assert_eq!((k.here, k.other.outcome), (ran, other));
                        assert_eq!(k.other.combination, Rev::new(on));
                    }
                }
            }
        }
    }

    /// run-signing's "A replay that only another commit's pass would prove
    /// says so": after a key no run is recorded of, and before every other
    /// why, which read the results on the run's commit alone.
    #[test]
    fn a_replay_of_a_never_cached_check_is_proven_on_its_commit_alone() {
        let rules = rules(&["open"]);
        let mut run = live(Outcome::Pass);
        run.tasks[0].source = Source::Replayed { from_run_at: None };
        let why = |results: &[ResultLine]| -> Vec<String> {
            let v = super::read(
                &run,
                &Rev::new("c"),
                results,
                &rules,
                Some("linux"),
                Some("linux"),
                None,
                &[],
                &[],
                &List::Off,
                Files::NONE,
            );
            assert_eq!(v.passed, v.unproven.is_empty());
            v.unproven.into_iter().map(|u| u.why).collect()
        };
        let elsewhere = on_commit("earlier", Outcome::Pass);
        let on_macos = |r: ResultLine| ResultLine {
            system: Some("macos".into()),
            ..r
        };
        let own_commit = "its runner never caches it, and no run of it on this commit is recorded";
        assert_eq!(why(&[]), ["no run of its key is recorded"]);
        assert_eq!(why(std::slice::from_ref(&elsewhere)), [own_commit]);
        assert_eq!(why(&[on_macos(elsewhere.clone())]), [own_commit]);
        assert_eq!(
            why(&[elsewhere.clone(), on_macos(on_commit("c", Outcome::Pass))]),
            ["its key ran only on another system"]
        );
        assert_eq!(
            why(&[elsewhere.clone(), on_commit("c", Outcome::Fail)]),
            ["no result the branch counts for its key is a pass"]
        );
        assert!(why(&[elsewhere, on_commit("c", Outcome::Pass)]).is_empty());
    }

    /// run-outcome's "A run whose own result does not count": a counted
    /// pass on another commit leaves the test missing, and one on the run's
    /// own settles it.
    #[test]
    fn a_never_cached_checks_counted_pass_on_another_commit_leaves_it_missing() {
        let by = |signer: &str, on: &str| ResultLine {
            signer: Some(signer.into()),
            ..on_commit(on, Outcome::Pass)
        };
        let rules = signed_by_the_box();
        let run = live(Outcome::Pass);
        let v = read(&run, &[by("stranger", "c"), by("box", "earlier")], &rules);
        assert!(!v.passed && v.failed.is_empty(), "{v:?}");
        assert_eq!(v.missing, ["a:test"]);
        let v = read(&run, &[by("stranger", "c"), by("box", "c")], &rules);
        assert!(v.passed && v.missing.is_empty(), "{v:?}");
    }

    /// failed-dependency's "A dependency never cached that passed on
    /// another commit": the pass is not weighed, so the check is failed by
    /// it under `flaky = "pass"`; one on the run's commit is.
    #[test]
    fn a_never_cached_dependencys_pass_on_another_commit_is_not_weighed() {
        let open = enforced("open", false);
        let run = RunReport {
            never_cached: vec!["api:integration".into()],
            ..failed_by(open.clone())
        };
        let pass = |on: &str| ResultLine {
            combination: Rev::new(on),
            ..at("api:integration", "d", open.clone(), Outcome::Pass)
        };
        let rules = flaky(&["open"], Flaky::Pass);
        let v = read(&run, &[pass("earlier")], &rules);
        assert_eq!(v.failed.len(), 2, "{v:?}");
        assert!(v.failed[0].flaky.is_none());
        assert_eq!(v.failed[1].failed_by, ["api:integration"]);
        assert!(v.unjudged.is_empty());
        let v = read(&run, &[pass("c")], &rules);
        assert!(v.failed.is_empty(), "{v:?}");
        assert_eq!(v.unjudged.len(), 1);
    }
}
