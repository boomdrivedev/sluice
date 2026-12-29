//! Runs: who takes one, how it starts and ends, what follows it, and the
//! verdict that the ends of a combination's runs give.

use std::collections::{BTreeMap, BTreeSet};

use sluice_seams::{NotRun, RunHandle, SettingsRefusal, StartFailed};

use super::checks::{
    empty, failed_on_its_files, failing, gate_of, given_checks, in_a_row, is_over, lost, ours,
    placed_checks, read_runs, waited_for, waits_there, with_none, RunsRead, AT_BOUND, LOST,
    NOT_RUN_BOUND, NO_CLONE, NO_END, NO_LIVE_HOST, PUSH_FAILED, RESULT_REFUSED,
};
use super::forming::Gate;
use super::holds::Tree;
use super::log::{self, write::Decision};
use super::report::{JobEnd, Kept, Report};
use super::{Change, Draft, Judged, Refusal, RunRead, RunRef, Turn};
use crate::asked::chains;
use crate::line::{HoldsRuns, Line, RunOwner};
use crate::policy::Rules;
use crate::records::{
    CandidateState, CheckOutcome, Ended, FailedTask, LostRun, RunState, SystemRun, SETTINGS_CHECK,
};
use crate::told::Words;
use sluice_events::Event;

#[cfg(test)]
mod tests;

/// The ends of the runs of `line`, a branch on a remote, that the host of
/// `turn` holds and can read no more, since it has no clone of the repository
/// left. It says them itself, whoever leads: the lead waits for it while it is
/// connected.
pub fn ends_with_no_clone(line: &Line, turn: &Turn) -> Result<Vec<Event>, Refusal> {
    let holds = |r: &SystemRun| r.ended.is_none() && r.holder() == Some(&*turn.host);
    let mut changes = Vec::new();
    for (owner, run, r) in line.runs().filter(|(_, _, r)| holds(r)) {
        let run = RunRef {
            owner: owner.into(),
            run,
        };
        let not_run = lost(&r.checks, NO_CLONE);
        changes.push(Change::RunLost {
            run: run.clone(),
            lost: LostRun {
                host: turn.host.clone(),
                system: r.system.clone(),
                not_run: not_run.clone(),
            },
            counts: true,
        });
        changes.push(Change::RunEnded {
            run,
            ended: Box::new(with_none(&not_run, &turn.at)),
            failed: Vec::new(),
            output: None,
            left: false,
            read: None,
            page: None,
        });
    }
    let of = Decision {
        turn,
        cause: None,
        has_remote: true,
        id_of: &|_| None,
    };
    log::write::events(line, of, &changes)
}

/// A host that takes runs, by what decides which it may take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claimer {
    /// Its name.
    pub name: String,
    /// The signer that it signs as.
    pub signer: Option<String>,
    /// The systems that its own `[runs]` names; none where it names none,
    /// and it runs those of the system it is.
    pub systems: Option<Vec<String>>,
    /// The policy's name for the system that it is.
    pub home: Option<String>,
    /// The branch's policy lists the key that it signs with.
    pub listed: bool,
}

impl Claimer {
    /// Whether it may take `run`, one of the runs that `c` holds: open, of a
    /// system that it runs, one whose checks may all run on it by the signer
    /// it signs as, whatever room it has
    /// (`a-policy-lists-where-a-check-may-run@840893b4924b`), and one whose
    /// result signed by it the gate would count.
    pub fn may_take(&self, c: &dyn HoldsRuns, run: &SystemRun, rules: &Rules) -> bool {
        run.state == RunState::Open
            && run.claim.is_none()
            && self.runs_system(run)
            && rules.may_run_on(&placed_checks(c, run, rules), self.signer.as_deref())
            && self.counts(run, rules)
    }

    /// Whether it runs `run`'s system: a run for no system, or for one that
    /// its `[runs]` names, or for the one that it is.
    pub fn runs_system(&self, run: &SystemRun) -> bool {
        match (&self.systems, run.system.as_deref()) {
            (_, None) => true,
            (Some(list), Some(s)) => list.iter().any(|x| x == s),
            (None, Some(_)) => ours(run, self.home.as_deref()),
        }
    }

