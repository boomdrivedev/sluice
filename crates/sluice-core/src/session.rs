//! Session runs: a run a session asks for in its own place, held to its
//! branch's policy as a candidate's run is, and recorded under its keys only
//! when its place holds exactly its head
//! (`a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`).
//! The policy is read from the branch's current revision, never from the
//! session's place (`a-branchs-gate-is-read-from-its-current-revision`).

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use sluice_seams::{
    GoneRelease, Guard, LastResult, Limits, Outcome, Part, Place, ReleasePolicy, Rev, RunHandle,
    RunOutcome, RunReport, RunRequest, Session, SessionPlace, SessionRunKind, Source, TaskProgress,
    TaskState,
};

use crate::machine::log::results;
use crate::policy::{CheckPlace, Policy, Rules};
use crate::records::{ResultLine, UnprovenKey};
use crate::release::Releasing;
use crate::verdict::same_limits;
use crate::Sluice;

/// What a session run is held to: the branch's revision and the policy
/// and gate read from it, and the system this host is under that policy.
#[derive(Clone, Debug)]
pub struct SessionPlan {
    pub branch: String,
    pub base: Rev,
    pub policy: Policy,
    pub rules: Rules,
    /// The policy's name for this host's system, the one each result of a
    /// worktree's run here names ([`Sluice::record_session`]); `None` where
    /// the policy names none for it.
    pub home: Option<String>,
    /// The signer this host signs as, by which `[runs_on]` says which
    /// checks may run here; `None` for a host that signs nothing.
    pub signer: Option<String>,
}

/// Where a required check a worktree's run leaves out runs instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Elsewhere {
    /// The places `[runs_on]` lets it run in, none of them this host.
    Places(Vec<CheckPlace>),
    /// The systems the gate requires it on, none of them this host's.
    Systems(Vec<String>),
}

/// What a session run runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionWork {
    /// The branch's required checks the worktree's own changes affect,
    /// with what depends on them: those since `since`, where its head left
    /// the branch, and the paths in `beyond`, what it holds beyond its
    /// head; every required check where `since` is `None`, a head that
    /// shares no history with the branch.
    Checks {
        since: Option<Rev>,
        beyond: Vec<String>,
    },
    /// A command, in place of the runner's checks.
    Command(String),
    /// These checks again, each run with no replay and nothing read beyond
    /// the worktree's head: the replays of the run before it that no pass
    /// the gate counts proved
    /// (`a-replay-counts-only-through-a-trusted-pass-for-its-key`).
    Again(Vec<String>),
}

impl SessionPlan {
    /// The gate's required checks a worktree's run on this host holds: those
    /// `[runs_on]` lets run on it by the signer it signs as, the gate's
    /// checks that a worktree here passes
    /// (`a-branchs-gate-is-its-policys@c9ed6f99ab85`,
    /// `a-policy-lists-where-a-check-may-run@840893b4924b`). Its run is of
    /// the host's system, which the host's signer claims where the branch
    /// trusts it, or the run is refused ([`Sluice::session_uncounted`]), so
    /// each is one the gate requires on any system or on the host's own: a
    /// run of any other gives a result that no gate counts
    /// (`a-pass-on-one-system-never-stands-for-another`).
    pub fn held(&self) -> Vec<String> {
        self.rules
            .require
            .iter()
            .filter(|c| self.elsewhere(c).is_none())
            .cloned()
            .collect()
    }

    /// The gate's required checks a worktree's run on this host leaves out,
    /// each with where it runs instead; the queue runs them there.
    pub fn left_out(&self) -> Vec<(String, Elsewhere)> {
        self.rules
            .require
            .iter()
            .filter_map(|c| self.elsewhere(c).map(|e| (c.clone(), e)))
            .collect()
    }

    /// Where `check` runs instead of in a worktree's run on this host, by
    /// `[runs_on]` first; `None` where the run holds it.
    fn elsewhere(&self, check: &str) -> Option<Elsewhere> {
        let here = |c: &str| {
            self.rules
                .may_run_on(&[c.to_string()], self.signer.as_deref())
        };
        if !here(check) {
            let places = self.rules.places_of(check).unwrap_or_default();
            return Some(Elsewhere::Places(places.into_iter().collect()));
        }
        (!self.rules.asks_of(check, self.home.as_deref()))
            .then(|| Elsewhere::Systems(self.rules.systems_of(check).to_vec()))
    }

    /// What a session run of `work` declares of its cost, as its checks are
    /// costed in the policy at the branch's revision: the gate's checks it
    /// holds, or the checks run again, as the run holds them; a command one
    /// check with no declared cost, which takes the host's even share
    /// (`each-run-gets-the-cores-of-its-cost@8dc90c05b3bb`).
    pub fn cost_of(&self, work: &SessionWork) -> sluice_seams::DeclaredCost {
        match work {
            SessionWork::Checks { .. } => self.rules.cost_of(&self.held()),
            SessionWork::Again(checks) => self.rules.cost_of(checks),
            SessionWork::Command(_) => sluice_seams::DeclaredCost::EVEN_SHARE,
        }
    }
}

impl SessionWork {
    /// The checks the worktree `session` holds affect since `since`, its
    /// head's merge base with the branch ([`Sluice::session_since`]).
    pub fn checks(since: Option<Rev>, session: &Session) -> SessionWork {
        SessionWork::Checks {
            since,
            beyond: beyond(&session.dirty),
        }
    }

    pub fn command(&self) -> Option<&str> {
        match self {
            SessionWork::Command(c) => Some(c),
            SessionWork::Checks { .. } | SessionWork::Again(_) => None,
        }
    }
}

/// A path of what a worktree holds beyond its head, an entry of
/// [`Session::dirty`], without the status `git status --porcelain` puts
/// before it: `new <- old` for a rename or a copy.
pub fn path_of(line: &str) -> &str {
    let b = line.as_bytes();
    if b.len() > 3 && b[2] == b' ' && b[..2].iter().all(|c| b" MTADRCU?!".contains(c)) {
        &line[3..]
    } else {
        line
    }
}

/// What the worktree holds beyond its head, handed to its run: each path
/// `dirty` names, as [`path_of`] reads it, both paths of a rename or
/// a copy.
fn beyond(dirty: &[String]) -> Vec<String> {
    let mut paths = Vec::new();
    for line in dirty {
        let path = path_of(line);
        let moved = line.len() > 3 && line.as_bytes()[..2].iter().any(|c| b"RC".contains(c));
        match path.split_once(" <- ").filter(|_| moved) {
            Some((new, old)) => paths.extend([new.to_string(), old.to_string()]),
            None => paths.push(path.to_string()),
        }
    }
    paths
}

/// A session run under way: its place and its run.
#[derive(Clone, Debug)]
pub struct SessionStart {
    pub place: Place,
    pub run: RunHandle,
}

/// What a finished session run left in the records.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Recorded {
    /// This many results, under their keys.
    Written(usize),
    /// Nothing: the worktree held more than its head.
    NotClean,
    /// Nothing: the worktree's head or files changed while the run ran,
    /// so what ran is not known to be its head
    /// (`a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`):
    /// the head it moved to, when it moved, and the paths it holds beyond
    /// its head; neither when the worktree is gone.
    Changed {
        moved_to: Option<Rev>,
        paths: Vec<String>,
    },
    /// Nothing: a command, or a run that hit its time limit.
    Nothing,
    /// Not all of them, for these words: the store could not be read or
    /// refused an event, or nothing could be signed. What the checks found
    /// stands all the same.
    Refused {
        /// How many stand, written before the one that could not be.
        kept: usize,
        why: String,
    },
}

/// A finished session run: what it recorded, the report as it was read,
/// and why its result could not be kept on its place, when it could not.
/// Keeping it decides nothing, so a failure to keep it changes nothing
/// else of the run (`a-sessions-place-keeps-its-last-runs-result`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finished {
    pub recorded: Recorded,
    /// The run's report, its checks left with no outcome where what the
    /// run asked of the host had gone after it: what the session is told.
    pub report: RunReport,
    pub unkept: Option<String>,
    /// The checks the run replayed whose key holds no pass the branch's
    /// gate counts, each with why, for `sluice exec` to run again
    /// (`a-replay-counts-only-through-a-trusted-pass-for-its-key`). Empty
    /// for a command.
    pub unproven: Vec<UnprovenKey>,
    /// The checks the run's fails passed over, each failed with quarantined
    /// tests alone, read as the gate reads them, with those tests: told as
    /// passed, their results recorded as they failed
    /// (`a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quarantined: Vec<crate::verdict::QuarantinedCheck>,
    /// Why the list of quarantined tests could not be read, where it could
    /// not and the run failed: each failure counted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quarantine_unread: Option<String>,
    /// The reports, as they ended, whose results are not recorded yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unrecorded: Vec<RunReport>,
}

/// A session's place freed because its worktree no longer exists, as the
/// round or run that freed it reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Abandoned {
    pub worktree: String,
    pub branch: String,
    /// Freed; `false` when freeing failed, and `error` says how.
    pub freed: bool,
    /// The release its runs stored was run, once.
    pub ran: bool,
    /// That release failed, and how; it was freed all the same.
    pub failed: Option<String>,
    pub error: Option<String>,
}

/// A trusted signer this host signs as that may not claim this host's
/// system, so the branch's gate would count none of a session run's passes
/// ([`Sluice::session_uncounted`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Uncounted {
    /// The signer this host signs as.
    pub signer: String,
    /// The systems the branch's policy lets it claim; empty for
    /// `systems = []`.
    pub systems: Vec<String>,
    /// This host's system, by the policy's name; `None` where the policy
    /// names none for it.
    pub home: Option<String>,
}

/// Why a session run cannot be held to a branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionRefusal {
    NoBranch,
    /// The branch's revision names no policy for it.
    NotManaged,
}

