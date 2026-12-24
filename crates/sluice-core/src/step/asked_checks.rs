//! The last step of a round: the checks asked for at landed revisions
//! (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`).
//! It comes after everything the round does for the queue, and what stops
//! it stops nothing of the queue's.

use super::*;
use crate::asked::{asked_on, chains, ReadFrom, Standing};
use crate::records::AskedChecks;

impl Sluice<'_> {
    /// `act`, an asked run's part of a round, whose failure is its own: it
    /// is logged and fails no round. Only a process stopped part way ends
    /// the round too.
    fn aside<T>(&self, branch: &str, act: impl FnOnce() -> Result<T>) -> Result<Option<T>> {
        match act() {
            Ok(done) => Ok(Some(done)),
            Err(e) if sluice_seams::stopped(&e) => Err(e),
            Err(e) => {
                warn!(
                    sluice.branch = branch,
                    "a round's step of the checks asked for failed: {e:#}"
                );
                Ok(None)
            }
        }
    }

    /// The lead's step for the checks asked for at the revisions of
    /// `branch`: what their runs came to is read, what an ask or a run with
    /// no result still wants is opened, and each open run is claimed or
    /// given to a pool, where the queue left room. `lapses` is whether a
    /// claim of another host may lapse in this round. Its error is kept with
    /// each ask it left standing, until a round takes the step whole.
    pub(super) fn asked_step(
        &self,
        branch: &str,
        lapses: bool,
        releases: &mut Releases,
    ) -> Result<()> {
        let line = self.read_line(branch)?;
        let left = |a: &AskedChecks| !a.ended() || a.published;
        // What a moving queue holds is carried as it stands.
        let moving = line
            .home
            .as_ref()
            .is_some_and(|h| h.state == HomeState::Moving);
        if moving || !line.doc.asked.iter().any(left) {
            return Ok(());
        }
        let _span = info_span!("sluice.asked").entered();
        let mut failed = None;
        let stepped = self.aside(branch, || {
            let stepped = self.step_asked(branch, lapses, releases);
            failed = stepped.as_ref().err().map(|e| capped(&format!("{e:#}")));
            stepped
        })?;
        if stepped.is_some() {
            return Ok(());
        }
        // A note that cannot be written is one more failure of the step.
        self.aside(branch, || {
            self.update(branch, |l| {
                for a in l.doc.asked.iter_mut().filter(|a| !a.ended()) {
                    a.error.clone_from(&failed);
                }
                Ok(())
            })
        })?;
        Ok(())
    }

    fn step_asked(&self, branch: &str, lapses: bool, releases: &mut Releases) -> Result<()> {
        let Some(base) = self.read_line(branch)?.doc.base else {
            return Ok(());
        };
        let Some(policy) = self.policy_at(&base)? else {
            return Ok(());
        };
        let rules = self.gate(branch, &base)?;
        let home = self.home_system(&base)?;
        let home = home.as_deref();
        let listed = self.key_listed(branch, &base, &rules)?;
        let unmet = Unmet::of(policy.limits.clone());
        let pools = match rules.signed {
            true => policy.pools.clone(),
            false => Vec::new(),
        };
        self.fetch_asked(branch)?;
        let mut parts = Parts::new();
        self.update(branch, |line| {
            // Room held for a write that was refused goes back.
            parts.clear();
            let now = self.now();
            for a in &mut line.doc.asked {
                a.error = None;
            }
            for c in line.owners_at_work(true).collect::<Vec<_>>() {
                self.poll_runs(line, &c, &rules, &policy.limits, &pools, home, lapses, &now)?;
            }
            self.follow_asked(line, &now);
            self.open_asked(line, &rules, home, &now)?;
            // Open to claims only once every host can fetch it
            // (`a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`).
            for a in &mut line.doc.asked {
                let going = a.runs.iter().any(|r| !r.state.done());
                if rules.signed && going && !a.published {
                    let state = &self.seams.state;
                    state.publish_candidate(branch, &a.id, &a.revision)?;
                    a.published = true;
                }
            }
            // Marked by whether a machine may take it, for its answer and
            // for whether it keeps the branch busy. Under no limit: it
            // waits until one may.
            for c in line.owners_at_work(true).collect::<Vec<_>>() {
                for (i, r) in c.runs.iter().enumerate() {
                    if r.state != RunState::Open {
                        continue;
                    }
                    let run = c.placed(i);
                    let may =
                        self.takeable(&c.runs, &run, home, &rules, listed, &unmet, &pools, &now)?;
                    let x = line.owner_mut(&c.id).expect("the run's owner");
                    x.runs[i].no_executor = !may;
                }
            }
            if !releases.left {
                while let Some((place, part)) =
                    self.claim_asked(line, home, &rules, listed, &unmet, &now)?
                {
                    parts.insert(place, part);
                }
            }
            // A run this host turned down for what it lacks says so, for the
            // answer and the pools.
            self.note_declined(line, &rules, home, listed, &unmet, &now);
            let open = line.owners_at_work(true).flat_map(unclaimed).collect();
            self.launch_on_pools(line, &rules, home, listed, &unmet, open, &now)?;
            // What no run is left to be made of is published no more.
            for a in &mut line.doc.asked {
                let done = a.runs.iter().all(|r| r.state.done())
                    && !a.checks.iter().any(|c| c.wanted)
                    && chains(&a.runs).iter().all(|chain| a.left(chain).is_empty());
                if a.published && done {
                    self.seams.state.unpublish_candidate(branch, &a.id)?;
                    a.published = false;
                }
            }
            line.doc.prune_asked();
            self.keep_lead(line, &now);
            Ok(())
        })?;
        if !releases.left {
            self.perform_starts(branch, RunKind::Asked, Some(&unmet), parts, releases)?;
        }
        self.perform_dispatches(branch, true)
    }

    /// A run after each one that ended with checks left with no result,
    /// holding those alone.
    fn follow_asked(&self, line: &mut Line, now: &str) {
        let mut follow = Vec::new();
        for a in &line.doc.asked {
            for chain in chains(&a.runs) {
                let last = *chain.last().expect("a chain holds a run");
                let left = a.left(&chain);
                if !a.runs[last].state.done() || left.is_empty() {
                    continue;
                }
                let unproven = a.runs[last]
                    .ended
                    .as_ref()
                    .is_some_and(|e| e.outcomes.values().any(|o| *o == CheckOutcome::Unproven));
                follow.push((a.id.clone(), (last, left, unproven)));
            }
        }
        for (id, run) in follow {
            self.follow_up(line, &id, &[run], now);
        }
    }

    /// The runs each ask wants, opened, their revision not yet published: for each check and each system the
    /// policy asks it on where no run holds it and no result answers it, in
    /// runs grouped by place and system as a combination's are.
    fn open_asked(
        &self,
        line: &mut Line,
        rules: &Rules,
        home: Option<&str>,
        now: &str,
    ) -> Result<()> {
        for n in 0..line.doc.asked.len() {
            let entry = line.doc.asked[n].clone();
            if !entry.checks.iter().any(|c| c.wanted) {
                continue;
            }
            let results = self.asked_results(&line.branch, &entry.revision)?;
            let from = ReadFrom {
                branch: &line.branch,
                rules,
                home,
                revision: &entry.revision,
                results: &results,
                entry: Some(&entry),
                host: &self.peer.name,
            };
            type Lacking = (BTreeMap<String, Vec<String>>, Vec<String>);
            let mut groups: BTreeMap<Option<BTreeSet<CheckPlace>>, Lacking> = BTreeMap::new();
            for c in entry.checks.iter().filter(|c| c.wanted) {
                for system in asked_on(rules, &c.check) {
                    if !matches!(
                        from.standing(&c.check, &c.tasks, system),
                        Standing::Unanswered(_)
                    ) {
                        continue;
                    }
                    let (by, any) = groups.entry(rules.places_of(&c.check)).or_default();
                    match system {
                        Some(s) => by.entry(s.to_string()).or_default().push(c.check.clone()),
                        None => any.push(c.check.clone()),
                    }
                }
            }
            let opened: Vec<SystemRun> = groups
                .into_values()
                .flat_map(|(by, any)| system_runs(home, by, any))
                .map(|r| SystemRun {
                    opened: Some(now.to_string()),
                    ..r
                })
                .collect();
            let revision = entry.revision.clone();
            let a = &mut line.doc.asked[n];
            for c in &mut a.checks {
                c.wanted = false;
            }
            if opened.is_empty() {
                continue;
            }
            // Runs in a row are counted from an ask that found none going.
            if a.runs.iter().all(|r| r.state.done()) {
                a.not_run_runs = 0;
            }
            let first = a.runs.len();
            let systems: Vec<Option<String>> = opened.iter().map(|r| r.system.clone()).collect();
            a.runs.extend(opened);
            for (i, system) in systems.into_iter().enumerate() {
                line.log(
                    now,
                    Event::Opened {
                        combination: revision.clone(),
                        system,
                        run: first + i,
                    },
                );
            }
        }
        Ok(())
    }

    /// The revisions with an open asked run brought here where this host
    /// lacks one, in one ask.
    fn fetch_asked(&self, branch: &str) -> Result<()> {
        let line = self.read_line(branch)?;
        let open: Vec<(RunOwner, usize)> = line.owners_at_work(true).flat_map(unclaimed).collect();
        if self.lacks_any(open.iter().map(|(c, _)| &c.revision))? {
            self.seams.state.fetch_work(branch)?;
        }
        Ok(())
    }

    /// The first open asked run this host may take, claimed with its part of
    /// the host's room, by its place; `None` where there is none, where a
    /// combination's run waits that this host may take, or where the queue
    /// and the sessions leave no room for it.
    fn claim_asked(
        &self,
        line: &mut Line,
        home: Option<&str>,
        rules: &Rules,
        listed: bool,
        unmet: &Unmet,
        now: &str,
    ) -> Result<Option<(String, Part)>> {
        let mine = |asked: bool, runs: &[SystemRun], run: &SystemRun| {
            self.claimable(line, asked, runs, run, home, rules, listed, unmet, now)
        };
        if line
            .owners_at_work(false)
            .flat_map(unclaimed)
            .any(|(c, i)| mine(false, &c.runs, &c.runs[i]))
        {
            return Ok(None);
        }
        let next = line
            .owners_at_work(true)
            .flat_map(unclaimed)
            .find(|(c, i)| mine(true, &c.runs, &c.placed(*i)));
        let Some((c, i)) = next else {
            return Ok(None);
        };
        let cost = rules.cost_of(&given_checks(&c.placed(i), rules));
        let branch = line.branch.clone();
        let Some(part) = self.seams.tests.hold(RunKind::Asked, &branch, &cost)? else {
            return Ok(None);
        };
        let place = self.next_place(line);
        let x = line.owner_mut(&c.id).expect("the run's owner");
        let r = &mut x.runs[i];
        r.state = RunState::Claimed;
        r.place = Some(place.clone());
        r.claim = rules.signed.then(|| Claim::new(&self.peer.name, now));
        r.declined.remove(&self.peer.name);
        let system = r.system.clone();
        let combination = x.revision.clone();
        line.log(
            now,
            Event::Claimed {
                combination,
                system,
                host: self.peer.name.clone(),
                unanswered: None,
            },
        );
        Ok(Some((place, part)))
    }

    /// An instance that does not keep `branch`, after what it does for the
    /// queue: it claims and starts the asked runs open to it, where the
    /// queue left room.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn execute_asked(
        &self,
        branch: &str,
        rules: &Rules,
        home: Option<&str>,
        listed: bool,
        unmet: &Unmet,
        releases: &mut Releases,
    ) -> Result<()> {
        if self.read_line(branch)?.doc.asked.iter().all(|a| a.ended()) {
            return Ok(());
        }
        self.aside(branch, || {
            self.fetch_asked(branch)?;
            let mut parts = Parts::new();
            loop {
                let mut claimed = None;
                self.update(branch, |line| {
                    let now = self.now();
                    claimed = None;
                    claimed = self.claim_asked(line, home, rules, listed, unmet, &now)?;
                    Ok(())
                })?;
                let Some((place, part)) = claimed else {
                    break;
                };
                parts.insert(place, part);
            }
            if self.declines(rules, listed, unmet).is_some() {
                self.update(branch, |line| {
                    let now = self.now();
                    self.note_declined(line, rules, home, listed, unmet, &now);
                    Ok(())
                })?;
            }
            self.perform_starts(branch, RunKind::Asked, Some(unmet), parts, releases)
        })?;
        Ok(())
    }

    /// This host's asked runs that ended, reported while its claim holds, as
    /// a round reports the queue's.
    pub(super) fn report_asked(
        &self,
        branch: &str,
        tip: &Rev,
        rules: &Rules,
        home: Option<&str>,
        limits: &Limits,
    ) -> Result<()> {
        self.aside(branch, || {
            self.report_mine(branch, true, tip, rules, home, limits)
        })?;
        Ok(())
    }
}