    /// Whether the gate would count `run`'s result signed by it: any where
    /// each host's own files hold the branch, and otherwise one by a signer
    /// that the gate trusts for what it needs, with a key that the policy
    /// lists (`a-run-counts-only-through-a-signer-the-gate-trusts`).
    pub fn counts(&self, run: &SystemRun, rules: &Rules) -> bool {
        if !rules.signed {
            return true;
        }
        let Some(signer) = &self.signer else {
            return false;
        };
        let Some((may_confine, _)) = rules.claims.get(signer) else {
            return false;
        };
        let system = run.system.as_deref().or(self.home.as_deref());
        self.listed && (!rules.confined || *may_confine) && rules.may_claim(signer, system)
    }
}

/// Who takes a run.
#[derive(Clone, Debug)]
pub enum By {
    /// A host, with its part of its own room held.
    Host(Claimer),
    /// A pool, by the claim `pool/<pool>/<n>-<revision>`, its job to be
    /// started.
    Pool(String),
}

/// A run is taken.
#[derive(Clone, Debug)]
pub struct Claim {
    /// The gate as whoever takes the run holds it. A host takes a run under
    /// the gate that it holds, and the run's end is judged under the one in
    /// force, so a host behind a landing refuses itself nothing.
    pub rules: Rules,
    /// The run.
    pub run: RunRef,
    /// Who takes it.
    pub by: By,
    /// What its combination changes could not be read, so that each of its
    /// checks runs.
    pub every_check: bool,
}

pub(super) fn claim(draft: &mut Draft, claim: &Claim) -> Result<(), Refusal> {
    let rules = &claim.rules;
    let closed = || Refusal::NotOpen(claim.run.clone());
    // The lead alone takes a run for a pool.
    if draft.named() && matches!(claim.by, By::Pool(_)) {
        draft.decides()?;
    }
    let owner = draft.line.owner(&claim.run.owner).ok_or_else(closed)?;
    if claim.run.run >= owner.runs.len() {
        return Err(closed());
    }
    let run = owner.placed(claim.run.run);
    let (host, may) = match &claim.by {
        By::Host(host) => (host.name.as_str(), host.may_take(&owner, &run, rules)),
        By::Pool(name) => (
            name.as_str(),
            run.state == RunState::Open && run.claim.is_none(),
        ),
    };
    let at = &draft.turn.at;
    let waits =
        matches!(claim.by, By::Host(_)) && waits_there(&draft.line, host, &run, owner.asked(), at);
    if !may || waits {
        return Err(closed());
    }
    let by = host.to_string();
    let every = |c: &crate::records::Candidate| c.every_check;
    let known = draft.line.candidate(&claim.run.owner).is_none_or(every);
    if claim.every_check && !known {
        draft.change(Change::EveryCheck {
            combination: claim.run.owner.clone(),
        });
    }
    draft.change(Change::RunClaimed {
        run: claim.run.clone(),
        by,
        // The reader names it by the run's id.
        place: None,
    });
    Ok(())
}

/// The checks of an open run, bound for a pool, that its combination cannot
/// change: they pass with nothing run, and no job starts for them.
#[derive(Clone, Debug)]
pub struct Spare {
    /// The gate in force.
    pub gate: Gate,
    /// The run.
    pub run: RunRef,
    /// The checks; `None` where what the combination changes could not be
    /// read, so that its runs run every check.
    pub checks: Option<Vec<String>>,
}

pub(super) fn spare(draft: &mut Draft, spare: &Spare) {
    let run = &spare.run;
    // On a revision that no verdict covers, every check runs.
    if draft.named() && !spare.gate.covered(&draft.line) {
        return;
    }
    let Some(checks) = &spare.checks else {
        // Whoever takes the run says it.
        if draft.named() {
            return;
        }
        draft.change(Change::EveryCheck {
            combination: run.owner.clone(),
        });
        return;
    };
    let Some(r) = draft.run(run).filter(|r| r.state == RunState::Open) else {
        return;
    };
    let (line, at) = (&draft.line, &draft.turn.at);
    for change in spared(line, run, &r, checks, at).unwrap_or_default() {
        draft.change(change);
    }
}

