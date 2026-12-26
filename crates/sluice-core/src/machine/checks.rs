//! What the runs of a combination are asked for, and what their ends say
//! together: which checks each run holds, what each end leaves undecided,
//! which runs a gate still lacks and which combinations open next. Each
//! function here only reads.

use std::collections::{BTreeMap, BTreeSet};

use sluice_seams::{NotRun, RunReport};

use crate::line::{HoldsRuns, Line};
use crate::policy::{CheckPlace, Rules};
use crate::records::{
    Candidate, CandidateState, CheckOutcome, Ended, FailedTask, Held, LandingIntent, RunState,
    SystemRun,
};
use crate::{start_failures, verdict};

/// Each check of `outcomes` that has none, with why.
pub(crate) fn unjudged_in(outcomes: &BTreeMap<String, CheckOutcome>) -> Vec<NotRun> {
    let none = |(task, o): (&String, &CheckOutcome)| match o {
        CheckOutcome::None { why } => Some(NotRun {
            task: task.clone(),
            reason: why.clone(),
            key: None,
            file: None,
        }),
        _ => None,
    };
    outcomes.iter().filter_map(none).collect()
}

/// What a run whose tests never started is named by where neither it nor
/// its gate names a check: the tests its policy's `[tests]` would have
/// run.
pub(crate) const UNNAMED_TESTS: &str = "[tests]";

/// The checks run `r`, one of those `c` holds, was given: its own, or where
/// it names none, every check the gate asks of `c` ([`gate_of`]).
pub(crate) fn given_checks(c: &dyn HoldsRuns, r: &SystemRun, rules: &Rules) -> Vec<String> {
    match r.checks.is_empty() {
        true => gate_of(c, rules).require,
        false => r.checks.clone(),
    }
}

/// The gate `rules` as `c` is asked for it: less each check it drops with
/// its task (`not_asked`), of which no result is asked for
/// (`a-check-dropped-with-its-task-asks-for-no-result`). Every reader of
/// what a combination needs reads this one, so none can differ.
pub(crate) fn gate_of(c: &dyn HoldsRuns, rules: &Rules) -> Rules {
    let mut rules = rules.clone();
    if c.not_asked().is_empty() {
        return rules;
    }
    let keep = |check: &String| !c.not_asked().contains(check);
    let mut lines = rules.require_lines.iter();
    let lines = rules
        .require
        .iter()
        .map(|check| (keep(check), lines.next()))
        .filter_map(|(kept, line)| line.copied().filter(|_| kept))
        .collect();
    rules.require.retain(keep);
    rules.require_lines = lines;
    rules
}

/// The run that `r`, one of `runs`, first follows, itself where it follows
/// none, and the tasks that the ends of the runs before it name as never
/// cached.
pub(crate) fn first_run<'r>(
    runs: &'r [SystemRun],
    r: &'r SystemRun,
) -> (&'r SystemRun, BTreeSet<&'r str>) {
    let mut first = r;
    let mut never_cached = BTreeSet::new();
    while let Some(before) = first.follows.and_then(|n| runs.get(n)) {
        first = before;
        let ended = first.ended.iter().flat_map(|e| &e.never_cached);
        never_cached.extend(ended.map(String::as_str));
    }
    (first, never_cached)
}

/// The checks whose places `r`, one of the runs `c` holds, is held to:
/// those it was given, where the run it first follows was given each of
/// them, else that run's. A follow-up names the tasks left undecided, which
/// a run may have reached through a tag of its own, and such a task's name
/// alone would say nothing of where its tag may run
/// (`a-policy-lists-where-a-check-may-run@840893b4924b`).
pub(crate) fn placed_checks(c: &dyn HoldsRuns, r: &SystemRun, rules: &Rules) -> Vec<String> {
    let given = given_checks(c, r, rules);
    let first = given_checks(c, first_run(c.runs(), r).0, rules);
    match given.iter().all(|c| first.contains(c)) {
        true => given,
        false => first,
    }
}