impl Sluice<'_> {
    /// The branch's revision, and the policy and gate read from it, never
    /// from the session's place
    /// (`a-branchs-gate-is-read-from-its-current-revision@69972742d595`):
    /// a branch on a remote as this host last fetched it, with nothing
    /// fetched, since a session's run is a read
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
    /// item 2).
    pub fn session_plan(&self, branch: &str) -> Result<Result<SessionPlan, SessionRefusal>> {
        let Some(base) = self.seams.branch.held(branch)? else {
            return Ok(Err(SessionRefusal::NoBranch));
        };
        self.session_plan_at(branch, base)
    }

    /// [`Sluice::session_plan`] as it read the branch at `base`: the
    /// policy and gate read from that revision, whatever the branch holds
    /// now, so a run taken over from another host process is held to the
    /// plan it started under.
    pub fn session_plan_at(
        &self,
        branch: &str,
        base: Rev,
    ) -> Result<Result<SessionPlan, SessionRefusal>> {
        let Some(policy) = self.policy_at(&base)? else {
            return Ok(Err(SessionRefusal::NotManaged));
        };
        let Some(rules) = policy.rules_for(branch)?.cloned() else {
            return Ok(Err(SessionRefusal::NotManaged));
        };
        let home = self.home_in(&policy)?;
        Ok(Ok(SessionPlan {
            branch: branch.into(),
            base,
            policy,
            rules,
            home,
            signer: self.peer.signer.clone(),
        }))
    }

    /// What the session's head would meet were it submitted now, on the
    /// branch's revision the plan read, from the submissions and
    /// combinations as this host last fetched them, with nothing fetched
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
    /// item 2): a submission whose head this host lacks is left out.
    /// A session's run is told it before it runs; it refuses nothing and is
    /// never recorded or read as a verdict
    /// (`a-forecast-forms-what-a-submit-would-and-changes-nothing`). `None`
    /// for a place on no branch, which cannot submit.
    pub fn session_forecast(
        &self,
        plan: &SessionPlan,
        session: &Session,
    ) -> Result<Option<crate::Forecasted>> {
        if session.detached {
            return Ok(None);
        }
        Ok(Some(self.forecast_onto(
            &session.head,
            &session.from.worktree,
            &plan.branch,
            plan.base.clone(),
            &[],
            false,
        )?))
    }

    /// What this host lacks of what every run asks of it, the hold that keeps
    /// its credentials from a run, looked at before a session's run of the
    /// branch's tests or of a command, which it refuses while it lacks it
    /// (`a-check-never-reaches-a-credential-of-its-host@5f51beec0f93`).
    pub fn session_unheld(&self) -> Result<Option<String>> {
        self.seams.tests.unmet(&Limits::default())
    }

    /// What this host lacks of what the branch's runs ask of it, a
    /// container engine that answers, looked at before a session run of the
    /// branch's tests, which it refuses while it lacks one
    /// (`a-run-that-needs-an-engine-goes-only-to-a-host-with-one`); `None`
    /// for a branch whose runs ask for no engine, which is never looked
    /// for. A limit its executor cannot hold is refused by the run's start,
    /// as before. A command's run asks nothing of it and is never refused
    /// for it.
    pub fn session_unmet(&self, plan: &SessionPlan) -> Result<Option<String>> {
        if !plan.policy.limits.docker {
            return Ok(None);
        }
        let engine = Limits {
            docker: true,
            ..Limits::default()
        };
        self.seams.tests.unmet(&engine)
    }

    /// Why the branch's gate would count none of a session run's passes for
    /// this host's system, looked at before a session run of the branch's
    /// checks, which it refuses where it gives one
    /// (`a-host-where-agents-run-checks-signs-for-its-own-system@17a997c1608a`):
    /// on a branch whose records are on its remote, this host signs as a
    /// signer the branch trusts, and that signer may not claim the system
    /// [`Sluice::record_session`] would write on each result, read as the
    /// gate reads it ([`Rules::may_claim`]). `None` where those passes
    /// would count.
    ///
    /// A signer the branch does not trust is never looked at: its passes
    /// count for nothing on every system, and that is often meant, a host
    /// whose agents' passes land work on other branches alone. A host with
    /// no signer, or a branch whose records are this host's own, has no
    /// signer's systems to read.
    pub fn session_uncounted(&self, plan: &SessionPlan) -> Result<Option<Uncounted>> {
        if !plan.rules.signed {
            return Ok(None);
        }
        let Some(signer) = self.peer.signer.as_deref() else {
            return Ok(None);
        };
        let Some((_, systems)) = plan.rules.claims.get(signer) else {
            return Ok(None);
        };
        let home = self.home_system(&plan.base)?;
        if plan.rules.may_claim(signer, home.as_deref()) {
            return Ok(None);
        }
        Ok(Some(Uncounted {
            signer: signer.to_string(),
            systems: systems.clone().unwrap_or_default(),
            home,
        }))
    }

    /// Where the session's head left the branch, the merge base of its
    /// head and the branch's revision the plan read, from which a run of
    /// its checks reads its own changes; `None` where the two share no
    /// commit, so every required check runs.
    pub fn session_since(&self, plan: &SessionPlan, session: &Session) -> Result<Option<Rev>> {
        self.seams.branch.merge_base(&session.head, &plan.base)
    }

    /// What a session run of `session` runs: `command`, or the checks its
    /// own changes affect since [`Sluice::session_since`].
    pub fn session_work(
        &self,
        plan: &SessionPlan,
        session: &Session,
        command: Option<&str>,
    ) -> Result<SessionWork> {
        Ok(match command {
            Some(c) => SessionWork::Command(c.to_string()),
            None => SessionWork::checks(self.session_since(plan, session)?, session),
        })
    }

    /// A session run of `work` on `head` in `place`, under the branch's
    /// executor, limits and time limit. A run of the checks may be answered
    /// from the runner's cache, as a combination's is: a replay is never
    /// recorded as a run (`an-outcome-is-observed-and-a-replay-says-it-is-one`),
    /// and counts only through a pass the gate counts for its key
    /// (`a-replay-counts-only-through-a-trusted-pass-for-its-key`). A command
    /// runs in place of the runner's checks, in a worktree equipped by the
    /// runner the branch's policy names.
    pub fn session_request(
        plan: &SessionPlan,
        place: Place,
        head: &Rev,
        work: &SessionWork,
    ) -> RunRequest {
        let mut tests = plan.policy.tests.clone();
        let (required, since, beyond) = match work {
            SessionWork::Checks { since, beyond } => (plan.held(), since.clone(), beyond.clone()),
            SessionWork::Command(_) => {
                // A not-run exit says a check could not run here; a
                // command's exit is its own, so none of its exits is read so.
                tests.remove("not_run");
                (Vec::new(), Some(plan.base.clone()), Vec::new())
            }
            SessionWork::Again(checks) => (checks.clone(), None, Vec::new()),
        };
        RunRequest {
            place,
            revision: head.clone(),
            required,
            since,
            always: Vec::new(),
            beyond,
            limit: plan.rules.timeout,
            limits: plan.policy.limits.clone(),
            tests,
            command: work.command().map(str::to_string),
            replay: matches!(work, SessionWork::Checks { .. }),
            listing: None,
            system: None,
            signed: false,
        }
    }

    /// Adopt the session's worktree and start its run of `work` there, in
    /// `part`, the room in the host's bound its caller holds for it.
    pub fn start_session(
        &self,
        plan: &SessionPlan,
        worktree: &str,
        head: &Rev,
        work: &SessionWork,
        part: Part,
    ) -> Result<SessionStart> {
        let place = self.seams.checkout.adopt(
            worktree,
            &plan.branch,
            &plan.policy.checkout,
            &self.now(),
        )?;
        let request = Sluice::session_request(plan, place.clone(), head, work);
        let run = self.seams.tests.start(&request, part)?;
        Ok(SessionStart { place, run })
    }

    /// What a finished session run records: the observed results of a run
    /// of the checks in a worktree that holds exactly its head from the
    /// run's start to its end, and nothing of a command, of a run that hit
    /// its time limit, or of a worktree holding more or moved while it ran
    /// (`a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`).
    /// The result names the head the run started on.
    ///
    /// The run saves nothing of its place: what its tools built is shared
    /// through the host's caches, which its runs are given.
    ///
    /// Every finished run, recorded or not, leaves how it ended on its
    /// place, and says that it is recorded once its results are, so a reader
    /// that finds it recorded finds the results. It decides nothing
    /// (`a-sessions-place-keeps-its-last-runs-result`), so a failure to keep
    /// it is given back, never raised.
    ///
    /// A run of the checks is read with what became of the host during it,
    /// a switch of its system or an engine gone, as a combination's is; a
    /// command's exit is its own, and never is.
    pub fn finish_session(
        &self,
        plan: &SessionPlan,
        session: &Session,
        started: &SessionStart,
        command: bool,
        report: &RunReport,
    ) -> Result<Finished> {
        let finished = self.read_session(plan, session, started, command, report)?;
        Ok(self.record_ended(plan, session, &started.place.name, finished))
    }

    /// [`Sluice::finish_session`] but for its results, which
    /// [`Sluice::record_ended`] records once the session was told of them.
    pub fn read_session(
        &self,
        plan: &SessionPlan,
        session: &Session,
        started: &SessionStart,
        command: bool,
        report: &RunReport,
    ) -> Result<Finished> {
        self.read_session_run(plan, session, started, command, report, None)
    }

    /// A run again of `first`'s unproven replays, read as
    /// [`Sluice::read_session`] reads a run, its results its own; what the
    /// session is told and left on its place is the two runs joined, this
    /// run's checks in place of the replays they ran.
    pub fn read_run_again(
        &self,
        plan: &SessionPlan,
        session: &Session,
        started: &SessionStart,
        report: &RunReport,
        first: &Finished,
    ) -> Result<Finished> {
        self.read_session_run(plan, session, started, false, report, Some(first))
    }

    fn read_session_run(
        &self,
        plan: &SessionPlan,
        session: &Session,
        started: &SessionStart,
        command: bool,
        report: &RunReport,
        first: Option<&Finished>,
    ) -> Result<Finished> {
        let report = &match command {
            true => report.clone(),
            false => self.after_run(&started.run, &plan.policy.limits, report.clone())?,
        };
        let recorded = self.may_record(session, started, command, report);
        let to_record = matches!(recorded, Recorded::Written(_)).then(|| report.clone());
        let (report, unproven) = &match command {
            true => (report.clone(), Vec::new()),
            false => self.read_replays(plan, &session.head, report.clone()),
        };
        // The list, read as the round reads it, so `sluice exec` and the
        // gate agree; a command's exit is its own.
        let (report, mut quarantined, mut quarantine_unread) = match command {
            true => (report.clone(), Vec::new(), None),
            false => self.read_quarantine(plan, report.clone()),
        };
        let report = &report;
        if let Some(f) = first {
            let mut all = f.quarantined.clone();
            all.extend(quarantined);
            quarantined = all;
            quarantine_unread = quarantine_unread.or_else(|| f.quarantine_unread.clone());
        }
        let (report, recorded) = &match first {
            None => (report.clone(), recorded),
            Some(f) => (
                joined(&f.report, report),
                joined_recorded(&f.recorded, &recorded),
            ),
        };
        let recorded = recorded.clone();
        let mut unrecorded = first.map_or_else(Vec::new, |f| f.unrecorded.clone());
        unrecorded.extend(to_record);
        let mut finished = Finished {
            recorded,
            report: report.clone(),
            unkept: None,
            unproven: unproven.clone(),
            quarantined,
            quarantine_unread,
            unrecorded,
        };
        let place = &started.place.name;
        finished.unkept = self.leave_finished(plan, session, place, command, &finished);
        Ok(finished)
    }

    /// Records what `finished` still has to, and says so on `place`, where
    /// how it ended is left already. Where the store's cloud is away this
    /// waits for it, so what the checks found is told first.
    pub fn record_ended(
        &self,
        plan: &SessionPlan,
        session: &Session,
        place: &str,
        mut finished: Finished,
    ) -> Finished {
        if self.record_rest(plan, &session.head, &mut finished) {
            self.leave_recorded(plan, session, place, &mut finished);
        }
        finished
    }

    /// Says on `place` that the results of `finished` are recorded, where
    /// all are.
    pub fn leave_recorded(
        &self,
        plan: &SessionPlan,
        session: &Session,
        place: &str,
        finished: &mut Finished,
    ) {
        if matches!(finished.recorded, Recorded::Written(_)) {
            finished.unkept = self.leave_finished(plan, session, place, false, finished);
        }
    }

    /// Records the results that `finished` still has to, and leaves its place
    /// as it is: what a run is owed whose run again never finished. False
    /// where there are none.
    pub fn record_rest(&self, plan: &SessionPlan, head: &Rev, finished: &mut Finished) -> bool {
        let reports = std::mem::take(&mut finished.unrecorded);
        for report in &reports {
            let now = self.record_session(plan, head, report);
            finished.recorded = joined_recorded(&finished.recorded, &now);
        }
        !reports.is_empty()
    }

    /// Leaves how `finished` ended on `place`, and says why where it cannot.
    fn leave_finished(
        &self,
        plan: &SessionPlan,
        session: &Session,
        place: &str,
        command: bool,
        finished: &Finished,
    ) -> Option<String> {
        let report = &finished.report;
        let outcome = if report.timed_out {
            RunOutcome::TimedOut
        } else if passed(report) {
            RunOutcome::Pass
        } else if report.failed() {
            RunOutcome::Fail
        } else {
            RunOutcome::NotRun
        };
        let written =
            finished.unrecorded.is_empty() && matches!(finished.recorded, Recorded::Written(_));
        // What the run is worth when its head is submitted: its passes,
        // recorded, under an executor the gate trusts, read as a ran result
        // is read, with the gate read from the branch's current revision. A
        // submission runs a test never cached again, so a run whose passes
        // are all of such tests is reused in nothing.
        let worth = (!command).then(|| Worth {
            tasks: ended_tasks(report),
            reused: written
                && passed(report)
                && plan
                    .rules
                    .trusts_run(&report.executor.kind, report.executor.confined)
                && report
                    .tasks
                    .iter()
                    .any(|t| t.outcome == Outcome::Pass && !report.never_cached.contains(&t.task)),
        });
        self.leave_result(place, &session.head, command, outcome, written, worth)
            .err()
            .map(|e| format!("{e:#}"))
    }

    /// A session run's own fails read against the repository's list as the
    /// round reads a combination's, on a branch whose policy has a
    /// `[quarantine]` table: a ran fail whose report names a failed test at
    /// least, each quarantined for its task, is told as a pass, and named
    /// with those tests; every other fail stands. Where the list cannot be
    /// read and the run failed, each failure counts, and why is given.
    /// Nothing of it is recorded: the run's results were recorded as they
    /// ended.
    fn read_quarantine(
        &self,
        plan: &SessionPlan,
        mut report: RunReport,
    ) -> (
        RunReport,
        Vec<crate::verdict::QuarantinedCheck>,
        Option<String>,
    ) {
        let list = self.quarantine_list(&plan.rules);
        let mut quarantined = Vec::new();
        for t in report
            .tasks
            .iter_mut()
            .chain(report.dependencies.iter_mut())
        {
            if t.outcome != Outcome::Fail || !matches!(t.source, Source::Ran { .. }) {
                continue;
            }
            let tests = t.tests.as_ref().map(crate::records::RecordedTests::of);
            if let Some(by) = list.excuses(&t.task, tests.as_ref()) {
                t.outcome = Outcome::Pass;
                quarantined.push(crate::verdict::QuarantinedCheck {
                    task: t.task.clone(),
                    tests: by,
                });
            }
        }
        let unread = match list {
            crate::verdict::List::Unread(why) if report.failed() => Some(why),
            _ => None,
        };
        (report, quarantined, unread)
    }

    /// A worktree's replays read as a combination's, through
    /// [`crate::verdict::read`] against the branch's results for the keys
    /// the run replayed, under its rules, on its `head`, the one commit a
    /// test never cached is read on, and on the host's own system, with
    /// nothing given to prove. A replay no counted pass proves is returned
    /// with why (`a-replay-counts-only-through-a-trusted-pass-for-its-key`);
    /// a proven one whose key holds a counted fail too reads as `flaky`
    /// says, a fail in the report where it reads failed
    /// (`a-flaky-key-reads-as-the-policy-says-whatever-came-first`). Where the
    /// store cannot say what it holds, nothing proves any of them. Nothing of
    /// the reading is recorded or decides anything.
    fn read_replays(
        &self,
        plan: &SessionPlan,
        head: &Rev,
        mut report: RunReport,
    ) -> (RunReport, Vec<UnprovenKey>) {
        let replayed = |t: &sluice_seams::TaskResult| matches!(t.source, Source::Replayed { .. });
        let ask = report
            .tasks
            .iter()
            .chain(&report.dependencies)
            .filter(|t| replayed(t))
            .fold(sluice_seams::ResultAsk::default(), |ask, t| {
                ask.key(&t.task, &t.hash)
            });
        if ask == sluice_seams::ResultAsk::default() {
            return (report, Vec::new());
        }
        let held = self.results_for(&plan.branch, &ask);
        let held = held.and_then(|held| Ok((held, self.home_system(&plan.base)?)));
        let (results, home) = held.unwrap_or_else(|e| {
            tracing::warn!(
                sluice.branch = %plan.branch,
                "nothing proves a replay, since the results could not be read: {e:#}"
            );
            (Vec::new(), None)
        });
        let v = crate::verdict::read(
            &report,
            head,
            &results,
            &plan.rules,
            home.as_deref(),
            home.as_deref(),
            None,
            &[],
            &plan.held(),
            &crate::verdict::List::Off,
            // A run in a worktree pushes nothing, so an older pass proves its
            // replay as for any check.
            crate::verdict::Files::NONE,
        );
        for t in report
            .tasks
            .iter_mut()
            .chain(report.dependencies.iter_mut())
        {
            if replayed(t)
                && v.failed
                    .iter()
                    .any(|f| f.task == t.task && f.hash == t.hash)
            {
                t.outcome = Outcome::Fail;
            }
        }
        (report, v.unproven)
    }

    /// A session run that ended with no report, lost or stopped, leaves
    /// that on its place; it recorded nothing. An error says only that it
    /// could not be kept, which changes nothing else of the run.
    pub fn session_ended(
        &self,
        place: &str,
        head: &Rev,
        command: bool,
        outcome: RunOutcome,
    ) -> Result<()> {
        self.leave_result(place, head, command, outcome, false, None)
    }

    fn leave_result(
        &self,
        place: &str,
        head: &Rev,
        command: bool,
        outcome: RunOutcome,
        recorded: bool,
        worth: Option<Worth>,
    ) -> Result<()> {
        let (tasks, reused) = match worth {
            Some(w) => (w.tasks, Some(w.reused)),
            None => (Vec::new(), None),
        };
        let last = LastResult {
            at: self.now(),
            head: head.clone(),
            kind: if command {
                SessionRunKind::Command
            } else {
                SessionRunKind::Checks
            },
            outcome,
            recorded,
            tasks,
            reused,
        };
        self.seams.checkout.ran(place, &last)
    }

    /// Whether the results of a finished run may be recorded: none written
    /// yet where they may, and else why nothing is.
    fn may_record(
        &self,
        session: &Session,
        started: &SessionStart,
        command: bool,
        report: &RunReport,
    ) -> Recorded {
        if command || report.timed_out {
            return Recorded::Nothing;
        }
        if !session.dirty.is_empty() {
            return Recorded::NotClean;
        }
        let worktree = started.place.path.to_string_lossy();
        // The worktree must still hold exactly the head the run started on
        // (`a-session-run-is-recorded-only-when-its-worktree-holds-exactly-its-head`):
        // a commit or an edit while it ran, or a worktree gone, and what ran
        // is not known to be that head.
        match self.seams.driver.session(&worktree) {
            Ok(now) if now.head == session.head && now.dirty.is_empty() => {}
            Ok(now) => {
                return Recorded::Changed {
                    moved_to: (now.head != session.head).then_some(now.head),
                    paths: now.dirty,
                }
            }
            Err(_) => {
                return Recorded::Changed {
                    moved_to: None,
                    paths: Vec::new(),
                }
            }
        }
        Recorded::Written(0)
    }

    /// A clean session run's observed results, recorded under their keys as
    /// runs on `head`, a task a check was failed by as a check
    /// (`a-task-that-failed-a-check-fails-it-under-its-own-key`); a replay is
    /// never recorded as a run
    /// (`an-outcome-is-observed-and-a-replay-says-it-is-one`). Returns how
    /// many were written, or why not all could be: the checks ended before
    /// it, so nothing here takes their outcome away.
    pub fn record_session(&self, plan: &SessionPlan, head: &Rev, report: &RunReport) -> Recorded {
        let mut kept = 0;
        match self.record_results(plan, head, report, &mut kept) {
            Ok(()) => Recorded::Written(kept),
            Err(why) => Recorded::Refused {
                kept,
                why: format!("{why:#}"),
            },
        }
    }

    /// Writes the results of `report`, and counts in `kept` those that stand.
    fn record_results(
        &self,
        plan: &SessionPlan,
        head: &Rev,
        report: &RunReport,
        kept: &mut usize,
    ) -> Result<()> {
        let now = self.now();
        // Ask for the results of the keys this run observed alone, never
        // the whole log.
        let ask = report
            .tasks
            .iter()
            .chain(&report.dependencies)
            .filter(|t| matches!(t.source, Source::Ran { .. }))
            .fold(sluice_seams::ResultAsk::default(), |ask, t| {
                ask.key(&t.task, &t.hash)
            });
        let have = self.results_for(&plan.branch, &ask)?;
        // The system this host is under the plan's policy, read as the
        // gate's own run reads it, so a pass recorded here proves the
        // gate's replay of its key on this host
        // (`a-replay-counts-only-through-a-trusted-pass-for-its-key`); none
        // where the policy names no system for it.
        let system = self.home_system(&plan.base)?;
        let mut lines = Vec::new();
        for t in report.tasks.iter().chain(&report.dependencies) {
            if !matches!(t.source, Source::Ran { .. }) {
                continue;
            }
            let r = ResultLine::of(
                &now,
                t,
                &report.executor,
                &plan.branch,
                head,
                // An agent's own, with no name: no event says its folder.
                Some(""),
                system.as_deref(),
            );
            // The gate counts a result under its run's grant and limits alone.
            let held = |x: &ResultLine| match (&x.executor, &r.executor) {
                (Some(x), Some(r)) => same_limits(x, r),
                _ => false,
            };
            if !have.iter().any(|x| x.same_as(&r) && held(x)) {
                lines.push(r);
            }
        }
        // One event for each part of them that one holds, with its signature.
        // Each is a run of its own, which stands where a later one does not.
        for lines in results::agent_parts(&lines) {
            let mut signed = Vec::new();
            if plan.rules.signed {
                let bytes: Vec<u8> = lines.iter().flat_map(crate::records::to_line).collect();
                signed = self.seams.state.signed(&plan.branch, &bytes)?.runs;
            }
            let of = results::AgentRun {
                repository: &self.peer.repository,
                branch: &plan.branch,
                has_remote: self.seams.branch.remote(&plan.branch)?.is_some(),
                host: &self.peer.name,
                id: &crate::turns::new_id(&self.peer.name, &plan.branch),
                executor: &report.executor,
                never_cached: &report.never_cached,
            };
            let (events, brought) = results::agent_run(of, &lines, &signed);
            self.seams.state.note(events, brought)?;
            *kept += lines.len();
        }
        Ok(())
    }
}