/// What it changes that those of `checks` which the open run `r`, `run`,
/// holds pass with nothing run; none where it is open no more, or holds none
/// of them. Where they are not all that it holds, they end in a run of their
/// own, of the same system.
pub(super) fn spared(
    line: &Line,
    run: &RunRef,
    r: &SystemRun,
    checks: &[String],
    now: &str,
) -> Option<Vec<Change>> {
    let (kept, spared): (Vec<String>, Vec<String>) =
        r.checks.iter().cloned().partition(|c| !checks.contains(c));
    if spared.is_empty() || r.state != RunState::Open {
        return None;
    }
    let ended = Ended {
        outcomes: spared
            .iter()
            .map(|check| (check.clone(), CheckOutcome::Passed))
            .collect(),
        why: Some(super::checks::NOTHING_READ.into()),
        ..with_none(&[], now)
    };
    let mut changes = vec![Change::ChecksSkipped {
        run: run.clone(),
        checks: spared.clone(),
    }];
    let mut at = run.clone();
    if !kept.is_empty() {
        at.run = line.owner(&run.owner)?.runs.len();
        let own = SystemRun {
            checks: spared,
            opened: Some(now.into()),
            declined: BTreeMap::new(),
            lost: None,
            ..r.clone()
        };
        changes.push(Change::RunNarrowed {
            run: run.clone(),
            checks: kept,
        });
        changes.push(Change::RunOpened {
            owner: run.owner.clone(),
            opened: Box::new(own),
        });
    }
    changes.push(Change::RunEnded {
        run: at,
        ended: Box::new(ended),
        failed: Vec::new(),
        output: None,
        left: false,
        read: None,
        page: None,
    });
    Some(changes)
}

/// Which open runs of a combination a live executor may take, whatever room
/// it has.
#[derive(Clone, Debug)]
pub struct Look {
    /// The gate in force.
    pub gate: Gate,
    /// The combination, or the ask.
    pub owner: String,
    /// Each open run, by its place among the owner's runs, and whether one
    /// may take it.
    pub takeable: BTreeMap<usize, bool>,
}

pub(super) fn look(draft: &mut Draft, look: &Look) -> Result<(), Refusal> {
    look.gate.check(&draft.line)?;
    let rules = &look.gate.rules;
    let Some(owner) = draft.line.owner(&look.owner) else {
        return Ok(());
    };
    for (&n, &takeable) in &look.takeable {
        let Some(r) = owner.runs.get(n).filter(|r| r.state == RunState::Open) else {
            continue;
        };
        let run = RunRef {
            owner: look.owner.clone(),
            run: n,
        };
        if r.no_executor == takeable {
            draft.change(Change::RunUnplaceable {
                run: run.clone(),
                none: !takeable,
            });
        }
        // A run that a live executor may take is under no limit while it
        // waits: its limit counts from its own start.
        let opened = r.opened.as_deref().or(owner.opened.as_deref());
        let limit = rules.timeout.zip(opened);
        let over =
            limit.is_some_and(|(limit, at)| is_over(at, limit.as_secs_f64(), &draft.turn.at));
        // One that the branch's own lists leave nowhere to run waits for the
        // mend of them.
        let places = rules.run_places(&placed_checks(&owner, r, rules));
        let nowhere = places.is_some_and(|p| p.is_empty());
        if takeable || nowhere || !over || owner.asked() {
            continue;
        }
        if draft.named() {
            let window = draft.line.window(rules.parallel);
            draft.ordered(&[&look.owner])?;
            draft.change(Change::Judged(Box::new(Judged {
                combination: look.owner.clone(),
                result: CandidateState::NotPassed,
                failed: Vec::new(),
                window,
                no_host: true,
            })));
            return Ok(());
        }
        let why = match r.declined.is_empty() {
            false => waited_for(&r.declined),
            true => NO_LIVE_HOST.to_string(),
        };
        let none = lost(&given_checks(&owner, r, rules), &why);
        draft.change(Change::RunEnded {
            run,
            ended: Box::new(Ended {
                untaken: true,
                ..with_none(&none, &draft.turn.at)
            }),
            failed: Vec::new(),
            output: None,
            left: false,
            read: None,
            page: None,
        });
    }
    Ok(())
}

/// A host turns down each open run that it may take, for what it lacks. It
/// says so once for each reason.
#[derive(Clone, Debug)]
pub struct Decline {
    /// The gate that it reads its runs under.
    pub rules: Rules,
    /// The host.
    pub host: Claimer,
    /// What it lacks.
    pub why: Words,
}

pub(super) fn decline(draft: &mut Draft, decline: &Decline) {
    // One that signs with a key that the policy does not list says so on
    // each run that it would take with a listed key.
    let host = Claimer {
        listed: true,
        ..decline.host.clone()
    };
    let why = &decline.why;
    let owners: Vec<RunOwner> = draft
        .line
        .owners_at_work(false)
        .chain(draft.line.owners_at_work(true))
        .collect();
    for c in owners {
        for (run, r) in c.runs.iter().enumerate() {
            let said = r.declined.get(&host.name).map(String::as_str) == Some(why.as_str());
            if said || !host.may_take(&c, r, &decline.rules) {
                continue;
            }
            draft.change(Change::RunDeclined {
                run: RunRef {
                    owner: c.id.clone(),
                    run,
                },
                host: host.name.clone(),
                why: why.clone(),
            });
        }
    }
}

