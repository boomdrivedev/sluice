//! The last step of a round: the checks asked for at landed revisions
//! (`sluice-runs-named-checks-at-a-landed-revision-when-asked@b46bad36b85c`).
//! It comes after everything the round does for the queue, and what stops
//! it stops nothing of the queue's.

use super::*;
use crate::asked::chains;
use crate::machine::asks;
use crate::machine::log::held::claim_waits;
use crate::records::AskedChecks;
use crate::turns::OrWaits;

/// Whether run `i` of the ask `id` is of the branch's own list alone, which
/// `rules` names none of it any more: no machine takes it.
fn dropped(line: &Line, id: &str, i: usize, rules: &Rules) -> bool {
    let mut asked = line.doc.asked.iter();
    asked.any(|a| a.id == id && a.is_dropped(i, &rules.after_merge))
}

impl Sluice<'_> {
    /// `act`, an asked run's part of a round, whose failure is its own: it
    /// is logged and fails no round. Only a process stopped part way ends
    /// the round too.
    pub(super) fn aside<T>(
        &self,
        branch: &str,
        act: impl FnOnce() -> Result<T>,
    ) -> Result<Option<T>> {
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
        self.ask_list(branch)?;
        let line = self.read_line(branch)?;
        let left = |a: &AskedChecks| !a.ended();
        if !line.doc.asked.iter().any(left) {
            return Ok(());
        }
        let _span = info_span!("sluice.asked").entered();
        let mut failed = None;
        let stepped = self.aside(branch, || {
            let stepped = self.step_asked(branch, lapses, releases);
            failed = stepped
                .as_ref()
                .err()
                .map(|e| Words::of(&capped(&format!("{e:#}"))));
            stepped
        })?;
        if stepped.is_some() {
            return Ok(());
        }
        // A note that cannot be written is one more failure of the step.
        self.aside(branch, || {
            self.update(branch, |l| {
                let stepped = asks::AsksStepped {
                    failed: failed.clone(),
                };
                self.settle(l, &self.now(), Request::AsksStepped(stepped))
                    .or_waits()?;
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
            let stepped = asks::AsksStepped { failed: None };
            self.settle(line, &now, Request::AsksStepped(stepped))
                .or_waits()?;
            for c in line.owners_at_work(true).collect::<Vec<_>>() {
                self.poll_runs(line, &c, &rules, &policy.limits, &pools, home, lapses, &now)
                    .or_waits()?;
            }
            self.settle(line, &now, Request::FollowAsked).or_waits()?;
            self.open_asked(line, &rules, home, &now)?;
            // Open to claims only once every host can fetch it
            // (`a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them`).
            for a in &line.doc.asked {
                let going = a.runs.iter().any(|r| !r.state.done());
                if rules.signed && going {
                    self.push_combination(branch, &a.id, &a.revision)?;
                }
            }
            // Marked by whether a machine may take it, for its answer and
            // for whether it keeps the branch busy. Under no limit: it
            // waits until one may.
            for c in line.owners_at_work(true).collect::<Vec<_>>() {
                let mut open = BTreeMap::new();
                for (i, r) in c.runs.iter().enumerate() {
                    if r.state == RunState::Open {
                        let run = c.placed(i);
                        let may = !dropped(line, &c.id, i, &rules)
                            && self.takeable(
                                branch, &c, &run, home, &rules, listed, &unmet, &pools, &now,
                            )?;
                        open.insert(i, may);
                    }
                }
                let look = runs::Look {
                    gate: self.gate_at(line, &rules, home)?,
                    owner: c.id.clone(),
                    takeable: open,
                };
                self.settle(line, &now, Request::Look(look)).or_waits()?;
            }
            if !releases.bars() {
                while let Some((place, part)) =
                    self.claim_asked(line, home, &rules, listed, &unmet, &now)?
                {
                    parts.insert(place, part);
                }
            }
            // A run this host turned down for what it lacks says so, for the
            // answer and the pools.
            self.note_declined(line, &rules, home, listed, &unmet, &now)?;
            let open = line.owners_at_work(true).flat_map(unclaimed);
            let open = open.filter(|(c, i)| !dropped(line, &c.id, *i, &rules));
            let open = open.collect();
            self.launch_on_pools(line, &rules, home, listed, &unmet, open, &now)?;
            // What no run is left to be made of is published no more.
            for a in line.doc.asked.iter().filter(|_| rules.signed) {
                let done = a.runs.iter().all(|r| r.state.done())
                    && !a.checks.iter().any(|c| c.wanted)
                    && chains(&a.runs).iter().all(|chain| a.left(chain).is_empty());
                if done {
                    self.seams.state.unpublish_candidate(branch, &a.id)?;
                }
            }
            Ok(())
        })?;
        if !releases.bars() {
            self.perform_starts(branch, RunKind::Asked, Some(&unmet), parts, releases)?;
        }
        self.perform_dispatches(branch, true)
    }

    /// The runs each ask wants, opened, their revision not yet published
    /// ([`asks::OpenAsked`]).
    fn open_asked(
        &self,
        line: &mut Line,
        rules: &Rules,
        home: Option<&str>,
        now: &str,
    ) -> Result<()> {
        let wanted: Vec<(String, Rev, bool)> = line
            .doc
            .asked
            .iter()
            .filter(|a| a.checks.iter().any(|c| c.wanted))
            .map(|a| (a.id.clone(), a.revision.clone(), a.again))
            .collect();
        for (ask, revision, again) in wanted {
            let open = asks::OpenAsked {
                gate: self.gate_at(line, rules, home)?,
                ask,
                results: self.asked_results(&line.branch, &revision, again)?,
            };
            self.settle(line, now, Request::OpenAsked(open))
                .or_waits()?;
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
        let mine = |asked: bool, c: &RunOwner, run: &SystemRun| {
            self.claimable(line, asked, c, run, home, rules, listed, unmet, now)
        };
        if line
            .owners_at_work(false)
            .flat_map(unclaimed)
            .any(|(c, i)| mine(false, &c, &c.runs[i]))
        {
            return Ok(None);
        }
        let next = line
            .owners_at_work(true)
            .flat_map(unclaimed)
            .find(|(c, i)| {
                !dropped(line, &c.id, *i, rules)
                    && !claim_waits(line, &run_ref(&c.id, *i), now)
                    && mine(true, c, &c.placed(*i))
            });
        let Some((c, i)) = next else {
            return Ok(None);
        };
        let cost = rules.cost_of(&given_checks(&c, &c.placed(i), rules));
        let branch = line.branch.clone();
        let Some(part) = self.seams.tests.hold(RunKind::Asked, &branch, &cost)? else {
            return Ok(None);
        };
        let claim = runs::Claim {
            rules: rules.clone(),
            run: run_ref(&c.id, i),
            by: By::Host(self.claimer(home, listed)),
            every_check: false,
        };
        if self
            .settle(line, now, Request::Claim(claim))
            .or_waits()?
            .is_none()
        {
            return Ok(None);
        }
        Ok(place_in(line, &c.id, i).map(|place| (place, part)))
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
                    self.note_declined(line, rules, home, listed, unmet, &now)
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
