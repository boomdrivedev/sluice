//! A branch's records, parsed from a snapshot and written back as changes
//! (`a-records-write-is-all-or-nothing-from-the-version-it-read`).

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{anyhow, Context, Result};
use sluice_events::host::Event as HostEvent;
use sluice_seams::{BesideWhy, Brought, Changes, KeptSubmitter, Own, Rev, Snapshot};

use crate::host_facts::{HostFacts, FACTS_FILE};
use crate::machine::{Change, Turn};
use crate::records::{
    finished_file, parse_lines, submission_file, to_document, to_line, AskedChecks, BranchDoc,
    Candidate, CandidateState, Ended, Event, FailedTask, FinishedLine, InStep, LogLine, OutboxItem,
    QueueStep, RunLog, RunState, State, StoodOn, Submission, SystemRun, WayBack, BRANCH_FILE,
    FINISHED_INDEX, LOG_FILE,
};

/// The most combinations that land together, the bound of a landing's event.
pub(crate) const LANDS_AT_ONCE: usize = 100;

#[derive(Clone, Debug)]
pub struct Line {
    pub branch: String,
    pub version: u64,
    pub doc: BranchDoc,
    /// The submissions in the live records: every one not yet moved to
    /// the finished records.
    pub subs: BTreeMap<u64, Submission>,
    /// The submissions moved to the finished records, as the live index
    /// keeps them.
    pub finished: BTreeMap<u64, FinishedLine>,
    /// Each live submission's state as read, so a write knows which it ends.
    read_states: BTreeMap<u64, State>,
    /// The submissions in intake a round this write holds took in, which
    /// leave it as the write is kept ([`Line::keep_steps`]).
    taken_in: BTreeSet<u64>,
    /// Each step this write ended, as it was kept ([`Line::steps_ended`]).
    steps_ended: Vec<EndedStep>,
    original: BTreeMap<String, Vec<u8>>,
    appended: Vec<u8>,
    /// What this process knows of its own lead of the branch.
    pub own: Own,
    /// The events decided over it since it was read, in order, which its
    /// next write commits.
    pub(crate) pending: Vec<sluice_events::Event>,
    /// The files that they name.
    pub(crate) brought: Brought,
    /// The results that they record and that the branch's gate counts, one
    /// JSON document per line, which no read of the store gives before they
    /// are committed.
    pub(crate) counted: Vec<u8>,
    /// The submitters that this computer alone keeps, of the submissions
    /// that they make.
    pub(crate) submitters: Vec<KeptSubmitter>,
    /// What this computer read work to wait behind, with why, which no
    /// event says.
    pub(crate) waits_behind: BTreeMap<u64, (u64, BesideWhy)>,
    /// What is so of the branch on this computer alone, which lies over
    /// `doc` as well.
    pub(crate) facts: HostFacts,
    /// The events of the computer's own store that say what of it changed
    /// since it was read.
    pub(crate) host_events: Vec<HostEvent>,
}

/// What owns runs, as a round reads it: a combination, or a landed revision
/// that checks are asked for at
/// (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`).
#[derive(Clone, Debug)]
pub struct RunOwner {
    pub id: String,
    /// What its runs are made at.
    pub revision: Rev,
    /// The submissions a combination holds; none for an asked revision.
    pub submissions: Vec<u64>,
    /// The revision a combination was formed on; `None` for an asked one.
    pub on: Option<Rev>,
    /// The branch's revisions that it stood on before.
    pub stood_on: Vec<StoodOn>,
    pub runs: Vec<SystemRun>,
    pub opened: Option<String>,
    /// Whether its runs run every check they hold.
    pub every_check: bool,
    /// The checks a combination drops with their tasks, of which no result
    /// is asked for ([`Candidate::not_asked`]); empty for an asked revision.
    pub not_asked: Vec<String>,
    /// Whether its runs were asked for with `--again`.
    pub again: bool,
    /// Each check asked for, with its tasks; empty for a combination.
    names: BTreeMap<String, BTreeSet<String>>,
}

/// What the runs of a combination or of an asked revision are read by.
pub trait HoldsRuns {
    fn runs(&self) -> &[SystemRun];
    /// The checks it drops with their tasks, of which no result is asked for.
    fn not_asked(&self) -> &[String];
}

impl HoldsRuns for Candidate {
    fn runs(&self) -> &[SystemRun] {
        &self.runs
    }

    fn not_asked(&self) -> &[String] {
        &self.not_asked
    }
}

impl HoldsRuns for RunOwner {
    fn runs(&self) -> &[SystemRun] {
        &self.runs
    }

    fn not_asked(&self) -> &[String] {
        &self.not_asked
    }
}

impl From<&Candidate> for RunOwner {
    fn from(c: &Candidate) -> RunOwner {
        RunOwner {
            id: c.id.clone(),
            revision: c.revision.clone(),
            submissions: c.submissions.clone(),
            on: Some(c.on.clone()),
            stood_on: c.stood_on.clone(),
            runs: c.runs.clone(),
            opened: c.opened.clone(),
            every_check: c.every_check,
            not_asked: c.not_asked.clone(),
            again: false,
            names: BTreeMap::new(),
        }
    }
}

impl From<&AskedChecks> for RunOwner {
    fn from(a: &AskedChecks) -> RunOwner {
        RunOwner {
            id: a.id.clone(),
            revision: a.revision.clone(),
            submissions: Vec::new(),
            on: None,
            stood_on: a.stood_on.clone(),
            runs: a.runs.clone(),
            opened: None,
            every_check: true,
            not_asked: Vec::new(),
            again: a.again,
            names: a
                .checks
                .iter()
                .map(|c| (c.check.clone(), c.tasks.iter().cloned().collect()))
                .collect(),
        }
    }
}

impl RunOwner {
    /// Whether its runs were asked for, and are no combination's.
    pub fn asked(&self) -> bool {
        self.on.is_none()
    }

    /// Run `i` as the policy places and costs it. A combination's is itself.
    /// An asked one that follows up another holds single tasks, and is
    /// placed by the names they were asked by, so a task under a tag kept to
    /// a pool never starts on a host.
    pub fn placed(&self, i: usize) -> SystemRun {
        let run = self.runs[i].clone();
        let mut root = i;
        while let Some(before) = self.runs[root].follows {
            root = before;
        }
        if !self.asked() || root == i {
            return run;
        }
        let of = |name: &String| match self.names.get(name) {
            Some(tasks) => tasks.clone(),
            None => BTreeSet::from([name.clone()]),
        };
        let held: BTreeSet<String> = run.checks.iter().flat_map(of).collect();
        let checks: Vec<String> = self.runs[root]
            .checks
            .iter()
            .filter(|n| !of(n).is_disjoint(&held))
            .cloned()
            .collect();
        match checks.is_empty() {
            true => run,
            false => SystemRun { checks, ..run },
        }
    }
}

/// [`RunOwner`], to change its runs.
pub struct OwnerMut<'l> {
    pub revision: Rev,
    pub runs: &'l mut Vec<SystemRun>,
    pub not_run_runs: &'l mut u32,
}