/// A pool was asked for the job of a run.
#[derive(Clone, Debug)]
pub struct Dispatched {
    /// The run.
    pub run: RunRef,
    /// The claim that the job is started under.
    pub claim: String,
    /// The forge's words, where it gave no answer that could be read.
    pub unanswered: Option<String>,
}

pub(super) fn dispatched(draft: &mut Draft, sent: &Dispatched) {
    let claimed = |r: &SystemRun| r.holder() == Some(sent.claim.as_str());
    if draft.run(&sent.run).is_some_and(|r| claimed(&r)) {
        draft.change(Change::RunDispatched {
            run: sent.run.clone(),
            unanswered: sent.unanswered.clone(),
        });
    }
}

/// How a run is held by whoever speaks for it. What is said of a run that is
/// held otherwise by now changes nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Open, and taken by nobody.
    Open,
    /// Taken under this claim, and not started.
    Claimed(String),
    /// Running under this claim.
    Running(String),
    /// Taken or running under this claim.
    Held(String),
}

impl Hold {
    fn holds(&self, r: &SystemRun) -> bool {
        // A run that names no holder is of the one computer that decides.
        let by = |claim: &str| r.holder().unwrap_or_default() == claim;
        match self {
            Hold::Open => r.state == RunState::Open && r.claim.is_none(),
            Hold::Claimed(claim) => r.state == RunState::Claimed && by(claim),
            Hold::Running(claim) => r.state == RunState::Running && by(claim),
            Hold::Held(claim) => r.state.held() && by(claim),
        }
    }
}

/// The checks of a run began.
#[derive(Clone, Debug)]
pub struct Started {
    /// The run.
    pub run: RunRef,
    /// How it is held.
    pub hold: Hold,
    /// What the runner knows it by, for a run of a host.
    pub handle: Option<RunHandle>,
    /// When they began, by the run's own record.
    pub since: String,
}

pub(super) fn started(draft: &mut Draft, started: &Started) {
    let Some(r) = draft.run(&started.run) else {
        return;
    };
    if r.state != RunState::Claimed || !started.hold.holds(&r) {
        return;
    }
    draft.change(Change::RunStarted {
        run: started.run.clone(),
        handle: started.handle.clone(),
        since: started.since.clone(),
    });
    // A run that this host started ends its failure to start one
    // (`a-run-whose-gate-never-started-blames-no-one`).
    if started.handle.is_some() {
        let host = draft.turn.host.clone();
        draft.started_again(host, None);
    }
}

/// A run's end.
#[derive(Clone, Debug)]
pub struct End {
    /// The run.
    pub run: RunRef,
    /// How it is held. The end of a run that is held otherwise by now
    /// changes nothing.
    pub hold: Hold,
    /// The gate that the run was given its checks under.
    pub rules: Rules,
    /// Whether its place is still to be let go.
    pub left: bool,
    /// What it came to.
    pub how: How,
}

/// What a run came to.
#[derive(Clone, Debug)]
pub enum How {
    /// Its host had no room for it: it counts toward nothing.
    NoRoom,
    /// Its place could not be made: it counts toward nothing.
    Unmade(Vec<NotRun>),
    /// Its checks could not be started: the queue's own fault, kept for the
    /// host or the pool, and nobody's work
    /// (`a-run-whose-gate-never-started-blames-no-one`).
    NotStarted {
        /// The host, or `pool/<pool>`.
        host: String,
        /// The step that failed, with its words.
        failed: StartFailed,
        /// Each check that was not run, with why.
        not_run: Vec<NotRun>,
    },
    /// Nothing can start it where it was to run, for the branch's own
    /// fault: it counts toward nothing.
    Unusable(String),
    /// The settings check refuses its tree, for these.
    Refused(Vec<SettingsRefusal>),
    /// Its executor stopped before it reported.
    Stopped {
        /// The system that it ran on.
        system: Option<String>,
        /// What it printed until then, once that is kept.
        kept: Option<Kept>,
    },
    /// Its holder showed no sign of life for the bound.
    Lapsed {
        /// The system that it was to run on.
        system: Option<String>,
        /// Why.
        why: String,
    },
    /// It reported, and the store did not take the event of it, such as one
    /// that is too large. So no run stays without an end.
    ResultRefused,
    /// Its checks ran, and the push of its files did not finish: nothing of it
    /// is signed or recorded, and it blames nobody
    /// (`a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`).
    PushFailed {
        /// What the command said.
        words: String,
    },
    /// Its report.
    Reported(Box<Report>),
    /// What the job of a pool handed over.
    Job(Box<JobEnd>),
}