/// A candidate's runs read together, each run and its follow-ups as one,
/// each check by its last outcome.
#[derive(Default)]
pub(crate) struct RunsRead {
    /// A check failed in some run: read at once.
    pub failed: bool,
    /// The time limit ended some run: read at once.
    pub timed_out: bool,
    /// Some run ended with no live executor that may take it: read at
    /// once, with no follow-up.
    pub untaken: bool,
    /// Some run has not ended, or ended with checks undecided.
    pub waiting: bool,
    /// Each run, by its index, ended with checks undecided and followed by
    /// none: those checks, and whether any of them was unproven.
    pub follow: Vec<(usize, Vec<String>, bool)>,
}

/// What an affected reading rules out for one combination
/// ([`Sluice::unaffected`]); nothing by default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unaffected {
    /// The required checks that the combination cannot change.
    pub checks: BTreeSet<String>,
    /// The reading named no required check at all.
    pub nothing_read: bool,
}

/// Why a run bound for a pool ended with no job, each of its checks passed.
pub(crate) const NOTHING_READ: &str = "its combination changes nothing it reads, so nothing ran";

/// Whether `ended` holds no outcome at all and says neither that its time
/// limit ended it nor that nothing took it.
pub(crate) fn empty(ended: &Ended) -> bool {
    ended.outcomes.is_empty() && !ended.timed_out && !ended.untaken
}

/// How many ends in a row that count toward the bound stand behind the run
/// `last`, itself among them: along the runs that it follows, and not over
/// its combination. One that did not start counts for nothing and ends no
/// row.
pub(crate) fn in_a_row(runs: &[SystemRun], last: usize) -> u32 {
    let row = std::iter::successors(runs.get(last), |r| r.follows.and_then(|n| runs.get(n)));
    row.filter(|r| r.counted).count() as u32
}

/// `runs` read over each run and its follow-ups. An end that holds no
/// outcome at all is undecided, whichever path wrote it: each check the run
/// was given has none, or, where it was given none by name, every check of
/// it (`a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`). It is a
/// pass only for a run given no check by name where `may_plan_none`: the
/// gate names no check either, and the suite is no one command, so a run
/// that passed may have planned no task.
pub(crate) fn read_runs(runs: &[SystemRun], may_plan_none: bool) -> RunsRead {
    let mut read = RunsRead::default();
    let every = EVERY_CHECK.to_string();
    let nothing = CheckOutcome::None { why: NO_END.into() };
    for root in (0..runs.len()).filter(|n| runs[*n].follows.is_none()) {
        let mut chain = vec![root];
        let mut cur = root;
        while let Some(next) = runs.iter().position(|r| r.follows == Some(cur)) {
            chain.push(next);
            cur = next;
        }
        let mut last: BTreeMap<&String, &CheckOutcome> = BTreeMap::new();
        let mut done = true;
        for &n in &chain {
            // A run given every check decides again what stands for every
            // check of the run before it.
            if runs[n].checks.is_empty() {
                last.retain(|c, _| ![EVERY_CHECK, UNNAMED_TESTS].contains(&c.as_str()));
            }
            match &runs[n].ended {
                Some(e) if runs[n].state.done() => {
                    // A run its time limit ended reads as timed out,
                    // whatever of it failed.
                    read.timed_out |= e.timed_out;
                    read.untaken |= e.untaken;
                    for (check, outcome) in &e.outcomes {
                        read.failed |= *outcome == CheckOutcome::Failed && !e.timed_out;
                        last.insert(check, outcome);
                    }
                    if e.outcomes.is_empty() {
                        match runs[n].checks.is_empty() {
                            true if may_plan_none => {}
                            true => last.extend([(&every, &nothing)]),
                            false => last.extend(runs[n].checks.iter().map(|c| (c, &nothing))),
                        }
                    }
                }
                _ => done = false,
            }
        }
        if !done {
            read.waiting = true;
            continue;
        }
        let undecided: Vec<(&String, &CheckOutcome)> = last
            .into_iter()
            .filter(|(_, o)| **o != CheckOutcome::Passed)
            .collect();
        if !undecided.is_empty() {
            read.waiting = true;
            let unproven = undecided.iter().any(|(_, o)| **o == CheckOutcome::Unproven);
            // A follow-up of [`EVERY_CHECK`] is given every check, and so is
            // one of a run given none by name whose tests never started.
            let whole = |c: &String| {
                c == EVERY_CHECK || (c == UNNAMED_TESTS && runs[cur].checks.is_empty())
            };
            let checks = undecided
                .into_iter()
                .map(|(c, _)| c.clone())
                .filter(|c| !whole(c))
                .collect();
            read.follow.push((cur, checks, unproven));
        }
    }
    read
}