impl Line {
    pub fn load(branch: &str, snapshot: Snapshot) -> Result<Line> {
        let mut doc: BranchDoc = match snapshot.files.get(BRANCH_FILE) {
            Some(bytes) => serde_json::from_slice(bytes)
                .with_context(|| format!("reading {branch}'s {BRANCH_FILE}"))?,
            None => BranchDoc::new(branch),
        };
        let mut subs = BTreeMap::new();
        for (path, bytes) in &snapshot.files {
            if path.starts_with("submissions/") {
                let s: Submission = serde_json::from_slice(bytes)
                    .with_context(|| format!("reading {branch}'s {path}"))?;
                subs.insert(s.id, s);
            }
        }
        let finished = match snapshot.files.get(FINISHED_INDEX) {
            Some(bytes) => parse_lines::<FinishedLine>(bytes)
                .with_context(|| format!("reading {branch}'s {FINISHED_INDEX}"))?
                .into_iter()
                .map(|f| (f.id, f))
                .collect(),
            None => BTreeMap::new(),
        };
        let facts = match snapshot.files.get(FACTS_FILE) {
            Some(bytes) => {
                let facts = HostFacts::parse(bytes)
                    .with_context(|| format!("reading {branch}'s {FACTS_FILE}"))?;
                facts.lay_over(&mut doc);
                facts
            }
            None => HostFacts::default(),
        };
        let read_states = subs.values().map(|s| (s.id, s.state)).collect();
        Ok(Line {
            branch: branch.into(),
            version: snapshot.version,
            doc,
            subs,
            finished,
            read_states,
            taken_in: BTreeSet::new(),
            steps_ended: Vec::new(),
            original: snapshot.files,
            appended: Vec::new(),
            own: Own::default(),
            pending: Vec::new(),
            counted: Vec::new(),
            brought: Brought::default(),
            submitters: Vec::new(),
            waits_behind: BTreeMap::new(),
            facts,
            host_events: Vec::new(),
        })
    }

    /// Takes what `change`, decided in `turn`, says of this computer alone
    /// into the line, with the events that its own store is to keep.
    pub(crate) fn notes(&mut self, turn: &Turn, change: &Change) {
        let made = self.host_events.len();
        let events = self.facts.says(turn, &self.branch, change, made);
        self.host_events.extend(events);
        self.facts.lay_over(&mut self.doc);
    }

    /// The number of each submission, by the id that the events name it with.
    pub fn ids(&self) -> BTreeMap<String, u64> {
        let finished = self.finished.values().map(|f| (&f.uid, f.id));
        let live = self.subs.values().map(|s| (&s.uid, s.id));
        let named = finished.chain(live);
        named
            .filter_map(|(uid, id)| Some((uid.clone()?, id)))
            .collect()
    }

    /// The submissions of the branch `work` that were sent back.
    pub fn sent_back(&self, work: &str) -> Vec<u64> {
        let of = |s: &&Submission| s.from.worktree == work && s.state.is_sent_back();
        self.subs.values().filter(of).map(|s| s.id).collect()
    }

    /// The id by which the events name the submission `number`.
    pub fn id_of(&self, number: u64) -> Option<String> {
        let live = self.subs.get(&number).and_then(|s| s.uid.clone());
        live.or_else(|| self.finished.get(&number)?.uid.clone())
    }

    /// Each submission this write ends, landed or withdrawn where it was
    /// read in neither, or not read at all, as one a submit writes ended:
    /// the end of its life's span, which runs to its landing or its
    /// withdrawal (the design of `sluice-traces-each-submission`, decision
    /// 1).
    pub fn ended(&self) -> Vec<&Submission> {
        self.subs
            .values()
            .filter(|s| s.state.ends())
            .filter(|s| !self.read_states.get(&s.id).is_some_and(|r| r.ends()))
            .collect()
    }

    /// Take in each submission in intake, as the round that reads every
    /// live submission does: the write leaves its intake for the step its
    /// state reads. A submission landed or landing is never taken in, as no
    /// round formed it (the design of `sluice-traces-each-submission`,
    /// decision 3).
    pub fn take_in(&mut self) {
        let intake: Vec<u64> = self
            .subs
            .values()
            .filter(|s| {
                !s.state.is_final()
                    && s.state != State::Landing
                    && s.step
                        .as_ref()
                        .is_some_and(|st| st.name == QueueStep::Intake)
            })
            .map(|s| s.id)
            .collect();
        self.taken_in.extend(intake);
    }

    /// How many combinations are tested at once under a gate that allows
    /// `parallel`, no more than one landing holds. A branch that has judged
    /// none starts at its widest.
    pub fn window(&self, parallel: usize) -> usize {
        let parallel = parallel.min(LANDS_AT_ONCE);
        match self.doc.window {
            0 => parallel,
            window => window.clamp(1, parallel),
        }
    }

    /// The branch's combinations on its revision, in the queue's order.
    pub fn chain(&self) -> Vec<String> {
        let on = |c: &&Candidate| Some(&c.on) == self.doc.base.as_ref();
        let mut chain: Vec<&Candidate> = self.doc.candidates.iter().filter(on).collect();
        chain.sort_by_key(|c| c.submissions.len());
        chain.into_iter().map(|c| c.id.clone()).collect()
    }

    /// The combination that `c` adds its newest submission to, while it is
    /// under test or passed: `c` lands only after it has.
    pub(crate) fn ahead_of(&self, c: &Candidate) -> Option<&Candidate> {
        let (_, ahead) = c.submissions.split_last()?;
        let judged = |state| matches!(state, CandidateState::Testing | CandidateState::Passed);
        self.doc
            .candidates
            .iter()
            .find(|a| a.on == c.on && a.submissions == ahead && judged(a.state))
    }

    /// Read each queued submission's state from the combinations and the
    /// holds. One whose own combination passed is passed, though a deeper
    /// one that holds it is under test. One that no combination holds waits
    /// where a hold keeps it, where what it lands after has not landed, or
    /// while the forge refuses the landing that stands; otherwise it is
    /// queued, to be formed.
    pub fn derive_states(&mut self) {
        let mut under_test: BTreeSet<u64> = BTreeSet::new();
        let mut own: BTreeMap<u64, CandidateState> = BTreeMap::new();
        // One that holds a submission that left says nothing of the others.
        let live = |id: &u64| self.subs.get(id).is_some_and(|s| !s.state.is_out());
        let base = self.doc.base.as_ref();
        let on = self.doc.candidates.iter().filter(|c| Some(&c.on) == base);
        for c in on.filter(|c| c.submissions.iter().all(live)) {
            if c.state.under_test() {
                under_test.extend(c.submissions.iter().copied());
            }
            own.insert(c.newest(), c.state);
        }
        let refused = self
            .doc
            .landing
            .as_ref()
            .is_some_and(|l| l.refused.is_some());
        let mut held = self.kept_by_hold();
        held.extend(
            self.doc
                .gate_held
                .iter()
                .flat_map(|h| h.ids.iter().copied()),
        );
        let landed = self.landed();
        for s in self.subs.values_mut() {
            if s.state.is_out() || matches!(s.state, State::Landing | State::Refused) {
                continue;
            }
            let waits =
                || refused || held.contains(&s.id) || s.after.iter().any(|a| !landed.contains(a));
            s.state = match own.get(&s.id) {
                Some(CandidateState::Passed) => State::Passed,
                _ if under_test.contains(&s.id) => State::Testing,
                Some(state) if state.failed() => State::Testing,
                Some(_) => State::Queued,
                None if waits() => State::Waiting,
                None => State::Queued,
            };
        }
    }