pub(super) fn end(draft: &mut Draft, end: &End) {
    // Only the lead says that a holder shows no sign of life.
    if draft.named() && matches!(end.how, How::Lapsed { .. }) && draft.decides().is_err() {
        return;
    }
    let Some(owner) = draft.line.owner(&end.run.owner) else {
        return;
    };
    let Some(r) = owner.runs.get(end.run.run).filter(|r| end.hold.holds(r)) else {
        return;
    };
    let given = given_checks(&owner, r, &end.rules);
    let now = draft.turn.at.clone();
    let run = &end.run;
    // The store refuses the same end each time.
    let refused = draft.line.doc.named.run_id(run);
    let refused = refused.is_some_and(|id| draft.line.own.ends_refused.contains(id));
    let how = if refused {
        &How::ResultRefused
    } else {
        &end.how
    };
    let plain = |ended: Ended| Ending {
        ended,
        failed: Vec::new(),
        output: None,
        read: None,
        page: None,
    };
    let ending = match how {
        How::NoRoom => plain(with_none(&lost(&given, AT_BOUND), &now)),
        How::Unmade(not_run) => {
            draft.say_lost(run, not_run, false);
            plain(with_none(not_run, &now))
        }
        How::NotStarted {
            host,
            failed,
            not_run,
        } => {
            // A pool's run is said lost by the pool's fault alone.
            if !host.starts_with("pool/") {
                draft.say_lost(run, not_run, false);
            }
            draft.change(Change::StartFailed {
                run: run.clone(),
                host: host.clone(),
                failed: failed.clone(),
            });
            plain(with_none(not_run, &now))
        }
        How::Unusable(why) => plain(with_none(&lost(&given, why), &now)),
        How::Refused(why) => plain(refused_end(why.clone(), &now)),
        How::Stopped { system, kept } => {
            let none = lost(&given, LOST);
            draft.say_lost(run, &none, true);
            draft.unreported(run, &none, system.as_deref(), kept.as_ref())
        }
        How::ResultRefused => {
            let none = lost(&given, RESULT_REFUSED);
            draft.say_lost(run, &none, true);
            draft.unreported(run, &none, None, None)
        }
        How::PushFailed { words } => {
            let none = lost(&given, &format!("{PUSH_FAILED}{words}"));
            draft.say_lost(run, &none, true);
            draft.unreported(run, &none, None, None)
        }
        How::Lapsed { system, why } => {
            let host = r.holder().unwrap_or(&draft.turn.host).to_string();
            draft.change(Change::ClaimLapsed {
                run: run.clone(),
                host,
            });
            let none = lost(&given, why);
            draft.unreported(run, &none, system.as_deref(), None)
        }
        How::Reported(report) => super::report::reported(draft, &owner, run, &end.rules, report),
        How::Job(job) => super::report::job_ended(draft, &owner, run, &given, job),
    };
    let failed = ending.failed.clone();
    let verdict = failure_of(&ending.ended);
    draft.change(Change::RunEnded {
        run: run.clone(),
        ended: Box::new(ending.ended),
        failed: ending.failed,
        output: ending.output,
        left: end.left,
        read: ending.read.map(Box::new),
        page: ending.page,
    });
    if let Some(result) = verdict {
        draft.judge_failed(&run.owner, result, failed, end.rules.parallel);
    }
}

/// The verdict that a run's end `ended` gives its combination alone,
/// whatever its other runs come to; none where they decide it, or where its
/// tree is still to be read.
fn failure_of(ended: &Ended) -> Option<CandidateState> {
    let failed = ended.outcomes.values().any(|o| *o == CheckOutcome::Failed);
    match (ended.settings.is_empty(), ended.timed_out) {
        (true, true) => Some(CandidateState::TimedOut),
        (true, false) if failed => Some(CandidateState::Failed),
        _ => None,
    }
}

/// What a run's end writes.
pub(super) struct Ending {
    pub ended: Ended,
    pub failed: Vec<FailedTask>,
    pub output: Option<super::Printed>,
    pub read: Option<RunRead>,
    /// The page of the pool's job.
    pub page: Option<String>,
}