/// `first`'s report with the checks `again` ran in place of the replays it
/// ran them for.
fn joined(first: &RunReport, again: &RunReport) -> RunReport {
    let ran = |t: &sluice_seams::TaskResult| {
        again
            .tasks
            .iter()
            .chain(&again.dependencies)
            .any(|a| a.task == t.task)
    };
    let mut report = first.clone();
    report.tasks.retain(|t| !ran(t));
    report.tasks.extend(again.tasks.iter().cloned());
    report.dependencies.retain(|t| !ran(t));
    report
        .dependencies
        .extend(again.dependencies.iter().cloned());
    report.failed_by.extend(again.failed_by.iter().cloned());
    report.missing.extend(again.missing.iter().cloned());
    report.not_run.extend(again.not_run.iter().cloned());
    report.kept_out.extend(again.kept_out.iter().cloned());
    for task in &again.never_cached {
        if !report.never_cached.contains(task) {
            report.never_cached.push(task.clone());
        }
    }
    report.timed_out |= again.timed_out;
    if report.refusals_unread.is_none() {
        report.refusals_unread = again.refusals_unread.clone();
    }
    if report.refused.is_none() {
        report.refused = again.refused.clone();
    }
    report
}

/// What two runs recorded, as one: their results written, counted
/// together, or why the one that wrote none did not.
fn joined_recorded(first: &Recorded, again: &Recorded) -> Recorded {
    match (first, again) {
        (Recorded::Written(a), Recorded::Written(b)) => Recorded::Written(a + b),
        (Recorded::Written(a), Recorded::Refused { kept: b, why })
        | (Recorded::Refused { kept: a, why }, Recorded::Refused { kept: b, .. }) => {
            Recorded::Refused {
                kept: a + b,
                why: why.clone(),
            }
        }
        (Recorded::Refused { kept, why }, Recorded::Written(b)) => Recorded::Refused {
            kept: kept + b,
            why: why.clone(),
        },
        (Recorded::Written(_), again) => again.clone(),
        (first, _) => first.clone(),
    }
}