    /// The step submission `s` stands in once this write is kept: intake
    /// while no round took it in and its state reads `combine`, else the
    /// one its state reads, none once it is sent back or ends.
    fn step_kept(&self, s: &Submission) -> Option<QueueStep> {
        let reads = s.state.step();
        let in_intake = s
            .step
            .as_ref()
            .is_some_and(|st| st.name == QueueStep::Intake);
        match in_intake && reads == Some(QueueStep::Combine) && !self.taken_in.contains(&s.id) {
            true => Some(QueueStep::Intake),
            false => reads,
        }
    }

    /// Whether any submission's step as recorded is not the one this write
    /// keeps; it reads no clock.
    pub fn steps_moved(&self) -> bool {
        self.subs
            .values()
            .any(|s| self.step_kept(s) != s.step.as_ref().map(|st| st.name))
    }

    /// Keep each submission's step at `now`: one whose step changed stands
    /// in the new one since `now`, a record holding none is given the one
    /// its state reads since `now`, and one sent back or ended holds none.
    /// Each step it leaves ends at `now`, named by [`Line::steps_ended`].
    /// Nothing sluice decides reads it.
    pub fn keep_steps(&mut self, now: &str) {
        let kept: Vec<(u64, Option<QueueStep>)> = self
            .subs
            .values()
            .map(|s| (s.id, self.step_kept(s)))
            .collect();
        let mut ended = Vec::new();
        for (id, step) in kept {
            let taken_in = self.taken_in.contains(&id);
            let s = self.sub_mut(id);
            if step == s.step.as_ref().map(|st| st.name) {
                continue;
            }
            let next = step.map_or_else(|| end_of(s), QueueStep::word);
            if let Some(was) = s.step.take() {
                let end = |step: InStep, next: &'static str| EndedStep {
                    submission: id,
                    step,
                    ended: now.into(),
                    next,
                };
                // A round that takes a submission in passes it through
                // combine, of no length where the same write sends it on.
                if was.name == QueueStep::Intake && taken_in && step != Some(QueueStep::Combine) {
                    ended.push(end(was, QueueStep::Combine.word()));
                    ended.push(end(InStep::new(QueueStep::Combine, now), next));
                } else {
                    ended.push(end(was, next));
                }
            }
            s.step = step.map(|name| InStep::new(name, now));
        }
        self.steps_ended.extend(ended);
        self.taken_in.clear();
    }

    /// Each step this write ended, as [`Line::ended`] names each life: each
    /// submission whose step as written is not its step as read, with the
    /// step it left, since when, its ways back, and what came next, the
    /// next step, `landed`, `withdrawn`, `blamed` or `conflicting`. Where a
    /// round takes a submission in and the same write sends it past
    /// combine, as `form` finding it in conflict does, its intake and a
    /// combine of no length are both named (the design of
    /// `sluice-traces-each-submission`, decision 4).
    pub fn steps_ended(&self) -> &[EndedStep] {
        &self.steps_ended
    }

    /// The submissions a combination on the branch's revision under test
    /// holds, those sent back or ended left out, as `derive_states` reads
    /// it: a deeper combination that still holds a blamed submission counts
    /// nothing more for it (the design of `sluice-traces-each-submission`,
    /// decision 7).
    fn under_test(&self) -> BTreeSet<u64> {
        let base = self.doc.base.as_ref();
        self.doc
            .candidates
            .iter()
            .filter(|c| Some(&c.on) == base && c.state.under_test())
            .flat_map(|c| c.submissions.iter().copied())
            .filter(|id| self.subs.get(id).is_some_and(|s| !s.state.is_out()))
            .collect()
    }

    /// Whether any submission's record disagrees with whether it is under
    /// test, under test with no `under_test_since` or not with one; it
    /// reads no clock.
    pub fn under_test_moved(&self) -> bool {
        let under = self.under_test();
        self.subs
            .values()
            .any(|s| under.contains(&s.id) != s.under_test_since.is_some())
    }

    /// Keep each submission's time under test at `now`: one that went under
    /// test is under test since `now`, and one that stopped adds the time
    /// since then to `under_test_ms`.
    pub fn keep_under_test(&mut self, now: &str) {
        let under = self.under_test();
        for s in self.subs.values_mut() {
            match (under.contains(&s.id), s.under_test_since.take()) {
                (true, None) => s.under_test_since = Some(now.into()),
                (true, Some(since)) => s.under_test_since = Some(since),
                (false, Some(since)) => s.under_test_ms += millis_between(&since, now),
                (false, None) => {}
            }
        }
    }

    /// Count one run with no outcome on each submission combination
    /// `candidate` holds, where `ended` decided nothing, and keep it as `a
    /// check with no outcome` on the gate of each that stands in it, at
    /// the run's end (`a-check-the-run-did-not-judge-has-no-outcome`).
    pub fn count_no_outcome(&mut self, candidate: &str, ended: &Ended) {
        if !ended.decided_nothing() {
            return;
        }
        let Some(held) = self.candidate(candidate).map(|c| c.submissions.clone()) else {
            return;
        };
        self.no_outcome_on(&held, &ended.at);
    }

    /// Count one run with no outcome on each of `submissions`, at `at`.
    pub(crate) fn no_outcome_on(&mut self, submissions: &[u64], at: &str) {
        for id in submissions {
            if let Some(s) = self.subs.get_mut(id) {
                s.runs_with_no_outcome += 1;
                s.keep_way_back(QueueStep::Gate, WayBack::NoOutcome, at);
            }
        }
    }

    /// Whether the branch has had submission `id`, live or finished.
    pub fn has(&self, id: u64) -> bool {
        self.subs.contains_key(&id) || self.finished.contains_key(&id)
    }

    /// The branch's chain on its revision `base`: what is under test or
    /// judged on it as its combinations hold it, then the rest by priority
    /// and order of submission, each after its `after`; what is landing
    /// kept only where `landing` asks ([`crate::order::chain`]); what
    /// `awaiting` names waits for an approval, out of the chain.
    pub fn order(
        &self,
        base: Option<&Rev>,
        landing: bool,
        awaiting: &std::collections::BTreeSet<u64>,
    ) -> crate::order::Order {
        let pinned: Vec<Vec<u64>> = self
            .doc
            .candidates
            .iter()
            .filter(|c| Some(&c.on) == base && c.state.pins())
            .map(|c| c.submissions.clone())
            .collect();
        crate::order::chain(
            self.subs.values(),
            &self.landed(),
            &pinned,
            landing,
            awaiting,
        )
    }

    /// Every submission the branch has landed, live or finished: what a
    /// chain's `after` may wait on.
    pub fn landed(&self) -> std::collections::BTreeSet<u64> {
        self.subs
            .values()
            .filter(|s| s.state == State::Landed)
            .map(|s| s.id)
            .chain(
                self.finished
                    .values()
                    .filter(|f| f.state == State::Landed)
                    .map(|f| f.id),
            )
            .collect()
    }

    /// How many submissions the branch has had from `worktree`, live or
    /// finished.
    pub fn from_worktree(&self, worktree: &str) -> usize {
        self.subs
            .values()
            .filter(|s| s.from.worktree == worktree)
            .count()
            + self
                .finished
                .values()
                .filter(|f| f.worktree == worktree)
                .count()
    }

    /// Whether submission `s` is done with: landed or withdrawn, with no
    /// landing under way and no combination that names it. Its records then move to the finished ones.
    fn done_with(&self, s: &Submission) -> bool {
        s.state.is_final()
            && !self
                .doc
                .landing
                .as_ref()
                .is_some_and(|l| l.ids.contains(&s.id))
            && !self
                .doc
                .candidates
                .iter()
                .any(|c| c.submissions.contains(&s.id))
    }

    /// The log as written so far, for a reader.
    pub fn read_log(snapshot: &Snapshot) -> Result<Vec<LogLine>> {
        let log = match snapshot.files.get(LOG_FILE) {
            Some(bytes) => parse_lines(bytes)?,
            None => Vec::new(),
        };
        Ok(match snapshot.files.get(FACTS_FILE) {
            Some(bytes) => HostFacts::parse(bytes)?.with_lines(log),
            None => log,
        })
    }

    /// The revision of the last landing the log records, as read: lines
    /// appended since are not among them.
    pub fn last_landed(&self) -> Result<Option<Rev>> {
        self.last_logged(|event| match event {
            Event::Landed { to, .. } => Some(to),
            _ => None,
        })
    }

    /// The revision the log last made the one every read of the branch must
    /// contain, by a landing or by the operator's acceptance, as read: lines
    /// appended since are not among them. The revision sluice made the
    /// branch at is on no line.
    pub fn last_landed_or_accepted(&self) -> Result<Option<Rev>> {
        self.last_logged(|event| match event {
            Event::Landed { to, .. } => Some(to),
            Event::Accepted { revision, .. } => Some(revision),
            _ => None,
        })
    }

    /// What `pick` gives of the log's last line it gives anything of, as
    /// read: it is asked of each line, the newest first, until it does.
    pub(crate) fn last_logged<T>(
        &self,
        mut pick: impl FnMut(Event) -> Option<T>,
    ) -> Result<Option<T>> {
        self.logged(true, |line| pick(line.event))
    }

    /// What `pick` gives of the first of the log's lines, as read, that it
    /// gives anything of: the newest first where `newest`, and the oldest
    /// first otherwise.
    pub(crate) fn logged<T>(
        &self,
        newest: bool,
        mut pick: impl FnMut(LogLine) -> Option<T>,
    ) -> Result<Option<T>> {
        let Some(bytes) = self.original.get(LOG_FILE) else {
            return Ok(None);
        };
        let mut lines = std::str::from_utf8(bytes)?.lines();
        while let Some(l) = if newest {
            lines.next_back()
        } else {
            lines.next()
        } {
            if l.trim().is_empty() {
                continue;
            }
            let line: LogLine = serde_json::from_str(l)
                .with_context(|| format!("reading {}'s {LOG_FILE}", self.branch))?;
            if let Some(picked) = pick(line) {
                return Ok(Some(picked));
            }
        }
        Ok(None)
    }

    pub fn log(&mut self, at: &str, event: Event) {
        self.appended.extend(to_line(&LogLine {
            schema: crate::records::LOG_SCHEMA.into(),
            at: at.into(),
            event,
        }));
    }

    /// Queue `item`, an outcome a round decided, for the round's outbox: to
    /// be recorded as a delivery in the store of its submission's drive and
    /// pushed into its submitter's session, the item staying in the
    /// branch's records until its delivery stands there
    /// (`an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`,
    /// `sluices-outcomes-are-events-of-its-store`). Every outcome a round
    /// decides is queued here, and nothing is recorded with it. A submission
    /// by name has no session and no worktree to carry it, so nothing is
    /// queued for it: no driver is asked, no delivery is recorded, no
    /// `pending` line is logged, and once landed it leaves the live records
    /// as any finished submission does
    /// (`a-submission-by-name-is-the-branchs-own-work`).
    pub fn push_outcome(&mut self, item: OutboxItem) {
        if self
            .subs
            .get(&item.submission)
            .is_some_and(|s| s.from.by_name())
        {
            return;
        }
        let outbox = &mut self.doc.outbox;
        if !outbox.iter().any(|o| o.id == item.id) {
            outbox.push(item);
        }
    }

    /// The entries the branch's hold on a key keeps waiting, those it holds
    /// and each queued after one of them ([`KeyHold::keeps`]); none where
    /// no hold stands.
    ///
    /// [`KeyHold::keeps`]: crate::records::KeyHold::keeps
    pub fn kept_by_hold(&self) -> std::collections::BTreeSet<u64> {
        match &self.doc.key_held {
            Some(h) => h.keeps(self.subs.values()),
            None => Default::default(),
        }
    }

    pub fn sub(&self, id: u64) -> Result<&Submission> {
        self.subs
            .get(&id)
            .ok_or_else(|| anyhow!("no submission {id} to {}", self.branch))
    }

    /// The forge's refusal of the branch's held landing, where that landing
    /// carries submission `id`.
    pub fn refusal_of(&self, id: u64) -> Option<&crate::records::LandingRefused> {
        self.doc
            .landing
            .as_ref()
            .filter(|l| l.ids.contains(&id))?
            .refused
            .as_ref()
    }

    /// A landing the forge refused is its submitters' to take out
    /// (`a-landing-the-forge-refused-is-held-with-its-words-for-its-submitters`):
    /// once any of its submissions has left the queue, withdrawn by its
    /// submitter, its planner, the operator or a submission from its place,
    /// the landing is dropped and the rest go back to the queue, to be
    /// formed again. The submissions that left, where it was dropped;
    /// `None` where no held landing has lost one, and nothing changes.
    pub fn drop_left_landing(&mut self) -> Option<Vec<u64>> {
        let left = self.left_landing()?;
        let landing = self.doc.landing.take()?;
        for id in &landing.ids {
            if let Some(s) = self.subs.get_mut(id).filter(|s| s.state == State::Refused) {
                s.state = State::Queued;
                s.tested = None;
                s.result = None;
                s.covered_by = None;
            }
        }
        Some(left)
    }

    /// The submissions of the landing that the forge refused which have left
    /// the queue; `None` where no such landing stands, or none has left.
    pub fn left_landing(&self) -> Option<Vec<u64>> {
        let landing = self.doc.landing.as_ref().filter(|l| l.refused.is_some())?;
        let left: Vec<u64> = landing
            .ids
            .iter()
            .copied()
            .filter(|id| self.subs.get(id).is_none_or(|s| s.state.is_out()))
            .collect();
        (!left.is_empty()).then_some(left)
    }

    pub fn sub_mut(&mut self, id: u64) -> &mut Submission {
        let branch = &self.branch;
        self.subs
            .get_mut(&id)
            .unwrap_or_else(|| panic!("no submission {id} to {branch}"))
    }

    /// Every run's owner: each combination, then each revision that checks
    /// are asked for at.
    pub fn owners(&self) -> impl Iterator<Item = RunOwner> + '_ {
        let combinations = self.doc.candidates.iter().map(RunOwner::from);
        combinations.chain(self.doc.asked.iter().map(RunOwner::from))
    }

    /// The owners whose runs may still be opened, claimed or read: each
    /// combination under test where `asked` is not set, and each revision
    /// that checks are asked for at where it is.
    pub fn owners_at_work(&self, asked: bool) -> impl Iterator<Item = RunOwner> + '_ {
        let testing = move |c: &&Candidate| !asked && c.state.under_test();
        let combinations = self.doc.candidates.iter().filter(testing);
        let revisions = self.doc.asked.iter().filter(move |_| asked);
        combinations
            .map(RunOwner::from)
            .chain(revisions.map(RunOwner::from))
    }

    /// Every run, with where it is reached: its owner's id and its index.
    pub fn runs(&self) -> impl Iterator<Item = (&str, usize, &SystemRun)> {
        let combinations = self.doc.candidates.iter().map(|c| (c.id.as_str(), &c.runs));
        let revisions = self.doc.asked.iter().map(|a| (a.id.as_str(), &a.runs));
        combinations
            .chain(revisions)
            .flat_map(|(id, runs)| runs.iter().enumerate().map(move |(i, r)| (id, i, r)))
    }

    /// The runs a round has something to do for or waits on: every run of a
    /// combination under test, and every asked run but one that no machine
    /// may take, which is looked at once a minute and keeps nothing busy.
    pub fn runs_at_work(&self) -> impl Iterator<Item = &SystemRun> {
        let testing = self.doc.candidates.iter().filter(|c| c.state.under_test());
        testing.flat_map(|c| &c.runs).chain(
            self.doc
                .asked
                .iter()
                .flat_map(|a| &a.runs)
                .filter(|r| !(r.state == RunState::Open && r.no_executor)),
        )
    }

    /// The branch with what this process knows of its own lead of it.
    pub fn with_own(mut self, own: sluice_seams::Own) -> Line {
        self.own = own;
        self.mark_unplaceable();
        self
    }

    /// This process read submission `id` to wait behind `behind`, for `why`.
    pub(crate) fn waits_behind_of(&mut self, id: u64, behind: u64, why: BesideWhy) {
        self.waits_behind.insert(id, (behind, why));
        if let Some(s) = self.subs.get_mut(&id) {
            s.beside = Some(crate::records::Beside::Behind { behind, why });
        }
    }

    /// Each pool that takes none of an open run of `owner` while its workflow
    /// pushes no file, with why, as the lead last looked.
    pub(crate) fn unpushing(&self, owner: &str) -> Vec<(String, String)> {
        let open = |n: usize| {
            let run = self
                .owner(owner)
                .and_then(|o| o.runs.get(n).map(|r| r.state));
            run == Some(RunState::Open)
        };
        let of = self.own.unpushing.iter();
        of.filter(|((id, n, _), _)| id == owner && open(*n))
            .map(|((_, _, pool), why)| (pool.clone(), why.clone()))
            .collect()
    }

    /// Marks each open run that this process last found no live executor for.
    pub(crate) fn mark_unplaceable(&mut self) {
        let none = &self.own.unplaceable;
        let candidates = self.doc.candidates.iter_mut();
        let candidates = candidates.map(|c| (&c.id, &mut c.runs));
        let asked = self.doc.asked.iter_mut().map(|a| (&a.id, &mut a.runs));
        for (id, runs) in candidates.chain(asked) {
            for (n, r) in runs.iter_mut().enumerate() {
                r.no_executor = r.state == RunState::Open && none.contains(&(id.clone(), n));
            }
        }
    }

    /// The owner of the runs under `id`.
    pub fn owner(&self, id: &str) -> Option<RunOwner> {
        self.owners().find(|o| o.id == id)
    }

    /// The owner of the runs under `id`, to change them.
    pub fn owner_mut(&mut self, id: &str) -> Option<OwnerMut<'_>> {
        if let Some(c) = self.doc.candidates.iter_mut().find(|c| c.id == id) {
            return Some(OwnerMut {
                revision: c.revision.clone(),
                runs: &mut c.runs,
                not_run_runs: &mut c.not_run_runs,
            });
        }
        let a = self.doc.asked.iter_mut().find(|a| a.id == id)?;
        Some(OwnerMut {
            revision: a.revision.clone(),
            runs: &mut a.runs,
            not_run_runs: &mut a.not_run_runs,
        })
    }

    /// `failed` added to what failed under `id`, in its run `run`.
    pub fn add_failed(&mut self, id: &str, run: usize, failed: Vec<FailedTask>) {
        if failed.is_empty() {
            return;
        }
        if let Some(c) = self.candidate_mut(id) {
            c.failed.extend(failed);
        } else if let Some(a) = self.doc.asked.iter_mut().find(|a| a.id == id) {
            a.failed.entry(run).or_default().extend(failed);
        }
    }

    /// What failed in run `run` under `id`, to say more of it.
    pub fn failed_mut(&mut self, id: &str, run: usize) -> Option<&mut Vec<FailedTask>> {
        if let Some(at) = self.doc.candidates.iter().position(|c| c.id == id) {
            return Some(&mut self.doc.candidates[at].failed);
        }
        let asked = self.doc.asked.iter_mut().find(|a| a.id == id)?;
        asked.failed.get_mut(&run)
    }

    /// Where what run `run` under `id` printed is kept.
    pub fn add_run_log(&mut self, id: &str, run: usize, log: RunLog) {
        if let Some(c) = self.candidate_mut(id) {
            c.run_logs.push(log);
        } else if let Some(a) = self.doc.asked.iter_mut().find(|a| a.id == id) {
            if let Some(at) = log.log {
                a.run_logs.insert(run, at);
            }
        }
    }

    pub fn candidate(&self, id: &str) -> Option<&Candidate> {
        self.doc.candidates.iter().find(|c| c.id == id)
    }

    pub fn candidate_mut(&mut self, id: &str) -> Option<&mut Candidate> {
        self.doc.candidates.iter_mut().find(|c| c.id == id)
    }

    /// Fails where the branch is not what its events make of it as it was
    /// read: something was written into it that no event says, and every
    /// copy of the store would lose it.
    #[cfg(debug_assertions)]
    pub(crate) fn is_what_its_events_give(&self, client: &str) -> Result<()> {
        let read = Snapshot {
            version: self.version,
            files: self.original.clone(),
        };
        let mut given = Line::load(&self.branch, read)?;
        let ids = self.ids();
        let first = self.pending.iter().find_map(|event| match event {
            sluice_events::Event::WorkSubmitted(e) => ids.get(&e.submission_id).copied(),
            _ => None,
        });
        let events = &self.pending;
        crate::machine::log::read_own(&mut given, events, client, &self.brought, first);
        // What this computer alone keeps is in no event.
        let bare = |line: &Line| -> Result<serde_json::Value> {
            let mut subs = line.subs.clone();
            for s in subs.values_mut() {
                s.from.path = None;
                s.from.session = None;
                if s.from.by_name() {
                    s.from.head = None;
                }
                s.trace = None;
                s.span = None;
                s.beside = s
                    .beside
                    .take()
                    .filter(|b| *b == crate::records::Beside::Landed);
            }
            let log: Vec<LogLine> = parse_lines(&line.appended)?;
            let mut doc = line.doc.clone();
            HostFacts::default()
                .of(&self.facts.host, &BTreeMap::new())
                .lay_over(&mut doc);
            Ok(serde_json::json!({ "doc": doc, "subs": subs, "log": log }))
        };
        let (here, given) = (bare(self)?, bare(&given)?);
        for part in ["doc", "subs", "log"] {
            if here[part] != given[part] {
                let differs = match (&here[part], &given[part]) {
                    (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
                        let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
                        let of = |k: &&String| a.get(*k) != b.get(*k);
                        let of = keys.into_iter().filter(of);
                        of.map(|k| format!("{k}: {:?}\nand not {:?}", a.get(k), b.get(k)))
                            .collect::<Vec<_>>()
                            .join("\n")
                    }
                    (a, b) => format!("{a}\nand not {b}"),
                };
                return Err(anyhow!(
                    "{}'s {part} holds what no event says: {differs}",
                    self.branch
                ));
            }
        }
        Ok(())
    }

    /// Every file whose bytes changed, and the log lines appended. A write
    /// that changes anything also moves each submission done with to the
    /// finished records, in the same write
    /// (`a-finished-submission-leaves-the-live-records-unchanged-in-form`),
    /// so records written before them move on their branch's next write.
    pub fn changes(&self) -> Changes {
        let mut changes = Changes::default();
        let mut index = Vec::new();
        {
            let mut put = |path: String, bytes: Vec<u8>| {
                if self.original.get(&path) != Some(&bytes) {
                    changes.put.insert(path, bytes);
                }
            };
            put(BRANCH_FILE.into(), to_document(&self.doc));
            for s in self.subs.values() {
                if !self.done_with(s) {
                    put(submission_file(s.id), to_document(s));
                }
            }
        }
        // A write that changes nothing moves nothing: it is no write. A
        // submission done with in this very write is a change.
        let changed = !changes.put.is_empty()
            || !self.appended.is_empty()
            || self.subs.values().any(|s| {
                self.done_with(s)
                    && self.original.get(&submission_file(s.id)) != Some(&to_document(s))
            });
        for s in self.subs.values().filter(|s| changed && self.done_with(s)) {
            changes.put.insert(finished_file(s.id), to_document(s));
            changes.remove.insert(submission_file(s.id));
            index.extend(to_line(&FinishedLine {
                id: s.id,
                state: s.state,
                worktree: s.from.worktree.clone(),
                subject: s.subject.clone(),
                uid: s.uid.clone(),
            }));
        }
        if !self.appended.is_empty() {
            changes
                .append
                .insert(LOG_FILE.into(), self.appended.clone());
        }
        if !index.is_empty() {
            changes.append.insert(FINISHED_INDEX.into(), index);
        }
        changes
    }
}