/// The end of a run whose tree fails the settings check for `why`.
fn refused_end(why: Vec<SettingsRefusal>, now: &str) -> Ended {
    Ended {
        outcomes: [(SETTINGS_CHECK.to_string(), CheckOutcome::Failed)].into(),
        settings: why,
        ..with_none(&[], now)
    }
}

impl Draft {
    /// The run that `run` names, as it stands.
    pub(super) fn run(&self, run: &RunRef) -> Option<SystemRun> {
        self.line.owner(&run.owner)?.runs.get(run.run).cloned()
    }

    /// A combination whose run failed has its verdict in the same decision,
    /// with all that the run's end read of each failed check, where the host
    /// that decides leads the branch. Another host's run is judged by the
    /// lead.
    fn judge_failed(
        &mut self,
        id: &str,
        result: CandidateState,
        failed: Vec<FailedTask>,
        parallel: usize,
    ) {
        let lead = self.line.doc.lead.as_ref();
        if self.named() || lead.is_some_and(|lead| *lead != self.turn.host) {
            return;
        }
        let under_test = |c: &&crate::records::Candidate| c.state.under_test();
        if self.line.candidate(id).filter(under_test).is_none() {
            return;
        }
        self.change(Change::Judged(Box::new(Judged {
            combination: id.into(),
            result,
            failed,
            window: self.line.window(parallel),
            no_host: false,
        })));
    }

    /// `host` started a run again: its failures to start one end.
    pub(super) fn started_again(&mut self, host: String, system: Option<String>) {
        let every = !host.starts_with("pool/");
        let failed =
            |f: &crate::records::StartFailure| f.host == host && (every || f.system == system);
        if self.line.doc.start_failures.iter().any(failed) {
            self.change(Change::StartedAgain { host, system });
        }
    }

    /// Say that `run`, held by this host, left `not_run` not run. It counts
    /// toward the runs in a row that did so, but for one that never began
    /// (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@639a26718cf8`).
    fn say_lost(&mut self, run: &RunRef, not_run: &[NotRun], counts: bool) {
        let lost = LostRun {
            host: self.turn.host.clone(),
            system: self.run(run).and_then(|r| r.system),
            not_run: not_run.to_vec(),
        };
        self.change(Change::RunLost {
            run: run.clone(),
            lost,
            counts,
        });
    }

    /// The end of `run`, which gave no report, so that each check in `none`
    /// was not run: it counts toward its runs in a row as this decision says
    /// already, with no outcome for them under the bound, and past it each
    /// read failed with why. Nothing of it is recorded under a key. The run
    /// was on `system`.
    fn unreported(
        &mut self,
        run: &RunRef,
        none: &[NotRun],
        system: Option<&str>,
        kept: Option<&Kept>,
    ) -> Ending {
        let now = self.turn.at.clone();
        let counted = self.line.owner_mut(&run.owner).map(|x| *x.not_run_runs);
        // Where the events are named, the lead reads what the runs in a row
        // come to once each of their ends has its place in the order.
        if self.named() || counted.is_some_and(|n| n < NOT_RUN_BOUND) {
            return Ending {
                ended: with_none(none, &now),
                failed: Vec::new(),
                output: kept.and_then(|k| k.output.clone()),
                read: None,
                page: None,
            };
        }
        let failed = read_failed(none, system);
        Ending {
            ended: failing(&failed, &now),
            failed,
            output: kept.and_then(|k| k.output.clone()),
            read: None,
            page: None,
        }
    }

    /// What the checks `not_run` of `run` come to, held by `host`, on
    /// `system`. Where the run judged none, it is one more run in a row that
    /// left a check with no outcome; under the bound nobody is blamed, and
    /// its follow-up runs them again
    /// (`a-check-the-run-did-not-judge-has-no-outcome`). At the bound, or
    /// `judged`, each is read failed, with why
    /// (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`). The
    /// run counts once the decision says that it is lost.
    pub(super) fn count(
        &mut self,
        run: &RunRef,
        not_run: &[NotRun],
        judged: bool,
        system: Option<&str>,
        host: &str,
    ) -> Counted {
        if !judged {
            let counted = self.line.owner_mut(&run.owner).map(|x| *x.not_run_runs + 1);
            if self.named() || counted.is_some_and(|n| n < NOT_RUN_BOUND) {
                return Counted::Lost(LostRun {
                    host: host.into(),
                    system: self.run(run).and_then(|r| r.system),
                    not_run: not_run.to_vec(),
                });
            }
        }
        Counted::Failed(read_failed(not_run, system))
    }