/// Why a run claimed and not started for want of the host's room ended
/// with no outcome.
pub(crate) const AT_BOUND: &str = "the host had no room for it";

/// Each of `checks` with no outcome for `why`, the run having ended before
/// it reported (`a-run-whose-executor-stopped-has-no-outcome`). A run that
/// was given no check by name, on a branch that names no required check,
/// has [`EVERY_CHECK`] with no outcome, so its follow-up
/// runs every check again and a lost run is never read as passed
/// (`sluices-runs-end-with-its-host-process@e814b716f3b1`).
pub(crate) fn lost(checks: &[String], why: &str) -> Vec<NotRun> {
    let every = [EVERY_CHECK.to_string()];
    let checks = match checks.is_empty() {
        true => &every[..],
        false => checks,
    };
    checks
        .iter()
        .map(|task| NotRun {
            task: task.clone(),
            reason: why.into(),
            key: None,
            file: None,
        })
        .collect()
}

/// What a run that was given no check by name has with no outcome where
/// it decided nothing: every check that it runs. A run given every check
/// decides it again.
pub(crate) const EVERY_CHECK: &str = "every check of the run";

/// Whether `check`, as a run's end names it, stands for every check of the
/// run and is no check's name.
pub(crate) fn stands_for_every(check: &str) -> bool {
    check == EVERY_CHECK || check == UNNAMED_TESTS
}

/// The end of a run with no outcome for each check of `none`, with why,
/// the first its cause.
pub(crate) fn with_none(none: &[NotRun], now: &str) -> Ended {
    Ended {
        at: now.to_string(),
        outcomes: none
            .iter()
            .map(|n| {
                (
                    n.task.clone(),
                    CheckOutcome::None {
                        why: n.reason.clone(),
                    },
                )
            })
            .collect(),
        timed_out: false,
        why: none.first().map(|n| n.reason.clone()),
        untaken: false,
        never_cached: Vec::new(),
        settings: Vec::new(),
        unproven: Vec::new(),
        quarantine_unread: None,
    }
}

/// The end of a run whose checks `named` are read failed, each failed.
pub(crate) fn failing(named: &[FailedTask], now: &str) -> Ended {
    Ended {
        at: now.to_string(),
        outcomes: named
            .iter()
            .map(|f| (f.task.clone(), CheckOutcome::Failed))
            .collect(),
        timed_out: false,
        why: None,
        untaken: false,
        never_cached: Vec::new(),
        settings: Vec::new(),
        unproven: Vec::new(),
        quarantine_unread: None,
    }
}

/// Why a run whose replays no counted pass proved ended with
/// checks undecided.
pub(crate) const UNPROVEN: &str = "a replay no counted pass proved";

/// Why a check that passed has no outcome, where the check profile gives no
/// words of its own for it.
pub(crate) const NOT_BORNE_OUT: &str =
    "it passed, but no signed result on this combination bears it out";

/// The decision `a-key-the-tree-does-not-bear-out-holds-the-branch`: why a
/// check whose key names a file the combination's tree does not hold has no
/// outcome, after the check profile's words `why`.
pub fn key_held_why(why: &str) -> String {
    format!("{why}, so the branch holds until a revision of it changes the check's inputs")
}