/// A step a write ended: the submission's, the step as it stood, with
/// its since and its ways back, the write's time, and what came next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndedStep {
    pub submission: u64,
    pub step: InStep,
    pub ended: String,
    pub next: &'static str,
}

/// What came after the last step of submission `s`, which holds none: its
/// landing or withdrawal, or the way back that sent it back.
fn end_of(s: &Submission) -> &'static str {
    match s.state {
        State::Failed => WayBack::Blamed.word(),
        State::Conflict => WayBack::Conflicting.word(),
        state => state.word(),
    }
}

/// The milliseconds from `since` to `now`, each RFC 3339, never below
/// zero; nothing where either does not read.
fn millis_between(since: &str, now: &str) -> u64 {
    let read = |t: &str| chrono::DateTime::parse_from_rfc3339(t).ok();
    match (read(since), read(now)) {
        (Some(a), Some(b)) => u64::try_from((b - a).num_milliseconds()).unwrap_or(0),
        _ => 0,
    }
}

/// The submission an outcome's key `<id>:<outcome>` names.
pub fn submission_of(key: &str) -> Option<u64> {
    key.split_once(':')?.0.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn landed(id: u64, worktree: &str, subject: Option<&str>) -> Vec<u8> {
        format!(
            "{{\"schema\":\"sluice/submission@1\",\"id\":{id},\"branch\":\"main\",\
             \"head\":\"h{id}\",\"from\":{{\"agent\":\"a\",\"worktree\":\"{worktree}\"}},\
             \"submitted\":\"t\",\"after\":[],\"priority\":0,\"attempt\":1,\
             \"state\":\"landed\"{}}}",
            subject.map_or(String::new(), |s| format!(",\"subject\":{s:?}"))
        )
        .into_bytes()
    }

    /// A submission moved to the finished records keeps its subject in the
    /// live index, and one with none writes no field
    /// (`an-entry-is-shown-by-its-number-and-its-subject`).
    #[test]
    fn a_finished_submission_keeps_its_subject_in_the_index() {
        let files = [
            (
                submission_file(12),
                landed(12, "unit/review", Some("Batch review cards")),
            ),
            (submission_file(13), landed(13, "unit/forecast", None)),
        ];
        let line = Line::load(
            "main",
            Snapshot {
                version: 1,
                files: files.into_iter().collect(),
            },
        )
        .unwrap();
        let changes = line.changes();
        assert!(changes.remove.contains(&submission_file(12)));
        assert_eq!(
            String::from_utf8(changes.append[FINISHED_INDEX].clone()).unwrap(),
            "{\"id\":12,\"state\":\"landed\",\"worktree\":\"unit/review\",\
             \"subject\":\"Batch review cards\"}\n\
             {\"id\":13,\"state\":\"landed\",\"worktree\":\"unit/forecast\"}\n"
        );
    }

    /// A submission to `main` in `state`, as its record reads.
    fn record(id: u64, state: &str) -> Submission {
        serde_json::from_str(&format!(
            "{{\"schema\":\"sluice/submission@1\",\"id\":{id},\"branch\":\"main\",\
             \"head\":\"h{id}\",\"from\":{{\"agent\":\"a\",\"worktree\":\"unit/{id}\"}},\
             \"submitted\":\"2026-11-18T11:00:00Z\",\"after\":[],\"priority\":0,\
             \"attempt\":1,\"state\":\"{state}\"}}"
        ))
        .unwrap()
    }

    /// `main`'s line on revision `b`, read with `subs` and `candidates`,
    /// each combination `(id, submissions)` under test on `b`.
    fn reading(subs: &[(u64, &str)], candidates: &[(&str, &[u64])]) -> Line {
        let mut doc = BranchDoc::new("main");
        doc.base = Some(Rev::new("b"));
        doc.candidates = candidates
            .iter()
            .map(|(id, held)| Candidate {
                id: (*id).into(),
                on: Rev::new("b"),
                submissions: held.to_vec(),
                revision: Rev::new(format!("r{id}")),
                state: crate::records::CandidateState::Testing,
                runs: Vec::new(),
                opened: None,
                failed: Vec::new(),
                run_logs: Vec::new(),
                every_check: false,
                ran: 0,
                replayed: 0,
                not_run_runs: 0,
                passed_at: None,
                carries: Vec::new(),
                stood_on: Vec::new(),
                not_asked: Vec::new(),
                quarantined: Vec::new(),
            })
            .collect();
        let files = std::iter::once((BRANCH_FILE.to_string(), to_document(&doc)))
            .chain(
                subs.iter()
                    .map(|(id, state)| (submission_file(*id), to_document(&record(*id, state)))),
            )
            .collect();
        Line::load("main", Snapshot { version: 1, files }).unwrap()
    }

    /// A write names as ended each submission it lands or withdraws, one
    /// blamed before among them, and one it writes landed; a blame, a
    /// refused push and a conflict end nothing.
    #[test]
    fn a_write_names_the_submissions_it_ends() {
        let mut line = reading(
            &[
                (1, "queued"),
                (2, "testing"),
                (3, "failed"),
                (4, "testing"),
                (5, "landing"),
                (6, "queued"),
            ],
            &[],
        );
        assert!(line.ended().is_empty(), "a read ends nothing");
        line.sub_mut(1).state = State::Landed;
        line.sub_mut(2).state = State::Withdrawn;
        line.sub_mut(3).state = State::Withdrawn;
        line.sub_mut(4).state = State::Failed;
        line.sub_mut(5).state = State::Refused;
        line.sub_mut(6).state = State::Conflict;
        line.subs.insert(7, record(7, "landed"));
        let ended: Vec<(u64, State)> = line.ended().iter().map(|s| (s.id, s.state)).collect();
        assert_eq!(
            ended,
            [
                (1, State::Landed),
                (2, State::Withdrawn),
                (3, State::Withdrawn),
                (7, State::Landed)
            ]
        );
    }

    /// A submission's own combination and a deeper one, both under test
    /// from 12:00, count four minutes once it is blamed at 12:04 while the
    /// deeper one is still under test.
    #[test]
    fn a_submission_s_time_under_test_stops_where_it_is_sent_back() {
        let mut line = reading(
            &[(1, "testing"), (2, "testing")],
            &[("1", &[1]), ("2", &[1, 2])],
        );
        line.keep_under_test("2026-11-18T12:00:00Z");
        line.candidate_mut("1").unwrap().state = crate::records::CandidateState::Failed;
        line.sub_mut(1).state = State::Failed;
        assert!(
            line.candidate("2").unwrap().state.under_test(),
            "the deeper one still holds it"
        );
        assert!(line.under_test_moved());
        line.keep_under_test("2026-11-18T12:04:00Z");
        let one = line.sub(1).unwrap();
        assert_eq!(one.under_test_ms, 240_000);
        assert_eq!(one.under_test_since, None);
        line.keep_under_test("2026-11-18T12:10:00Z");
        assert_eq!(
            line.sub(1).unwrap().under_test_ms,
            240_000,
            "counts no more"
        );
        assert!(!line.under_test_moved());
    }

    /// A submission's own combination and a deeper one, both under test
    /// from 12:00 and judged at 12:04 and 12:10, count ten minutes.
    #[test]
    fn a_submission_s_time_under_test_counts_overlapping_combinations_once() {
        let mut line = reading(
            &[(1, "testing"), (2, "testing")],
            &[("1", &[1]), ("2", &[1, 2])],
        );
        assert!(line.under_test_moved());
        line.keep_under_test("2026-11-18T12:00:00Z");
        assert!(!line.under_test_moved());
        assert_eq!(
            line.sub(1).unwrap().under_test_since.as_deref(),
            Some("2026-11-18T12:00:00Z")
        );
        line.candidate_mut("1").unwrap().state = crate::records::CandidateState::Passed;
        line.sub_mut(1).state = State::Passed;
        assert!(!line.under_test_moved(), "the deeper one still holds it");
        line.candidate_mut("2").unwrap().state = crate::records::CandidateState::Passed;
        assert!(line.under_test_moved());
        line.keep_under_test("2026-11-18T12:10:00Z");
        let one = line.sub(1).unwrap();
        assert_eq!(one.under_test_ms, 600_000);
        assert_eq!(one.under_test_since, None);
        assert!(!line.under_test_moved());
    }

    /// A submission withdrawn three minutes after it went under test holds
    /// three minutes, its time stopped at its end.
    #[test]
    fn a_submission_s_time_under_test_stops_at_its_end() {
        let mut line = reading(&[(1, "testing")], &[("1", &[1])]);
        line.keep_under_test("2026-11-18T12:00:00Z");
        line.sub_mut(1).state = State::Withdrawn;
        assert!(line.under_test_moved());
        line.keep_under_test("2026-11-18T12:03:00Z");
        let one = line.sub(1).unwrap();
        assert_eq!(one.under_test_ms, 180_000);
        assert_eq!(one.under_test_since, None);
        let text = String::from_utf8(to_document(one)).unwrap();
        assert!(text.contains("\"under_test_ms\": 180000"), "{text}");
        assert!(!text.contains("under_test_since"), "{text}");
    }

    /// A submission made at 12:00, under test from 12:01 and blamed at
    /// 12:04, then withdrawn at 15:00, waited one minute and was tested
    /// three: its submitter's time on the work is in neither.
    #[test]
    fn a_submission_s_wait_stops_where_it_is_sent_back() {
        let mut line = reading(&[(1, "testing")], &[("1", &[1])]);
        line.sub_mut(1).submitted = "2026-11-18T12:00:00Z".into();
        line.keep_under_test("2026-11-18T12:01:00Z");
        line.candidate_mut("1").unwrap().state = crate::records::CandidateState::Failed;
        let one = line.sub_mut(1);
        one.state = State::Failed;
        one.sent_back = Some(crate::records::SentBack {
            name: WayBack::Blamed,
            at: "2026-11-18T12:04:00Z".into(),
        });
        line.keep_under_test("2026-11-18T12:04:00Z");
        line.sub_mut(1).state = State::Withdrawn;
        line.keep_under_test("2026-11-18T15:00:00Z");
        let one = line.sub(1).unwrap();
        assert_eq!(one.tested_seconds(), 180.0);
        assert_eq!(one.waited_seconds("2026-11-18T15:00:00Z"), 60.0);
        // One never sent back waits to its end.
        let mut two = one.clone();
        two.sent_back = None;
        assert_eq!(two.waited_seconds("2026-11-18T15:00:00Z"), 10_620.0);
    }

    /// The round that reads a submission made at 12:00 finds it in conflict
    /// and writes at 12:01: the write ends its intake from 12:00 to 12:01,
    /// followed by combine, and a combine of no length at 12:01, followed by
    /// `conflicting`, and leaves it in no step.
    #[test]
    fn a_conflict_as_a_round_takes_a_submission_in_ends_a_combine_of_no_length() {
        let mut line = reading(&[(1, "queued")], &[]);
        line.sub_mut(1).step = Some(InStep::new(QueueStep::Intake, "2026-11-18T12:00:00Z"));
        assert!(!line.steps_moved(), "intake until a round takes it in");
        line.take_in();
        let one = line.sub_mut(1);
        one.state = State::Conflict;
        one.sent_back = Some(crate::records::SentBack {
            name: WayBack::Conflicting,
            at: "2026-11-18T12:01:00Z".into(),
        });
        assert!(line.steps_moved());
        line.keep_steps("2026-11-18T12:01:00Z");
        let ended = |since: &str, step: QueueStep, next: &'static str| EndedStep {
            submission: 1,
            step: InStep::new(step, since),
            ended: "2026-11-18T12:01:00Z".into(),
            next,
        };
        assert_eq!(
            line.steps_ended(),
            [
                ended("2026-11-18T12:00:00Z", QueueStep::Intake, "combine"),
                ended("2026-11-18T12:01:00Z", QueueStep::Combine, "conflicting"),
            ]
        );
        assert_eq!(line.sub(1).unwrap().step, None);
        assert!(!line.steps_moved());
    }

    /// The runs that decided nothing, no host took, every check none, none
    /// and unproven, and given none, each count one on every submission
    /// their combination holds; a pass, a fail and a time limit count none.
    #[test]
    fn a_run_that_decided_nothing_is_counted_on_its_submissions() {
        use crate::records::CheckOutcome::{Failed, None as NoOutcome, Passed, Unproven};
        let none = || NoOutcome { why: "w".into() };
        let end = |outcomes: Vec<crate::records::CheckOutcome>, timed_out, untaken| Ended {
            at: "2026-11-18T12:00:00Z".into(),
            outcomes: outcomes
                .into_iter()
                .enumerate()
                .map(|(i, o)| (format!("c{i}"), o))
                .collect(),
            timed_out,
            why: None,
            untaken,
            never_cached: Vec::new(),
            settings: Vec::new(),
            unproven: Vec::new(),
            quarantine_unread: None,
            files_pushed: None,
        };
        let mut line = reading(&[(1, "testing"), (2, "testing")], &[("1", &[1, 2])]);
        let ends = [
            end(vec![none()], false, true),
            end(vec![none(), none()], false, false),
            end(vec![none(), Unproven], false, false),
            end(vec![], false, false),
            end(vec![Passed, none()], false, false),
            end(vec![Failed, none()], false, false),
            end(vec![none()], true, false),
        ];
        for ended in &ends {
            line.count_no_outcome("1", ended);
        }
        assert_eq!(line.sub(1).unwrap().runs_with_no_outcome, 4);
        assert_eq!(line.sub(2).unwrap().runs_with_no_outcome, 4);
        line.count_no_outcome("gone", &ends[0]);
        assert_eq!(line.sub(1).unwrap().runs_with_no_outcome, 4);
    }

    /// Every path a write's changes name.
    fn paths(changes: &Changes) -> Vec<String> {
        changes
            .put
            .keys()
            .chain(changes.append.keys())
            .chain(changes.remove.iter())
            .cloned()
            .collect()
    }

    /// `sluices-outcomes-are-events-of-its-store`: a decided outcome is
    /// queued for the round's outbox and nothing of its delivery is
    /// written: no `deliveries.jsonl`, live or finished, and no `handed` or
    /// `confirmed` line. Its submission moves to the finished records while
    /// its item stands.
    #[test]
    fn a_branchs_records_hold_no_delivery() {
        let mut line = reading(&[(12, "landed")], &[]);
        line.push_outcome(OutboxItem {
            id: "12:landed".into(),
            submission: 12,
            host: None,
            drive: None,
            refused: false,
            outcome: crate::records::DecidedRecord::Landed {
                landed_as: Rev::new("abc1234"),
                beside: false,
                covered_by: None,
            },
        });
        let queued = line.changes();
        assert_eq!(line.doc.outbox.len(), 1);
        assert!(
            queued.remove.contains(&submission_file(12)),
            "moved while its item stands"
        );
        assert!(
            paths(&queued)
                .iter()
                .all(|p| !p.ends_with("deliveries.jsonl")),
            "{:?}",
            paths(&queued)
        );
        let log = queued
            .append
            .get(LOG_FILE)
            .map(|b| String::from_utf8(b.clone()).unwrap())
            .unwrap_or_default();
        assert!(
            !log.contains("\"handed\"") && !log.contains("\"confirmed\""),
            "{log}"
        );
    }

    /// A `deliveries.jsonl` an earlier sluice left among the branch's live
    /// records, even one of a format no weir reads, is neither read nor
    /// refused: the records read, and a write leaves it as it is.
    #[test]
    fn an_earlier_deliveries_file_is_neither_read_nor_refused() {
        let earlier = b"{\"format\": \"weir-delivery/99\", \"key\": \"12:landed\"}\n".to_vec();
        let files = [
            (
                BRANCH_FILE.to_string(),
                to_document(&BranchDoc::new("main")),
            ),
            (submission_file(12), to_document(&record(12, "queued"))),
            ("deliveries.jsonl".to_string(), earlier),
        ];
        let mut line = Line::load(
            "main",
            Snapshot {
                version: 1,
                files: files.into_iter().collect(),
            },
        )
        .expect("the records read");
        line.sub_mut(12).state = State::Withdrawn;
        let changes = line.changes();
        assert!(!changes.is_empty());
        assert!(
            paths(&changes).iter().all(|p| p != "deliveries.jsonl"),
            "{:?}",
            paths(&changes)
        );
    }

    /// A log an earlier sluice wrote, with its `handed` and `confirmed`
    /// lines, reads still, each line as it was written.
    #[test]
    fn an_earlier_logs_handed_and_confirmed_lines_read() {
        let log = "{\"schema\":\"sluice/log@1\",\"at\":\"2026-11-08T10:02:01Z\",\
                   \"event\":\"handed\",\"id\":12,\"key\":\"12:landed\",\"by\":\"notice\",\
                   \"to\":\"herdr:w1:p2\"}\n\
                   {\"schema\":\"sluice/log@1\",\"at\":\"2026-11-08T10:05:00Z\",\
                   \"event\":\"confirmed\",\"id\":12,\"key\":\"12:landed\",\
                   \"reader\":\"unit/a\",\"by\":\"confirm\"}\n";
        let snapshot = Snapshot {
            version: 1,
            files: [(LOG_FILE.to_string(), log.as_bytes().to_vec())]
                .into_iter()
                .collect(),
        };
        let events: Vec<Event> = Line::read_log(&snapshot)
            .expect("the log reads")
            .into_iter()
            .map(|l| l.event)
            .collect();
        assert_eq!(
            events,
            [
                Event::Handed {
                    id: 12,
                    key: "12:landed".into(),
                    by: "notice".into(),
                    to: "herdr:w1:p2".into(),
                },
                Event::Confirmed {
                    id: 12,
                    key: "12:landed".into(),
                    reader: "unit/a".into(),
                    by: "confirm".into(),
                },
            ]
        );
    }

    /// satisfies: `a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`:
    /// a hold keeps the entries it holds and each queued after one of them,
    /// directly or through another; one out of the queue and one that waits
    /// on neither are not kept.
    #[test]
    fn a_hold_keeps_what_is_queued_after_its_entries() {
        let mut line = reading(
            &[
                (1, "waiting"),
                (2, "queued"),
                (3, "queued"),
                (4, "queued"),
                (5, "withdrawn"),
                (6, "queued"),
            ],
            &[],
        );
        assert!(line.kept_by_hold().is_empty(), "no hold stands");
        line.sub_mut(2).after = vec![1];
        line.sub_mut(3).after = vec![2];
        line.sub_mut(5).after = vec![1];
        line.sub_mut(6).after = vec![4];
        line.doc.key_held = Some(crate::records::KeyHold {
            check: "a:test".into(),
            file: "a/settings".into(),
            why: "a:test: a/settings is not in the tree".into(),
            at: Rev::new("b"),
            ids: vec![1],
            since: "2026-12-22T10:15:00Z".into(),
            told: Vec::new(),
        });
        assert_eq!(
            line.kept_by_hold().into_iter().collect::<Vec<_>>(),
            [1, 2, 3]
        );
    }

    /// `a-crash-a-restart-or-a-new-lead-drops-nothing-that-the-store-recorded@0526831bc14f`:
    /// an outcome stays owed until its delivery stands, however many are.
    #[test]
    fn no_owed_outcome_is_dropped_for_a_newer_one() {
        let mut line = Line::load("main", Snapshot::default()).unwrap();
        for n in 1..=300 {
            line.push_outcome(OutboxItem {
                id: format!("{n}:landed"),
                submission: n,
                host: None,
                drive: None,
                refused: false,
                outcome: crate::records::DecidedRecord::Landed {
                    landed_as: sluice_seams::Rev::new("b1"),
                    beside: false,
                    covered_by: None,
                },
            });
        }
        assert_eq!(line.doc.outbox.len(), 300);
    }
}