    /// A run that follows `last`, one of the runs of `owner`, of its system
    /// and with `checks` alone; with no replay where one was `unproven`, or
    /// where that run had none. Why that run had no outcome goes with it.
    pub(super) fn follow_up(
        &mut self,
        owner: &str,
        last: usize,
        checks: Vec<String>,
        unproven: bool,
    ) {
        let run = RunRef {
            owner: owner.into(),
            run: last,
        };
        let Some(before) = self.run(&run) else {
            return;
        };
        self.change(Change::RunOpened {
            owner: owner.into(),
            opened: Box::new(SystemRun {
                system: before.system,
                checks,
                state: RunState::Open,
                place: None,
                run: None,
                no_replay: unproven || before.no_replay,
                declined: BTreeMap::new(),
                lost: before.lost,
                opened: Some(self.turn.at.clone()),
                claim: None,
                running: None,
                ended: None,
                closed: None,
                follows: Some(last),
                no_executor: false,
                counted: false,
            }),
        });
    }
}

/// Each check of `not_run`, on `system`, read failed with why it was not run.
fn read_failed(not_run: &[NotRun], system: Option<&str>) -> Vec<FailedTask> {
    let failed = |n: &NotRun| FailedTask {
        task: n.task.clone(),
        hash: String::new(),
        log: None,
        flaky: None,
        system: system.map(str::to_string),
        not_run: Some(n.reason.clone()),
        failed_by: Vec::new(),
        failed_by_left_out: 0,
        unsigned: None,
        unsigned_pass: None,
        settings: Vec::new(),
    };
    not_run.iter().map(failed).collect()
}

/// What the checks that a run did not run come to.
pub(super) enum Counted {
    /// They have no outcome, and are run again.
    Lost(LostRun),
    /// They are read failed.
    Failed(Vec<FailedTask>),
}

/// Nothing of an ended run is left: its place was let go.
#[derive(Clone, Debug)]
pub struct Close {
    /// The run.
    pub run: RunRef,
    /// The place that it held.
    pub place: Option<String>,
}

pub(super) fn close(draft: &mut Draft, close: &Close) {
    let host = draft.turn.host.clone();
    let mine = |r: &SystemRun| r.holder().is_none_or(|h| h == host);
    let ended = draft
        .run(&close.run)
        .is_some_and(|r| r.state == RunState::Ended && r.place == close.place && mine(&r));
    if ended {
        draft.change(Change::RunClosed {
            run: close.run.clone(),
        });
    }
}

/// The verdict of a combination, once each of its runs has an end.
#[derive(Clone, Debug)]
pub struct Judge {
    /// The gate in force.
    pub gate: Gate,
    /// The combination's id.
    pub combination: String,
    /// A run that was given no check by name may have planned no task and
    /// passed: no gate names one, and the suite is no one command.
    pub may_plan_none: bool,
    /// What the settings check of its tree came to, where a run's end gives
    /// a refusal.
    pub tree: Option<Tree>,
}

pub(super) fn judge(draft: &mut Draft, judge: &Judge) -> Result<(), Refusal> {
    judge.gate.check(&draft.line)?;
    let rules = &judge.gate.rules;
    let Some(c) = draft.line.candidate(&judge.combination).cloned() else {
        return Ok(());
    };
    if c.runs.is_empty() || !c.state.under_test() {
        return Ok(());
    }
    draft.ordered(&[&c.id])?;
    let may_plan_none = judge.may_plan_none && gate_of(&c, rules).require.is_empty();
    let read = read_runs(&c.runs, may_plan_none);
    if let Some(tree) = &judge.tree {
        draft.held_by(&c.id, tree);
    }
    let of_tree = judge.tree.as_ref().and_then(Tree::failed);
    let mut failed: Vec<FailedTask> = of_tree.into_iter().collect();
    let mut bounded = false;
    if !draft.named() && !read.failed && !read.timed_out {
        let named = count_empty_ends(draft, &RunOwner::from(&c), &read, rules);
        bounded = !named.is_empty();
        failed.extend(named);
    }
    // Three runs in a row that left a check with no result end the retries.
    if draft.named() && !read.failed && !read.timed_out {
        let last = read.follow.iter().map(|(n, ..)| *n);
        let last: Vec<usize> = last
            .filter(|n| in_a_row(&c.runs, *n) >= NOT_RUN_BOUND)
            .collect();
        failed.extend(last.iter().flat_map(|n| no_result(&c.runs[*n])));
        bounded = !last.is_empty();
    }
    let held_on_a_key = draft
        .line
        .doc
        .key_held
        .as_ref()
        .is_some_and(|h| c.submissions.iter().all(|id| h.ids.contains(id)));
    let result = if matches!(judge.tree, Some(Tree::Held { .. })) {
        // Formed again once the branch gives or drops what it waits on.
        CandidateState::NotPassed
    } else if held_on_a_key && read.failed && !failed_on_its_files(&c) {
        // A key that is not borne out is no failure of the files. It is formed
        // again once the hold ends.
        CandidateState::NotPassed
    } else if read.failed || bounded {
        CandidateState::Failed
    } else if read.timed_out {
        CandidateState::TimedOut
    } else if read.untaken || (read.waiting && held_on_a_key) {
        // Nobody is blamed for a run that no live executor may take, nor for
        // a hold on a key
        // (`a-key-the-tree-does-not-bear-out-holds-the-branch`).
        CandidateState::NotPassed
    } else if read.waiting {
        for (last, checks, unproven) in read.follow {
            draft.follow_up(&c.id, last, checks, unproven);
        }
        return Ok(());
    } else {
        CandidateState::Passed
    };
    let window = draft.line.window(rules.parallel);
    let widens = result == CandidateState::Passed && c.on == judge.gate.at;
    draft.change(Change::Judged(Box::new(Judged {
        combination: c.id,
        result,
        failed,
        window: match widens {
            true => (window + 1).min(rules.parallel),
            false => window,
        },
        no_host: false,
    })));
    Ok(())
}