/// What a finished run of the checks is worth when its head is submitted:
/// its tasks as they ended, and whether the gate takes them.
struct Worth {
    tasks: Vec<TaskProgress>,
    reused: bool,
}

/// Each task of a finished run as it ended: replayed, passed or failed.
fn ended_tasks(report: &RunReport) -> Vec<TaskProgress> {
    report
        .tasks
        .iter()
        .map(|t| TaskProgress {
            target: t.task.clone(),
            state: match (&t.source, &t.outcome) {
                (_, Outcome::Fail) => TaskState::Failed,
                (Source::Replayed { .. }, Outcome::Pass) => TaskState::Replayed,
                (Source::Ran { .. }, Outcome::Pass) => TaskState::Passed,
            },
            started: None,
            ended: None,
            exit: None,
        })
        .collect()
}

/// Every check the run named reported and passed, within its time limit:
/// what `sluice exec` exits 0 on. A check failed by a task it depends on
/// is no pass (`a-task-that-failed-a-check-fails-it-under-its-own-key`).
fn passed(report: &RunReport) -> bool {
    !report.timed_out && report.not_run.is_empty() && !report.failed()
}

impl Sluice<'_> {
    /// Every session's place the repository holds, for `sluice status`
    /// to list.
    pub fn session_places(&self) -> Result<Vec<SessionPlace>> {
        self.seams.checkout.session_places()
    }

    /// What a session's place on `branch` is released under, read from the
    /// branch's current revision, a branch on a remote as this host last
    /// fetched it, with nothing fetched: a release is no act that fetches
    /// (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).
    /// An error when the branch cannot be read. A branch whose revision
    /// names no policy names no release command.
    pub fn release_policy(&self, branch: &str) -> Result<ReleasePolicy> {
        let rev = self
            .seams
            .branch
            .held(branch)?
            .ok_or_else(|| anyhow!("no branch {branch}"))?;
        Ok(match self.policy_at(&rev)? {
            Some(p) => ReleasePolicy {
                branch: branch.into(),
                tests: p.tests,
                limits: p.limits,
            },
            None => ReleasePolicy {
                branch: branch.into(),
                tests: Default::default(),
                limits: Default::default(),
            },
        })
    }

    /// Free the session's place of `worktree` at its session's or driver's
    /// accepting that its release failed: nothing run in its name, its runs
    /// ended and its scratch directory, ports and record let go, the
    /// worktree left as it is; logged `released` with what was accepted in
    /// its branch's records, under the branch's lock. `false` when sluice
    /// holds no place for it. `by` is who accepted it.
    pub fn accept_session(&self, worktree: &str, by: &str) -> Result<bool> {
        let Some(adopted) = self.seams.checkout.adopted(worktree)? else {
            return Ok(false);
        };
        let failed = self
            .seams
            .checkout
            .session_places()?
            .into_iter()
            .find(|p| p.name == adopted.name)
            .and_then(|p| p.release_failed)
            .map(|f| f.failed);
        let _lock = match adopted.branch.is_empty() {
            true => None,
            false => Some(self.seams.state.wait_lock(&adopted.branch)?),
        };
        self.seams.checkout.free(&adopted.name)?;
        let how = Releasing::Accepted(failed);
        self.say_released(
            &adopted.branch,
            &adopted.name,
            Some(worktree),
            how,
            Some(by),
        )?;
        Ok(true)
    }

    /// Release every session's place whose worktree no longer exists from
    /// what sluice holds for it: the release command its last run stored,
    /// run once in its scratch directory with its ports, no policy read and
    /// no toolchain entered; then free it whatever that did, its runs ended
    /// and its scratch directory, ports and record let go
    /// (`a-place-whose-working-copy-is-gone-is-released-once-and-freed`).
    /// Each is logged `gone` in its branch's records with how its release
    /// went, and never tried again. A place whose worktree exists is never
    /// released here, however old its last run.
    ///
    /// Each takes its branch's lock, never waiting for it: a place whose
    /// branch a round holds, or whose branch cannot be read, is left to the
    /// next round or run. One that cannot be freed is reported and the rest
    /// go on, and so is one freed whose `gone` line cannot be written: one
    /// broken place never stops the host's rounds.
    ///
    /// Then every scratch directory no place's record names is removed, the
    /// freed places' own already gone with them. A removal that fails is
    /// warned of, and what was freed is returned all the same; nothing of
    /// it is logged on a branch, since such a directory is no branch's.
    pub fn release_abandoned(&self) -> Result<Vec<Abandoned>> {
        let mut out = Vec::new();
        for p in self.seams.checkout.session_places()? {
            if !p.gone {
                continue;
            }
            let _lock = if p.branch.is_empty() {
                None
            } else {
                match self.release_lock(&p.branch, true) {
                    Some(l) => Some(l),
                    None => continue,
                }
            };
            let worktree = p.worktree.to_string_lossy().into_owned();
            let (gone, error) = match self.seams.checkout.release_gone(&p.name) {
                Ok(g) => (g, None),
                // Its session's own release goes on; a later pass looks again.
                Err(e) if sluice_seams::release_under_way(&e) => continue,
                Err(e) => {
                    tracing::warn!(
                        sluice.worktree = %worktree,
                        "freeing a removed worktree's place failed: {e:#}"
                    );
                    (GoneRelease::default(), Some(format!("{e:#}")))
                }
            };
            if error.is_none() {
                tracing::info!(
                    monotonic_counter.sluice.abandoned.released = 1u64,
                    sluice.repository = self.peer.repository.as_str(),
                    sluice.branch = %p.branch,
                );
                if !p.branch.is_empty() {
                    let how = Releasing::Gone {
                        ran: gone.ran,
                        failed: gone.failed.clone(),
                    };
                    let logged = self.say_released(&p.branch, &p.name, Some(&worktree), how, None);
                    // A `gone` line that cannot be written leaves the place
                    // freed all the same: the profile let it go.
                    if let Err(e) = logged {
                        tracing::warn!(
                            sluice.branch = %p.branch,
                            "logging {worktree}'s place freed on {} failed: {e:#}",
                            p.branch
                        );
                    }
                }
            }
            out.push(Abandoned {
                worktree,
                branch: p.branch,
                freed: error.is_none(),
                ran: gone.ran,
                failed: gone.failed,
                error,
            });
        }
        match self.seams.checkout.remove_unnamed_scratch() {
            Ok(removed) if !removed.is_empty() => tracing::info!(
                sluice.scratch.removed = removed.len(),
                "removed scratch no checkout names: {}",
                removed
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Ok(_) => {}
            Err(e) => tracing::warn!("removing scratch no checkout names failed: {e:#}"),
        }
        Ok(out)
    }

    /// `branch`'s lock for a pass that releases the places nobody can use,
    /// never waited for, its records read under it when `logged`, since the
    /// release is logged there. `None`, the place left for a later pass,
    /// when a round holds the lock, and when the lock or the records cannot
    /// be had, as a branch that cannot be read, warned with the branch and
    /// the words it was refused with.
    pub(crate) fn release_lock(&self, branch: &str, logged: bool) -> Option<Box<dyn Guard + '_>> {
        let held = self.seams.state.lock(branch).and_then(|lock| {
            if lock.is_some() && logged {
                self.read_line(branch)?;
            }
            Ok(lock)
        });
        match held {
            Ok(lock) => lock,
            Err(e) => {
                tracing::warn!(
                    sluice.branch = %branch,
                    "{branch} could not be read, so its place is left for a later pass: {e:#}"
                );
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, TimeZone, Utc};
    use sluice_fakes::Fakes;
    use sluice_seams::{Checkout, Outcome, Settings, Source};

    use crate::policy::POLICY_PATH;
    use crate::{Clock, Seams, Sluice};

    struct Noon;

    impl Clock for Noon {
        fn now(&self) -> DateTime<Utc> {
            Utc.with_ymd_and_hms(2026, 10, 27, 12, 0, 0).unwrap()
        }
    }

    /// `a-place-whose-working-copy-is-gone-is-released-once-and-freed`:
    /// scratch no record names is removed once the removed worktrees'
    /// places are freed, and a removal that fails leaves every one of them
    /// freed and returned.
    #[test]
    fn the_freed_are_returned_when_unnamed_scratch_cannot_be_removed() {
        let f = Fakes::new();
        let rev = f.world.init("main", &[("lib", "1")]);
        for w in ["/w/a", "/w/b"] {
            f.world.session(w, &format!("agent-{w}"), &rev);
            f.checkout
                .adopt(w, "main", &Settings::new(), "2026-10-27T09:00:00Z")
                .unwrap();
            f.world.remove_worktree(w);
        }
        f.world.unnamed_scratch_fails(Some("permission denied"));
        let seams = Seams {
            checkout: &f.checkout,
            tests: &f.tests,
            branch: &f.branch,
            driver: &f.driver,
            state: &f.state,
            deliveries: &f.deliveries,
            approvals: &f.approvals,
            quarantine: &sluice_seams::NoQuarantine,
        };
        let freed = Sluice::new(seams, &Noon).release_abandoned().unwrap();
        let freed: Vec<_> = freed
            .iter()
            .map(|a| (a.worktree.as_str(), a.freed, a.error.clone()))
            .collect();
        assert_eq!(freed, vec![("/w/a", true, None), ("/w/b", true, None)]);
        assert!(f.checkout.session_places().unwrap().is_empty());
        assert_eq!(
            f.world.unnamed_scratch_asks(),
            vec![0],
            "asked once, after both were freed"
        );
    }

    /// `a-place-whose-working-copy-is-gone-is-released-once-and-freed`: a
    /// round of a sluice that releases apart from its rounds leaves a
    /// removed worktree's place to that release, which frees it once.
    #[test]
    fn a_round_that_releases_apart_leaves_a_gone_place_to_the_release() {
        let f = Fakes::new();
        let policy = "[tests]\nrunner = \"fake\"\n\n[branches.main]\n\
                      require = [\"#gate\"]\ntimeout = \"20m\"\n";
        let rev = f.world.init("main", &[(POLICY_PATH, policy), ("lib", "1")]);
        f.world.session("/w/a", "agent-a", &rev);
        f.checkout
            .adopt("/w/a", "main", &Settings::new(), "2026-10-27T09:00:00Z")
            .unwrap();
        f.world.remove_worktree("/w/a");
        let seams = Seams {
            checkout: &f.checkout,
            tests: &f.tests,
            branch: &f.branch,
            driver: &f.driver,
            state: &f.state,
            deliveries: &f.deliveries,
            approvals: &f.approvals,
            quarantine: &sluice_seams::NoQuarantine,
        };
        let s = Sluice::new(seams, &Noon).releasing_apart();
        let round = s.round("main").unwrap();
        assert!(round.released.is_empty(), "{:?}", round.released);
        assert_eq!(f.checkout.session_places().unwrap().len(), 1, "held");
        let freed = s.release_abandoned().unwrap();
        assert_eq!(freed.len(), 1);
        assert!(freed[0].freed, "{freed:?}");
        assert!(f.checkout.session_places().unwrap().is_empty());
    }

    /// A world whose `main` requires `#gate` and trusts open runs, holding
    /// `a:live`, which is never cached, and a worktree `/w/a` that changes
    /// what it reads; and the worktree's head.
    fn with_a_live_check() -> (Fakes, sluice_seams::Rev) {
        let f = Fakes::new();
        let policy = "[tests]\nrunner = \"fake\"\n\n[branches.main]\n\
                      require = [\"#gate\"]\ntrust = [\"open\"]\n";
        let base = f
            .world
            .init("main", &[(POLICY_PATH, policy), ("a/lib", "1")]);
        f.world.task("a:live", "a/");
        f.world.never_caches("a:live");
        let head = f.world.work(&base, &[("a/lib", Some("2"))]);
        f.world.session("/w/a", "agent-a", &head);
        (f, head)
    }

    /// The checks of `/w/a` run against `main` to their end, as
    /// `sluice exec` runs them, and what the run left on its place.
    fn exec(f: &Fakes) -> (super::Finished, sluice_seams::LastResult) {
        let s = Sluice::new(
            Seams {
                checkout: &f.checkout,
                tests: &f.tests,
                branch: &f.branch,
                driver: &f.driver,
                state: &f.state,
                deliveries: &f.deliveries,
                approvals: &f.approvals,
                quarantine: &sluice_seams::NoQuarantine,
            },
            &Noon,
        );
        let plan = s.session_plan("main").unwrap().unwrap();
        let session = s.seams.driver.session("/w/a").unwrap();
        let work = s.session_work(&plan, &session, None).unwrap();
        let part = s
            .seams
            .tests
            .hold(sluice_seams::RunKind::Session, "main", &plan.cost_of(&work))
            .unwrap()
            .expect("room");
        let started = s
            .start_session(&plan, "/w/a", &session.head, &work, part)
            .unwrap();
        let sluice_seams::Progress::Finished(report) =
            s.seams.tests.progress(&started.run).unwrap()
        else {
            panic!("the run finished");
        };
        let finished = s
            .finish_session(&plan, &session, &started, false, &report)
            .unwrap();
        let last = s.session_places().unwrap().remove(0).last_result;
        (finished, last.expect("a result on its place"))
    }

    /// run-outcome's "A worktree's run": a replay of a test never cached
    /// is proven by a pass on the worktree's head, and by none on its
    /// earlier commit (`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on`).
    #[test]
    fn a_worktrees_replay_of_a_never_cached_check_counts_on_its_head_alone() {
        let (f, head) = with_a_live_check();
        let (ran, _) = exec(&f);
        assert!(matches!(ran.report.tasks[0].source, Source::Ran { .. }));

        // The runner breaks its word, and answers it from its cache.
        f.world.replays("a:live");
        let (on_its_head, _) = exec(&f);
        assert!(matches!(
            on_its_head.report.tasks[0].source,
            Source::Replayed { .. }
        ));
        assert!(on_its_head.unproven.is_empty());

        let next = f.world.work(&head, &[("b/lib", Some("1"))]);
        f.world.session("/w/a", "agent-a", &next);
        let (moved, _) = exec(&f);
        assert_eq!(
            moved.report.tasks[0].hash, ran.report.tasks[0].hash,
            "one key"
        );
        let whys: Vec<(&str, &str)> = moved
            .unproven
            .iter()
            .map(|u| (u.task.as_str(), u.why.as_str()))
            .collect();
        assert_eq!(
            whys,
            [(
                "a:live",
                "its runner never caches it, and no run of it on this commit is recorded"
            )]
        );
    }

    /// worktree-last-result's "A run whose passes are all of tests never
    /// cached is not reused": a submission runs each of them again; one
    /// cached test beside them is reused.
    #[test]
    fn a_run_of_never_cached_checks_alone_is_not_reused() {
        let (f, _) = with_a_live_check();
        let (_, last) = exec(&f);
        assert!(last.recorded);
        assert_eq!(last.reused, Some(false));

        let (f, _) = with_a_live_check();
        f.world.task("a:test", "a/");
        let (finished, last) = exec(&f);
        assert_eq!(finished.report.tasks.len(), 2);
        assert!(last.recorded);
        assert_eq!(last.reused, Some(true));
    }

    /// The ends of the agents' own runs that `f`'s store holds, in order.
    fn ends(f: &Fakes) -> Vec<sluice_events::v8::AgentRunFinished> {
        let end = |event| match event {
            sluice_events::Event::AgentRunFinished(end) => Some(end),
            _ => None,
        };
        f.world.events().into_iter().filter_map(end).collect()
    }

    /// `an-outcome-is-observed-and-a-replay-says-it-is-one`: a run whose first
    /// result is a replay records what it ran alone, under the grant and the
    /// reach that held it, which are not those of the replay's own run.
    #[test]
    fn a_run_that_starts_with_a_replay_says_what_held_what_it_ran() {
        let (f, head) = with_a_live_check();
        f.world.task("a:test", "a/");
        f.world.task("b:test", "b/");
        f.world.grant(Some("open:1"));
        exec(&f);

        let next = f.world.work(&head, &[("b/lib", Some("1"))]);
        f.world.session("/w/a", "agent-a", &next);
        f.world.replays("a:live");
        f.world.grant(Some("open:2"));
        let (ran, _) = exec(&f);
        assert!(
            matches!(ran.report.tasks[0].source, Source::Replayed { .. }),
            "{:?}",
            ran.report.tasks
        );
        assert_eq!(ran.recorded, super::Recorded::Written(1));
        let ends = ends(&f);
        assert_eq!(ends.len(), 2);
        assert_eq!(ends[0].executor_grant.as_deref(), Some("open:1"));
        let end = &ends[1];
        assert_eq!(end.executor_grant.as_deref(), Some("open:2"));
        assert_eq!(end.revision, next.0);
        let checks: Vec<_> = end.check_results.iter().collect();
        assert_eq!(checks.len(), 1, "{checks:?}");
        assert_eq!(
            (checks[0].check.as_str(), checks[0].from_cache),
            ("b:test", false)
        );
    }

    /// A run whose check gives no report, or one that nobody can read, is
    /// recorded as it ended and names no test.
    #[test]
    fn a_run_with_no_report_names_no_test() {
        use sluice_events::v8::AgentRunFinishedCheckResultsItemOutcome as Said;
        let unread = sluice_seams::TaskTests::Unread {
            why: "no such file".into(),
        };
        for report in [None, Some(unread)] {
            let (f, _) = with_a_live_check();
            f.world.flaky("a:live", &[Outcome::Fail]);
            f.world.tests_of("a:live", report.clone());
            let (finished, _) = exec(&f);
            assert!(!super::passed(&finished.report));
            assert_eq!(finished.recorded, super::Recorded::Written(1));
            let end = ends(&f).remove(0);
            let check = &end.check_results[0];
            assert!(matches!(check.outcome, Said::Failed), "{check:?}");
            assert!(check.failed_tests.is_empty());
            assert_eq!(check.test_report_sha256.is_some(), report.is_some());
            if report.is_some() {
                assert_eq!(check.failed_test_count, None);
            }
        }
    }

    /// `a-keys-results-are-weighed-only-under-one-grant`: the pass that an
    /// agent's own run recorded answers for a replay of its key under the
    /// same grant, and for none under another.
    #[test]
    fn a_pass_of_a_run_counts_only_under_its_grant() {
        let (f, _) = with_a_live_check();
        f.world.task("a:test", "a/");
        f.world.grant(Some("open:1"));
        exec(&f);
        f.world.replays("a:live");
        let (alike, _) = exec(&f);
        assert!(alike.unproven.is_empty(), "{:?}", alike.unproven);

        f.world.grant(Some("open:2"));
        let (other, _) = exec(&f);
        let unproven: Vec<&str> = other.unproven.iter().map(|u| u.task.as_str()).collect();
        assert_eq!(unproven, ["a:live", "a:test"]);
        assert_eq!(ends(&f).len(), 1, "a replay is no run");
    }

    /// The store refuses the run's event: what the checks found stands, and
    /// neither the store nor the worktree's last result says that it is kept.
    #[test]
    fn a_run_that_the_store_refuses_keeps_its_outcome() {
        let (f, _) = with_a_live_check();
        f.world.task("a:test", "a/");
        f.world.refuse_facts(Some("the disk is full"));
        let (finished, last) = exec(&f);
        let refused = super::Recorded::Refused {
            kept: 0,
            why: "the disk is full".into(),
        };
        assert_eq!(finished.recorded, refused);
        assert!(super::passed(&finished.report));
        assert_eq!(last.outcome, sluice_seams::RunOutcome::Pass);
        assert_eq!((last.recorded, last.reused), (false, Some(false)));
        assert!(f.world.events().is_empty());
    }

    /// One result that no signature can hold: nothing of the run is recorded,
    /// and what its checks found stands.
    #[test]
    fn a_run_with_a_result_too_large_to_sign_keeps_its_outcome() {
        let f = Fakes::new();
        let policy = signed(true, "box", "other", None, "");
        let base = f
            .world
            .init("main", &[(POLICY_PATH, &policy), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        f.world.on_remote("main");
        f.world.signs_as("box");
        let head = f.world.work(&base, &[("a/lib", Some("2"))]);
        f.world.session("/w/a", "agent-a", &head);
        f.world.too_large(Some("a:test"));
        let (finished, last) = exec(&f);
        let refused = super::Recorded::Refused {
            kept: 0,
            why: "the result of a:test is too large".into(),
        };
        assert_eq!(finished.recorded, refused);
        assert!(super::passed(&finished.report));
        assert!(!last.recorded);
        assert!(f.world.events().is_empty());
    }

    /// `each-run-gets-the-cores-of-its-cost@8dc90c05b3bb`: an agent's
    /// `sluice exec main` of its worktree's checks costs what the policy at
    /// the branch's revision gives the checks its run holds, one core of
    /// `#check-static`; held on twelve cores, its part holds one core and
    /// no memory. A command after `--` is one check with no cost, and
    /// checks run again cost theirs.
    #[test]
    fn a_sessions_run_costs_its_checks() {
        let f = Fakes::new();
        let policy = "[tests]\nrunner = \"fake\"\n\n[branches.main]\n\
                      require = [\"#check-static\"]\n\n[costs]\n\
                      \"#check-static\" = { cores = 1 }\n\
                      \"cli:build\" = { cores = 8, memory = \"12G\" }\n";
        let base = f
            .world
            .init("main", &[(POLICY_PATH, policy), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&base, &[("a/lib", Some("2"))]);
        f.world.session("/w/a", "agent-a", &head);
        f.world.host_allocation(12, 48 << 30, 3);
        let s = Sluice::new(
            Seams {
                checkout: &f.checkout,
                tests: &f.tests,
                branch: &f.branch,
                driver: &f.driver,
                state: &f.state,
                deliveries: &f.deliveries,
                approvals: &f.approvals,
                quarantine: &sluice_seams::NoQuarantine,
            },
            &Noon,
        );
        let plan = s.session_plan("main").unwrap().unwrap();
        let session = s.seams.driver.session("/w/a").unwrap();
        let work = s.session_work(&plan, &session, None).unwrap();
        let one = sluice_seams::DeclaredCost {
            cores: 1,
            memory: 0,
            undeclared: false,
        };
        assert_eq!(plan.cost_of(&work), one);
        let part = s
            .seams
            .tests
            .hold(sluice_seams::RunKind::Session, "main", &plan.cost_of(&work))
            .unwrap()
            .expect("room");
        assert_eq!(
            part.cost(),
            sluice_seams::Cost {
                cores: 1,
                memory: 0
            }
        );
        let command = s.session_work(&plan, &session, Some("make test")).unwrap();
        assert_eq!(
            plan.cost_of(&command),
            sluice_seams::DeclaredCost::EVEN_SHARE
        );
        let again = super::SessionWork::Again(vec!["cli:build".into()]);
        assert_eq!(plan.cost_of(&again).cores, 8);
    }

    /// check-places' "A check kept to a pool of hosts"
    /// (`a-policy-lists-where-a-check-may-run@840893b4924b`): the run of a
    /// worktree on a host that signs as the pool's signer holds a check kept
    /// to it, and any other host's leaves it out, named with the pool; its
    /// replays are read with the checks it holds, so a pass from outside the
    /// pool proves none of them.
    #[test]
    fn a_sessions_run_holds_the_checks_its_own_host_may_run() {
        let f = Fakes::new();
        let policy = "[tests]\nrunner = \"fake\"\n\n\
                      [systems]\nmacos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n\n\
                      [signers.sessions]\nssh = \"deneb ssh-ed25519 AAAA\"\n\n\
                      [signers.studio]\nssh = \"studio ssh-ed25519 BBBB\"\n\n\
                      [pools.studio]\nhosts = {}\nsigner = \"studio\"\n\n\
                      [branches.main]\nrequire = [\"#check-static\", \"a:test\"]\n\
                      systems = [\"macos-arm64\"]\nremote = \"origin\"\n\
                      trust = [\"sessions\", \"studio\"]\n\n\
                      [runs_on]\n\"a:test\" = [\"studio\"]\n";
        f.world
            .init("main", &[(POLICY_PATH, policy), ("a/lib", "1")]);
        f.world.platform("macos", "aarch64");
        let on = |signer: Option<&str>| {
            Sluice::new(
                Seams {
                    checkout: &f.checkout,
                    tests: &f.tests,
                    branch: &f.branch,
                    driver: &f.driver,
                    state: &f.state,
                    deliveries: &f.deliveries,
                    approvals: &f.approvals,
                    quarantine: &sluice_seams::NoQuarantine,
                },
                &Noon,
            )
            .as_peer(crate::Peer {
                signer: signer.map(str::to_string),
                ..crate::Peer::default()
            })
        };
        let studio = on(Some("studio"));
        let plan = studio.session_plan("main").unwrap().unwrap();
        assert_eq!(plan.held(), ["#check-static", "a:test"]);
        assert!(plan.left_out().is_empty());
        for signer in [Some("sessions"), Some("stranger"), None] {
            let plan = on(signer).session_plan("main").unwrap().unwrap();
            assert_eq!(plan.held(), ["#check-static"], "{signer:?}");
            assert_eq!(
                plan.left_out(),
                [(
                    "a:test".to_string(),
                    super::Elsewhere::Places(vec![crate::policy::CheckPlace::Pool(
                        "studio".into()
                    )])
                )],
                "{signer:?}"
            );
        }

        // a:test's key passed under sessions, then under studio.
        let executor = sluice_seams::Enforced {
            kind: "sandbox".into(),
            confined: false,
            processors: None,
            memory: None,
            network: None,
            docker: false,
            grant: None,
        };
        let task = |source| sluice_seams::TaskResult {
            took_ms: None,
            attempts: None,
            tests: None,
            task: "a:test".into(),
            hash: "a-k".into(),
            outcome: super::Outcome::Pass,
            source,
            figures: Default::default(),
        };
        let replay = super::RunReport {
            detail: None,
            kept_out: Vec::new(),
            never_cached: Vec::new(),
            tasks: vec![task(super::Source::Replayed { from_run_at: None })],
            executor: executor.clone(),
            missing: Vec::new(),
            not_run: Vec::new(),
            dependencies: Vec::new(),
            failed_by: Vec::new(),
            timed_out: false,
            refusals_unread: None,
            refused: None,
        };
        let passed_as = |signer: &str| {
            let line = super::ResultLine::of(
                "2026-10-27T09:00:00Z",
                &task(super::Source::Ran { host: "h".into() }),
                &executor,
                "main",
                &plan.base,
                None,
                Some("macos-arm64"),
            );
            f.world.signs_as(signer);
            f.world.record_results(&crate::records::to_line(&line));
            let (_, unproven) = studio.read_replays(&plan, &plan.base, replay.clone());
            unproven.into_iter().map(|u| u.why).collect::<Vec<_>>()
        };
        assert_eq!(
            passed_as("sessions"),
            ["no result of its key is signed by a signer its [runs_on] admits"]
        );
        assert!(passed_as("studio").is_empty());
    }

    /// `a-policy-lists-where-a-check-may-run@840893b4924b`: a worktree's
    /// run holds the gate's checks that may run on the branch's hosts, and
    /// costs theirs; the plan gives each check it leaves out with the pools
    /// it may run in. A policy with no `[runs_on]` leaves out none.
    #[test]
    fn a_sessions_run_holds_only_the_checks_that_may_run_on_hosts() {
        let f = Fakes::new();
        let policy = "[tests]\nrunner = \"fake\"\n\n[signers.forge]\n\
                      github = { workflow = \".github/workflows/sluice.yml\", ref = \"refs/heads/main\" }\n\n\
                      [systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\n\
                      [pools.github]\ngithub = { workflow = \".github/workflows/sluice.yml\" }\n\
                      signer = \"forge\"\nrunners = { linux-x64 = \"ubuntu-24.04\" }\n\n\
                      [branches.main]\nrequire = [\"#check-static\", \"cli:dist-x86_64-linux\", \"cli:build\"]\n\n\
                      [costs]\n\"#check-static\" = { cores = 1 }\n\
                      \"cli:dist-*\" = { cores = 8, memory = \"12G\" }\n\
                      \"cli:build\" = { cores = 2 }\n\n\
                      [runs_on]\n\"cli:dist-*\" = [\"github\"]\n\"cli:build\" = [\"hosts\", \"github\"]\n";
        let base = f
            .world
            .init("main", &[(POLICY_PATH, policy), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&base, &[("a/lib", Some("2"))]);
        f.world.session("/w/a", "agent-a", &head);
        let s = Sluice::new(
            Seams {
                checkout: &f.checkout,
                tests: &f.tests,
                branch: &f.branch,
                driver: &f.driver,
                state: &f.state,
                deliveries: &f.deliveries,
                approvals: &f.approvals,
                quarantine: &sluice_seams::NoQuarantine,
            },
            &Noon,
        );
        let plan = s.session_plan("main").unwrap().unwrap();
        assert_eq!(plan.held(), ["#check-static", "cli:build"]);
        assert_eq!(
            plan.left_out(),
            [(
                "cli:dist-x86_64-linux".to_string(),
                super::Elsewhere::Places(vec![crate::policy::CheckPlace::Pool("github".into())])
            )]
        );
        let session = s.seams.driver.session("/w/a").unwrap();
        let work = s.session_work(&plan, &session, None).unwrap();
        // Its cost is theirs: two cores, none of the archive's eight.
        assert_eq!(
            plan.cost_of(&work),
            sluice_seams::DeclaredCost {
                cores: 2,
                memory: 0,
                undeclared: false,
            }
        );
        let place = f
            .checkout
            .adopt("/w/a", "main", &Settings::new(), "2026-10-27T09:00:00Z")
            .unwrap();
        let request = Sluice::session_request(&plan, place, &head, &work);
        assert_eq!(request.required, ["#check-static", "cli:build"]);

        // No [runs_on]: every required check, nothing left out.
        let f = Fakes::new();
        let policy = "[tests]\nrunner = \"fake\"\n\n[branches.main]\n\
                      require = [\"#check-static\", \"cli:build\"]\n";
        f.world
            .init("main", &[(POLICY_PATH, policy), ("a/lib", "1")]);
        let s = Sluice::new(
            Seams {
                checkout: &f.checkout,
                tests: &f.tests,
                branch: &f.branch,
                driver: &f.driver,
                state: &f.state,
                deliveries: &f.deliveries,
                approvals: &f.approvals,
                quarantine: &sluice_seams::NoQuarantine,
            },
            &Noon,
        );
        let plan = s.session_plan("main").unwrap().unwrap();
        assert_eq!(plan.held(), ["#check-static", "cli:build"]);
        assert!(plan.left_out().is_empty());
    }

    /// `a-branchs-gate-is-its-policys@644db2454dbc`: a worktree's run holds
    /// only the gate's checks that may run on its host's system, those the
    /// gate requires on it or on any system, and costs theirs; the plan
    /// gives each other check with the systems the gate requires it on. A
    /// host the policy names no system for holds only the checks that name
    /// none.
    #[test]
    fn a_worktrees_run_holds_only_the_checks_that_may_run_on_its_hosts_system() {
        use super::Elsewhere::Systems;
        let policy = format!(
            "[tests]\nrunner = \"fake\"\n\n[branches.main]\n\
             require = [\"#check-static\", \"cli:dist-x86_64-linux\", \"cli:build\", \"site:lint\"]\n\
             systems = [\"macos-arm64\"]\n\n[branches.main.systems_for]\n\
             \"cli:dist-x86_64-linux\" = [\"linux-x64\"]\n\
             \"cli:build\" = [\"linux-x64\", \"macos-arm64\"]\n\"site:lint\" = []\n\n\
             [costs]\n\"#check-static\" = {{ cores = 1 }}\n\
             \"cli:dist-*\" = {{ cores = 8, memory = \"12G\" }}\n\n{BOTH}"
        );
        let on = |os: &str, arch: &str| {
            let f = Fakes::new();
            f.world
                .init("main", &[(POLICY_PATH, policy.as_str()), ("a/lib", "1")]);
            f.world.platform(os, arch);
            let s = Sluice::new(
                Seams {
                    checkout: &f.checkout,
                    tests: &f.tests,
                    branch: &f.branch,
                    driver: &f.driver,
                    state: &f.state,
                    deliveries: &f.deliveries,
                    approvals: &f.approvals,
                    quarantine: &sluice_seams::NoQuarantine,
                },
                &Noon,
            );
            s.session_plan("main").unwrap().unwrap()
        };
        let linux = || Systems(vec!["linux-x64".into()]);
        let macos = || Systems(vec!["macos-arm64".into()]);

        let plan = on("macos", "aarch64");
        assert_eq!(plan.home.as_deref(), Some("macos-arm64"));
        assert_eq!(plan.held(), ["#check-static", "cli:build", "site:lint"]);
        assert_eq!(
            plan.left_out(),
            [("cli:dist-x86_64-linux".to_string(), linux())]
        );
        // Its cost is theirs: one core, none of the archive's eight.
        let checks = super::SessionWork::Checks {
            since: None,
            beyond: Vec::new(),
        };
        assert_eq!(plan.cost_of(&checks).cores, 1);

        let plan = on("linux", "x86_64");
        assert_eq!(
            plan.held(),
            ["cli:dist-x86_64-linux", "cli:build", "site:lint"]
        );
        assert_eq!(plan.left_out(), [("#check-static".to_string(), macos())]);

        let plan = on("linux", "aarch64");
        assert_eq!(plan.home, None);
        assert_eq!(plan.held(), ["site:lint"]);
        assert_eq!(
            plan.left_out(),
            [
                ("#check-static".to_string(), macos()),
                ("cli:dist-x86_64-linux".to_string(), linux()),
                (
                    "cli:build".to_string(),
                    Systems(vec!["linux-x64".into(), "macos-arm64".into()])
                ),
            ]
        );
    }

    /// A session run of the checks in the worktree `worktree`, started and
    /// finished as `sluice exec` does.
    fn run_checks(s: &Sluice<'_>, worktree: &str) -> super::Finished {
        let plan = s.session_plan("bolt/x").unwrap().unwrap();
        let session = s.seams.driver.session(worktree).unwrap();
        let work = s.session_work(&plan, &session, None).unwrap();
        let part = s
            .seams
            .tests
            .hold(
                sluice_seams::RunKind::Session,
                "bolt/x",
                &sluice_seams::DeclaredCost::EVEN_SHARE,
            )
            .unwrap()
            .unwrap();
        let started = s
            .start_session(&plan, worktree, &session.head, &work, part)
            .unwrap();
        let report = match s.seams.tests.progress(&started.run).unwrap() {
            sluice_seams::Progress::Finished(r) => r,
            other => panic!("{other:?}"),
        };
        s.finish_session(&plan, &session, &started, false, &report)
            .unwrap()
    }

    /// `a-quarantined-test-runs-and-reports-and-fails-no-required-check@658bf90823a0`:
    /// a session's run whose `a:test` fails with a quarantined test its only
    /// failed test reads as the gate does: the check is told passed, naming
    /// that test, and the run passed; its result is recorded as it failed.
    /// With the list unread, the run fails, saying why.
    #[test]
    fn a_sessions_run_reads_the_list_as_the_gate_does() {
        const REFUND: &str = "app::cli::a_refund_is_refused";
        let f = Fakes::new();
        let policy = "[tests]\nrunner = \"fake\"\n\n[branches.\"bolt/*\"]\n\
                      require = [\"#gate\"]\ntimeout = \"20m\"\n\n[quarantine]\n";
        let base = f
            .world
            .init("bolt/x", &[(POLICY_PATH, policy), ("a/lib", "1")]);
        f.world.task("a:test", "a/");
        let head = f.world.work(&base, &[("a/lib", Some("2"))]);
        f.world.session("/w/a", "agent-a", &head);
        f.quarantine.set(vec![sluice_seams::QuarantineRow {
            task: "a:test".into(),
            test: REFUND.into(),
            state: sluice_seams::QuarantineState::Quarantined,
            branch: Some("bolt/x".into()),
            combination: Some("c0".into()),
            found_at: "2026-10-27T09:00:00Z".into(),
            quarantined_at: Some("2026-10-27T09:00:00Z".into()),
            approvers: Vec::new(),
            passes: 0,
            released_at: None,
            moved: false,
            cause: None,
        }]);
        let report = sluice_seams::TaskTests::Read {
            failed: vec![REFUND.into()],
            flaky: Vec::new(),
            passed: vec!["app::cli::it_starts".into()],
        };
        f.world.tests_of("a:test", Some(report));
        let seams = Seams {
            checkout: &f.checkout,
            tests: &f.tests,
            branch: &f.branch,
            driver: &f.driver,
            state: &f.state,
            deliveries: &f.deliveries,
            approvals: &f.approvals,
            quarantine: &f.quarantine,
        };
        let s = Sluice::new(seams, &Noon);
        f.world.flaky("a:test", &[Outcome::Fail]);
        let ran = run_checks(&s, "/w/a");
        assert_eq!(ran.recorded, super::Recorded::Written(1));
        assert_eq!(
            ran.quarantined,
            [crate::verdict::QuarantinedCheck {
                task: "a:test".into(),
                tests: vec![REFUND.into()],
            }]
        );
        assert_eq!(ran.report.tasks[0].outcome, Outcome::Pass);
        assert!(super::passed(&ran.report), "{:?}", ran.report);
        assert_eq!(ran.quarantine_unread, None);
        let recorded = s
            .results_for("bolt/x", &sluice_seams::ResultAsk::every())
            .unwrap();
        assert_eq!(recorded[0].outcome, Outcome::Fail, "recorded as it failed");

        f.quarantine.unread(Some("this process keeps no store"));
        f.world.flaky("a:test", &[Outcome::Fail]);
        let moved = f.world.work(&head, &[("a/lib", Some("3"))]);
        f.world.session("/w/a", "agent-a", &moved);
        let unread = run_checks(&s, "/w/a");
        assert!(unread.quarantined.is_empty());
        assert!(!super::passed(&unread.report));
        assert_eq!(
            unread.quarantine_unread.as_deref(),
            Some("this process keeps no store")
        );
    }

    /// `a-replay-counts-only-through-a-trusted-pass-for-its-key`,
    /// `a-flaky-key-reads-as-the-policy-says-whatever-came-first`: a
    /// worktree's replay proven by a counted pass, of a key that holds a
    /// counted fail too, reads as the branch's `flaky` says: a failed check
    /// where it is not `pass`.
    #[test]
    fn a_worktrees_replay_of_a_flaky_key_reads_as_the_branch_says() {
        for (flaky, outcome) in [("fail", Outcome::Fail), ("pass", Outcome::Pass)] {
            let f = Fakes::new();
            let policy = format!(
                "[tests]\nrunner = \"fake\"\n\n[branches.\"bolt/*\"]\n\
                 require = [\"#gate\"]\nflaky = \"{flaky}\"\ntimeout = \"20m\"\n"
            );
            let base = f
                .world
                .init("bolt/x", &[(POLICY_PATH, &policy), ("a/lib", "1")]);
            f.world.task("a:test", "a/");
            let head = f.world.work(&base, &[("a/lib", Some("2"))]);
            f.world.session("/w/a", "agent-a", &head);
            let seams = Seams {
                checkout: &f.checkout,
                tests: &f.tests,
                branch: &f.branch,
                driver: &f.driver,
                state: &f.state,
                deliveries: &f.deliveries,
                approvals: &f.approvals,
                quarantine: &sluice_seams::NoQuarantine,
            };
            let s = Sluice::new(seams, &Noon);
            // A fail, then a pass, of one key, both recorded.
            f.world.flaky("a:test", &[Outcome::Fail, Outcome::Pass]);
            for _ in 0..2 {
                let ran = run_checks(&s, "/w/a");
                assert_eq!(ran.recorded, super::Recorded::Written(1), "{flaky}");
            }
            let replayed = run_checks(&s, "/w/a");
            let t = &replayed.report.tasks[..];
            assert_eq!(t.len(), 1, "{flaky}: {t:?}");
            assert!(
                matches!(t[0].source, Source::Replayed { .. }),
                "{flaky}: {t:?}"
            );
            assert_eq!(t[0].outcome, outcome, "{flaky}");
            assert!(replayed.unproven.is_empty(), "{flaky}: proven by its pass");
            assert_eq!(replayed.recorded, super::Recorded::Written(0), "{flaky}");
        }
    }

    /// The `[systems]` table naming both systems a host of these tests may
    /// be.
    const BOTH: &str = "[systems]\nlinux-x64 = { os = \"linux\", arch = \"x86_64\" }\n\
                        macos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";

    /// What [`Sluice::session_uncounted`] gives for `main` under `policy`,
    /// on a host on `os`/`arch` signing as `signer`, `main` on its remote.
    fn uncounted(
        policy: &str,
        (os, arch): (&str, &str),
        signer: Option<&str>,
    ) -> Option<super::Uncounted> {
        let f = Fakes::new();
        f.world.init("main", &[(POLICY_PATH, policy), ("lib", "1")]);
        f.world.on_remote("main");
        f.world.platform(os, arch);
        let seams = Seams {
            checkout: &f.checkout,
            tests: &f.tests,
            branch: &f.branch,
            driver: &f.driver,
            state: &f.state,
            deliveries: &f.deliveries,
            approvals: &f.approvals,
            quarantine: &sluice_seams::NoQuarantine,
        };
        let s = Sluice::new(seams, &Noon).as_peer(crate::Peer {
            signer: signer.map(str::to_string),
            ..crate::Peer::default()
        });
        let plan = s.session_plan("main").unwrap().unwrap();
        s.session_uncounted(&plan).unwrap()
    }

    /// `main`'s policy, on `origin` where `remote` says so, trusting
    /// `trust`, with `[signers.<signer>]` naming `systems` where it is
    /// `Some`, under the `[systems]` table `table`.
    fn signed(
        remote: bool,
        trust: &str,
        signer: &str,
        systems: Option<&str>,
        table: &str,
    ) -> String {
        let remote = if remote { "remote = \"origin\"\n" } else { "" };
        let trust = if remote.is_empty() {
            String::new()
        } else {
            format!("trust = [\"{trust}\"]\n")
        };
        let systems = systems.map_or(String::new(), |s| format!("systems = {s}\n"));
        format!(
            "[tests]\nrunner = \"fake\"\n\n[branches.main]\nrequire = [\"#gate\"]\n\
             timeout = \"20m\"\n{trust}{remote}\n[signers.box]\nssh = \"box ssh-ed25519 AAAA\"\n\
             \n[signers.{signer}]\nssh = \"{signer} ssh-ed25519 AAAA\"\n{systems}\n{table}"
        )
    }

    /// `a-host-where-agents-run-checks-signs-for-its-own-system`: a session
    /// run of the checks is refused only where the branch's records are on
    /// its remote, it trusts the signer this host signs as, and that signer
    /// may not claim this host's system, read as the gate reads it; a
    /// signer naming systems may claim a run on a host the policy names no
    /// system for.
    #[test]
    fn a_session_is_refused_only_where_a_trusted_signer_may_not_claim_the_hosts_system() {
        let macos = ("macos", "aarch64");
        let unnamed = ("linux", "aarch64");
        let only_macos = "[systems]\nmacos-arm64 = { os = \"macos\", arch = \"aarch64\" }\n";
        let refused = |systems: &[&str], home: Option<&str>| {
            Some(super::Uncounted {
                signer: "lead".into(),
                systems: systems.iter().map(|s| s.to_string()).collect(),
                home: home.map(str::to_string),
            })
        };
        // Design decision 2's table, row by row: the signer's `systems`,
        // the `[systems]` table, the host, and what is given.
        let rows: [(Option<&str>, &str, (&str, &str), Option<super::Uncounted>); 7] = [
            (None, BOTH, macos, None),
            (None, BOTH, unnamed, None),
            (Some("[]"), BOTH, macos, refused(&[], Some("macos-arm64"))),
            (Some("[]"), BOTH, unnamed, refused(&[], None)),
            (Some("[\"linux-x64\", \"macos-arm64\"]"), BOTH, macos, None),
            (
                Some("[\"linux-x64\"]"),
                BOTH,
                macos,
                refused(&["linux-x64"], Some("macos-arm64")),
            ),
            (
                Some("[\"macos-arm64\"]"),
                only_macos,
                ("linux", "x86_64"),
                None,
            ),
        ];
        for (systems, table, host, given) in rows {
            let policy = signed(true, "lead", "lead", systems, table);
            assert_eq!(
                uncounted(&policy, host, Some("lead")),
                given,
                "{systems:?} on {host:?}"
            );
        }
        // A signer `main`'s trust does not name.
        let untrusted = signed(true, "box", "lead", Some("[]"), BOTH);
        assert_eq!(uncounted(&untrusted, macos, Some("lead")), None);
        // A host with no signer.
        let trusted = signed(true, "lead", "lead", Some("[]"), BOTH);
        assert_eq!(uncounted(&trusted, macos, None), None);
        // A branch whose records are this host's own.
        let local = signed(false, "lead", "lead", Some("[]"), BOTH);
        assert_eq!(uncounted(&local, macos, Some("lead")), None);
    }
}