/// Whether a run of `c` failed on files its combination has: a check read
/// failed on a key its tree bears out, or by a task that did, or the time
/// limit ended the run. A forged key's failure, and a check the bound on
/// runs in a row reads failed, which carries no key, are none.
pub(crate) fn failed_on_its_files(c: &Candidate) -> bool {
    let on_key = |f: &FailedTask| !f.hash.is_empty() && f.not_run.is_none() && f.unsigned.is_none();
    let by = |task: &String| c.failed.iter().any(|f| f.task == *task && on_key(f));
    c.runs
        .iter()
        .any(|r| r.ended.as_ref().is_some_and(|e| e.timed_out))
        || c.failed
            .iter()
            .any(|f| on_key(f) || f.failed_by.iter().any(by))
}

/// Whether a combination ahead of `c`, of fewer of the same entries, failed
/// and its entry is still to be blamed: `c`'s entries hold that one, which
/// a hold would take out of the chain unblamed.
pub(crate) fn failure_ahead(line: &Line, c: &Candidate) -> bool {
    let held = line.doc.key_held.as_ref().map_or(&[][..], |h| &h.ids);
    line.doc.candidates.iter().any(|x| {
        x.on == c.on
            && x.submissions.len() < c.submissions.len()
            && c.submissions.starts_with(&x.submissions)
            && (x.state.failed() || failed_on_its_files(x))
            && !x.submissions.iter().all(|id| held.contains(id))
    })
}

/// Why a run whose results count for nothing for the branch's gate ended
/// with no outcome for them.
pub(crate) const UNCOUNTED: &str = "no result of it counts for the branch's gate";

/// Why a run whose executor stopped before it reported ended with
/// no outcome.
pub(crate) const LOST: &str = "its executor stopped before it reported";

/// Why a run ended with no outcome on a host that lost each clone of the
/// repository.
pub(crate) const NO_CLONE: &str = "its host has no clone of the repository any more";

/// Why a run that reported, and whose result the store did not take, ended
/// with no outcome. The words hold nothing from outside, which the store can
/// have refused.
pub(crate) const RESULT_REFUSED: &str = "the store did not take its result";

/// Why a run whose end holds no outcome, where a pass would name one, has
/// none.
pub(crate) const NO_END: &str = "its run ended with no outcome for any check";

/// Each check of a run by its outcome in its end: every task its report
/// names, which are of the checks it was given alone
/// ([`Sluice::of_given`]), passed unless `v` read it failed or unproven;
/// each check with none, `none`, with why; a task whose results count for
/// nothing here with none; and each check the run was given, `given`, a
/// tag among them, passed where the run passed or its report named a task
/// of it, and otherwise none, its report holding nothing for it. Empty
/// only for a run its time limit ended, and for one that passed having
/// been given no check and planned no task.
pub(crate) fn outcomes_of(
    given: &[String],
    v: &verdict::Verdict,
    report: &RunReport,
    none: &[NotRun],
) -> BTreeMap<String, CheckOutcome> {
    let mut outcomes: BTreeMap<String, CheckOutcome> = BTreeMap::new();
    for t in &report.tasks {
        outcomes.insert(t.task.clone(), CheckOutcome::Passed);
    }
    for n in none {
        outcomes.insert(
            n.task.clone(),
            CheckOutcome::None {
                why: n.reason.clone(),
            },
        );
    }
    for task in &v.missing {
        outcomes.insert(
            task.clone(),
            CheckOutcome::None {
                why: UNCOUNTED.into(),
            },
        );
    }
    for u in &v.unproven {
        outcomes.insert(u.task.clone(), CheckOutcome::Unproven);
    }
    for f in &v.failed {
        outcomes.insert(f.task.clone(), CheckOutcome::Failed);
    }
    let named = !report.tasks.is_empty() || !v.failed.is_empty();
    for check in given {
        outcomes
            .entry(check.clone())
            .or_insert_with(|| match v.passed || named {
                true => CheckOutcome::Passed,
                false => CheckOutcome::None {
                    why: verdict::NO_OUTCOME.into(),
                },
            });
    }
    // A run that did not pass reads as one that did not, whatever it was
    // given.
    if !v.passed && !v.timed_out && outcomes.values().all(|o| *o == CheckOutcome::Passed) {
        outcomes.insert(
            UNNAMED_TESTS.into(),
            CheckOutcome::None {
                why: verdict::NO_OUTCOME.into(),
            },
        );
    }
    outcomes
}