/// Each check that the end of `run` left with no result, read failed with
/// why.
pub(crate) fn no_result(run: &SystemRun) -> Vec<FailedTask> {
    let ended = run.ended.iter().flat_map(|e| &e.outcomes);
    let none = ended.filter_map(|(task, outcome)| match outcome {
        CheckOutcome::None { why } => Some(NotRun {
            task: task.clone(),
            reason: why.clone(),
            key: None,
            file: None,
        }),
        CheckOutcome::Unproven => Some(NotRun {
            task: task.clone(),
            reason: "no counted pass bears its replay out".into(),
            key: None,
            file: None,
        }),
        _ => None,
    });
    read_failed(&none.collect::<Vec<_>>(), run.system.as_deref())
}

/// Each run that `read` follows up for an end with no outcome at all,
/// counted once toward the runs in a row
/// (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@639a26718cf8`):
/// its checks read failed with why, where the bound is reached.
fn count_empty_ends(
    draft: &mut Draft,
    c: &RunOwner,
    read: &RunsRead,
    rules: &Rules,
) -> Vec<FailedTask> {
    let mut failed = Vec::new();
    for (n, ..) in &read.follow {
        let r = &c.runs[*n];
        if !r.ended.as_ref().is_some_and(empty) {
            continue;
        }
        let run = RunRef {
            owner: c.id.clone(),
            run: *n,
        };
        let none = lost(&given_checks(c, r, rules), NO_END);
        let host = r.holder().unwrap_or(&draft.turn.host).to_string();
        match draft.count(&run, &none, false, r.system.as_deref(), &host) {
            Counted::Lost(lost) => draft.change(Change::RunLost {
                run,
                lost,
                counts: true,
            }),
            Counted::Failed(named) => {
                let lost = LostRun {
                    host,
                    system: r.system.clone(),
                    not_run: none,
                };
                draft.change(Change::RunLost {
                    run,
                    lost,
                    counts: true,
                });
                failed.extend(named);
            }
        }
    }
    failed
}

/// A run after each one of an ask that ended with checks left with no
/// result, with those alone.
pub(super) fn follow_asked(draft: &mut Draft) {
    let mut follow = Vec::new();
    for a in &draft.line.doc.asked {
        for chain in chains(&a.runs) {
            let left = a.left(&chain);
            let Some(&last) = chain.last() else {
                continue;
            };
            if !a.runs[last].state.done() || left.is_empty() {
                continue;
            }
            let unproven = a.runs[last]
                .ended
                .as_ref()
                .is_some_and(|e| e.outcomes.values().any(|o| *o == CheckOutcome::Unproven));
            follow.push((a.id.clone(), last, left, unproven));
        }
    }
    for (owner, last, left, unproven) in follow {
        draft.follow_up(&owner, last, left, unproven);
    }
}

/// The open runs of `owner` that nobody has taken, by their place among its
/// runs.
pub fn unclaimed(owner: &RunOwner) -> BTreeSet<usize> {
    let open = |r: &SystemRun| r.state == RunState::Open && r.claim.is_none();
    (0..owner.runs.len())
        .filter(|n| open(&owner.runs[*n]))
        .collect()
}