/// Why a run no host turned down, with no live executor that may take it,
/// ended at the time limit.
pub(crate) const NO_LIVE_HOST: &str = "no host that may take it was live";

/// What a run no host took before its time limit waited for, each host
/// that turned it down, for its engine or a limit its executor cannot
/// hold, named with why.
pub(crate) fn waited_for(declined: &BTreeMap<String, String>) -> String {
    let hosts: Vec<String> = declined.iter().map(|(h, w)| format!("{h}: {w}")).collect();
    format!(
        "no host that could run its tests as its policy asks took them: {}",
        hosts.join("; ")
    )
}

/// Whether this host's executor takes `run`: one for any system, or for
/// the system it is.
pub(crate) fn ours(run: &SystemRun, home: Option<&str>) -> bool {
    match run.system.as_deref() {
        None => true,
        Some(s) => Some(s) == home,
    }
}

/// A candidate's runs, one per system its gate names for some required
/// check and per list of places its checks may run in, each holding the
/// checks that need that system and may run in those places
/// (`a-pass-on-one-system-never-stands-for-another`,
/// `a-policy-lists-where-a-check-may-run@840893b4924b`). The checks are
/// grouped by [`Rules::places_of`] first, those no `[runs_on]` key names a
/// group of their own, and the groups go in one order, that group first,
/// so a combination's runs are numbered the same on every host and a
/// policy with no `[runs_on]` opens the runs it did. Within a group, the
/// checks that need no system ride in this host's run where it has one,
/// else the first, or make a run of their own for any system when no
/// check of the group names one.
pub(crate) fn open_runs(rules: &Rules, home: Option<&str>) -> Vec<SystemRun> {
    let mut groups: BTreeMap<Option<BTreeSet<CheckPlace>>, Vec<String>> = BTreeMap::new();
    for check in &rules.require {
        groups
            .entry(rules.places_of(check))
            .or_default()
            .push(check.clone());
    }
    if groups.is_empty() {
        groups.insert(None, Vec::new());
    }
    groups
        .into_values()
        .flat_map(|checks| runs_by_system(rules, home, checks))
        .collect()
}

/// The runs of `checks`, which may all run in the same places: one per
/// system some of them needs, the checks that need none in this host's run
/// where it has one, else the first, or one run for any system when none
/// of them names a system.
pub(crate) fn runs_by_system(
    rules: &Rules,
    home: Option<&str>,
    checks: Vec<String>,
) -> Vec<SystemRun> {
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut any = Vec::new();
    for check in checks {
        let systems = rules.systems_of(&check);
        if systems.is_empty() {
            any.push(check.clone());
        }
        for s in systems {
            by.entry(s.clone()).or_default().push(check.clone());
        }
    }
    system_runs(home, by, any)
}

/// The runs a candidate `c` lacks under the gate `rules`, the gate in force
/// on the revision it lands onto: each required check, on each system the
/// gate names for it or on any one where it names none, that no run of `c`
/// on that system was given or ended with an outcome for, in runs grouped
/// as [`open_runs`] groups a combination's
/// (`every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`,
/// `a-pass-on-one-system-never-stands-for-another@d3e870c68add`). None
/// where its runs hold every one, as the runs a combination opens under the
/// same gate do.
pub(crate) fn lacking_runs(c: &Candidate, rules: &Rules, home: Option<&str>) -> Vec<SystemRun> {
    let rules = &gate_of(c, rules);
    let holds = |check: &str, system: Option<&str>| {
        c.runs
            .iter()
            .filter(|r| system.is_none() || r.system.as_deref() == system)
            .any(|r| {
                r.checks.iter().any(|x| x == check)
                    || r.ended
                        .as_ref()
                        .is_some_and(|e| e.outcomes.contains_key(check))
            })
    };
    type Lacking = (BTreeMap<String, Vec<String>>, Vec<String>);
    let mut groups: BTreeMap<Option<BTreeSet<CheckPlace>>, Lacking> = BTreeMap::new();
    for check in &rules.require {
        let (by, any) = groups.entry(rules.places_of(check)).or_default();
        let systems = rules.systems_of(check);
        if systems.is_empty() && !holds(check, None) {
            any.push(check.clone());
        }
        for s in systems.iter().filter(|s| !holds(check, Some(s.as_str()))) {
            by.entry(s.clone()).or_default().push(check.clone());
        }
    }
    groups
        .into_values()
        .filter(|(by, any)| !by.is_empty() || !any.is_empty())
        .flat_map(|(by, any)| system_runs(home, by, any))
        .collect()
}

/// One run for each system `by` names, holding its checks, with the checks
/// of `any`, which need no system, in this host's run where it has one,
/// else the first; or one run for any system holding `any` where `by`
/// names none.
pub(crate) fn system_runs(
    home: Option<&str>,
    mut by: BTreeMap<String, Vec<String>>,
    any: Vec<String>,
) -> Vec<SystemRun> {
    let run = |system: Option<String>, checks: Vec<String>| SystemRun {
        system,
        checks,
        state: RunState::Open,
        place: None,
        run: None,
        no_replay: false,
        declined: BTreeMap::new(),
        lost: None,
        opened: None,
        claim: None,
        running: None,
        ended: None,
        closed: None,
        follows: None,
        no_executor: false,
        counted: false,
    };
    if by.is_empty() {
        return vec![run(None, any)];
    }
    if !any.is_empty() {
        let at = home
            .filter(|h| by.contains_key(*h))
            .map(str::to_string)
            .unwrap_or_else(|| by.keys().next().expect("a system").clone());
        let checks = by.get_mut(&at).expect("a system");
        for c in any {
            if !checks.contains(&c) {
                checks.push(c);
            }
        }
    }
    by.into_iter().map(|(s, c)| run(Some(s), c)).collect()
}

/// The formed candidates of `chain` whose runs open next, as far as the
/// window reaches beside those under test; under deepest first, the
/// deepest, or those it skipped once it failed.
pub(crate) fn to_open(line: &Line, rules: &Rules, chain: &[String]) -> Vec<String> {
    let running = line
        .doc
        .candidates
        .iter()
        .filter(|c| c.state.under_test())
        .count();
    let window = line.window(rules.parallel).saturating_sub(running);
    if window == 0 || chain.is_empty() {
        return Vec::new();
    }
    let cands: Vec<&Candidate> = chain
        .iter()
        .map(|id| line.candidate(id).expect("a chain's candidate"))
        .collect();
    let failed = cands.iter().position(|c| c.state.failed());
    let formed = |cands: &[&Candidate]| -> Vec<String> {
        cands
            .iter()
            .filter(|c| c.state == CandidateState::Formed)
            .take(window)
            .map(|c| c.id.clone())
            .collect()
    };
    if !rules.batch {
        formed(&cands)
    } else if cands.iter().any(|c| c.state.under_test())
        && (rules.hold.is_none() || failed.is_some())
    {
        // Only a branch with a hold tests the deepest beside one under
        // test, and never while a failure is found out.
        Vec::new()
    } else if let Some(f) = failed {
        // The deepest failed: test the candidates it skipped.
        formed(&cands[..f])
    } else {
        // Deepest first, as deep as the window reaches.
        let d = line.window(rules.parallel).min(cands.len());
        formed(&cands[d - 1..d])
    }
}

/// Whether `ids` are takes alone of `base`, the base the branch of `line`
/// follows, and none where it follows none: what a round forms and lands
/// asking no remote
/// (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).
pub(crate) fn takes_alone(line: &Line, base: Option<&str>, ids: &[u64]) -> bool {
    let Some(base) = base else {
        return false;
    };
    !ids.is_empty()
        && ids.iter().all(|id| {
            line.subs
                .get(id)
                .is_some_and(|s| crate::takes::is_take_of(s, base))
        })
}

/// Seconds from one record time to another.
pub(crate) fn seconds_between(from: &str, to: &str) -> Option<f64> {
    let from = chrono::DateTime::parse_from_rfc3339(from).ok()?;
    let to = chrono::DateTime::parse_from_rfc3339(to).ok()?;
    Some((to - from).num_milliseconds() as f64 / 1000.0)
}

/// Whether a wait of `wait` seconds that began at `since` goes on at `now`. A
/// clock that went back ends it, and so does a time that cannot be read.
pub(crate) fn still_waits(since: &str, wait: f64, now: &str) -> bool {
    seconds_between(since, now).is_some_and(|passed| (0.0..wait).contains(&passed))
}

/// Whether `limit` seconds passed since `since` at `now`. Where the clock went
/// back, it counts from its new time to the old one, so a small step back ends
/// nothing early and a large one prolongs nothing.
pub(crate) fn is_over(since: &str, limit: f64, now: &str) -> bool {
    !still_waits(since, limit, now) && !still_waits(now, limit, since)
}

/// How many candidates from the front of a chain may land: those that
/// passed, in order; under deepest first, everything up to the deepest
/// that passed with no failure ahead of it
/// (`a-branch-moves-only-to-a-passed-candidate-in-chain-order`).
pub(crate) fn landable(cands: &[Candidate], batch: bool) -> usize {
    if !batch {
        return cands
            .iter()
            .take_while(|c| c.state == CandidateState::Passed)
            .count();
    }
    let mut n = 0;
    for (i, c) in cands.iter().enumerate() {
        if c.state.failed() {
            break;
        }
        if c.state == CandidateState::Passed {
            n = i + 1;
        }
    }
    n
}

/// Whether the first `n` candidates, which may land, wait instead for the
/// deepest candidate holding them that is under test, the hold not yet run
/// from the earliest of their verdicts; and if so, for what and until when
/// (`a-passed-candidate-waits-for-a-deeper-one-no-longer-than-the-hold`).
pub(crate) fn held(
    cands: &[Candidate],
    n: usize,
    hold: Option<std::time::Duration>,
    now: &str,
) -> Option<Held> {
    let hold = hold?;
    let by = cands[n..].iter().rev().find(|c| c.state.under_test())?;
    let since = cands[..n]
        .iter()
        .filter_map(|c| c.passed_at.as_deref())
        .min()?;
    let began = chrono::DateTime::parse_from_rfc3339(since).ok()?;
    let until = began + chrono::Duration::from_std(hold).ok()?;
    still_waits(since, hold.as_secs_f64(), now).then(|| Held {
        by: by.submissions.clone(),
        until: until
            .to_utc()
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
    })
}

/// Whether `host`, a host or `pool/<pool>`, waits at `now` to try `line`'s
/// branch again on the system of `run`, a combination's or `asked` for.
pub(crate) fn waits_there(
    line: &Line,
    host: &str,
    run: &SystemRun,
    asked: bool,
    now: &str,
) -> bool {
    let first = line.doc.first_combination();
    let standing = &line.doc.start_failures;
    start_failures::waits(standing, host, run.system.as_deref(), asked, first, now).is_some()
}

/// The deployment's bound on a candidate's runs in a row that leave a
/// check not run and fail none on its own result, past which it reads not
/// passed (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`).
pub const NOT_RUN_BOUND: u32 = 3;

/// Whether the verdict that `intent`'s last commit names, the one its
/// landing is covered by, was judged under the gate `rules` that the landed
/// revision carries: its candidate's runs hold a result for every check on
/// every system that gate requires
/// (`every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`).
/// Not where `candidates`, the branch's as the landing found them, hold no
/// such candidate.
pub(crate) fn judged_under(
    candidates: &[Candidate],
    intent: &LandingIntent,
    rules: Option<&Rules>,
) -> bool {
    let Some(tested) = intent.commits.last().map(|c| &c.tested) else {
        return false;
    };
    let Some(c) = candidates.iter().find(|c| c.revision == *tested) else {
        return false;
    };
    rules.is_none_or(|rules| lacking_runs(c, rules, None).is_empty())
}
