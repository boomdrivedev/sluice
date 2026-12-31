//! The settings check of a round: each combination's own settings read
//! before its checks run, what its refusal is read as, and the branch that
//! already names a check nothing gives
//! (`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check`).

use std::collections::BTreeSet;

use anyhow::Result;
use sluice_seams::{Formed, Listed, Listing, Rev, SettingsRefusal, SettingsRefused, StartFailed};
use tracing::{info, warn};

use super::{failed_step, passes_through, run_ref, warn_unstarted, Releases};
use crate::line::{Line, RunOwner};
use crate::machine::forming::Gate;
use crate::machine::holds::{self, Tree};
use crate::machine::runs::{End, Hold, How};
use crate::machine::Request;
use crate::policy::{Policy, Rules};
use crate::records::HeldEntry;
use crate::records::{Candidate, CandidateState, SystemRun};
use crate::settings::{gate_entries, unread_keys, GateEntry, SettingsRead};
use crate::turns::OrWaits;
use crate::{start_failures, Sluice};

/// What a candidate's settings say of the runs it is about to open.
pub(super) enum GateRead {
    /// They can be read, and nothing gives these of the branch's checks,
    /// which its own policy drops.
    Asked(Vec<String>),
    /// The tree fails the settings check.
    Refused(Vec<SettingsRefusal>),
    /// The task runner could not be started here: no run of it opens this
    /// round, and the next reads it again.
    Waits,
}

impl Sluice<'_> {
    /// The settings of a candidate's tree, at `rev`, before runs of it open
    /// under the gate `rules`. The task runner is asked only for the checks
    /// of the gate that the combination's own policy drops for the branch.
    pub(super) fn read_gate(
        &self,
        line: &mut Line,
        rev: &Rev,
        rules: &Rules,
        now: &str,
    ) -> Result<GateRead> {
        let settings = match self.settings_at(&line.branch, rev, line.doc.base.as_ref(), None)? {
            SettingsRead::Refused(why) => return Ok(GateRead::Refused(why)),
            SettingsRead::Read(settings) => settings,
        };
        let own = settings.policy.rules_for(&line.branch)?;
        let read = |line: &mut Line, gate| {
            self.read_again(line, now)?;
            Ok(gate)
        };
        let dropped: Vec<String> = rules
            .require
            .iter()
            .filter(|check| own.is_none_or(|own| !own.require.contains(check)))
            .cloned()
            .collect();
        if dropped.is_empty() {
            return Ok(GateRead::Asked(Vec::new()));
        }
        let listing = Listing {
            entries: dropped,
            tests: settings.policy.tests.clone(),
        };
        match self.listed_at(rev, &listing) {
            Ok(Listed::Given { missing }) => read(line, GateRead::Asked(missing)),
            Ok(Listed::NotAsked) => read(line, GateRead::Asked(Vec::new())),
            Ok(Listed::Refused(words)) => {
                let refused = settings.refusals(&SettingsRefused::Refused(words));
                read(line, GateRead::Refused(refused))
            }
            Err(e) if passes_through(&e) => Err(e),
            Err(e) => {
                self.note_unread(line, &e, now)?;
                Ok(GateRead::Waits)
            }
        }
    }

    /// A tree's tasks were listed on this host, so the readings it could
    /// not make before are over ([`Sluice::note_unread`]).
    fn read_again(&self, line: &mut Line, now: &str) -> Result<()> {
        let listing = holds::Listing { failed: None };
        self.settle(line, now, Request::Listing(listing))
            .or_waits()?;
        Ok(())
    }

    /// The task runner could not be started on this host to list a tree's
    /// tasks: kept as any start that failed is, blaming nobody
    /// (`a-run-whose-gate-never-started-blames-no-one`), but with no wait
    /// begun, since no run was tried and the next round reads it again.
    fn note_unread(&self, line: &mut Line, e: &anyhow::Error, now: &str) -> Result<()> {
        let failed = failed_step(e);
        let host = &self.peer.name;
        warn!(
            sluice.branch = %line.branch,
            sluice.host = %host,
            "a combination's tasks could not be listed on {host}; it is read again \
             at the next round: {}",
            failed.words
        );
        let listing = holds::Listing {
            failed: Some(failed),
        };
        self.settle(line, now, Request::Listing(listing))
            .or_waits()?;
        Ok(())
    }

    /// Read the settings of each candidate `open` names before a run of it
    /// opens: one whose tree fails the settings check is written failed,
    /// or waiting on the branch, with no run opened and no checkout made;
    /// one whose reading must wait is added to `waits`. Whether any was
    /// written so, after which the chain is arranged again.
    pub(super) fn read_opening(
        &self,
        line: &mut Line,
        gate: &Gate,
        open: &[String],
        waits: &mut BTreeSet<String>,
        now: &str,
    ) -> Result<bool> {
        let mut refused = false;
        for id in open {
            if waits.contains(id) {
                continue;
            }
            let rev = line
                .candidate(id)
                .expect("a chain's candidate")
                .revision
                .clone();
            match self.read_gate(line, &rev, &gate.rules, now)? {
                GateRead::Asked(none) => {
                    let read = holds::Read {
                        gate: gate.clone(),
                        combination: id.clone(),
                        found: holds::Found::Dropped(none),
                    };
                    let read = self.settle(line, now, Request::TreeRead(read));
                    if read.or_waits()?.is_none() {
                        waits.insert(id.clone());
                    }
                }
                GateRead::Refused(why) => match self.refuse(line, gate, id, why, now)? {
                    true => refused = true,
                    false => {
                        waits.insert(id.clone());
                    }
                },
                GateRead::Waits => {
                    waits.insert(id.clone());
                }
            }
        }
        Ok(refused)
    }

    /// Candidate `id`, whose tree the settings check refuses for `why`,
    /// written failed, its newest submission to be blamed as for any failed
    /// candidate; or not passed, blaming nobody, where the branch's own
    /// revision has each fault already. Whether it was written: not where
    /// the branch's own tasks could not be read here, nor where the store
    /// refused it.
    pub(super) fn refuse(
        &self,
        line: &mut Line,
        gate: &Gate,
        id: &str,
        why: Vec<SettingsRefusal>,
        now: &str,
    ) -> Result<bool> {
        let c = line.candidate(id).expect("a read candidate").clone();
        match self.judge_refused(line, &c, why, now)? {
            Some(tree) => self.fails(line, gate, &c, tree, now),
            None => Ok(false),
        }
    }

    /// Candidate `c` written failed for `why`, a fault of its own work that
    /// the branch's own tree is not read for. Whether it was written.
    pub(crate) fn refuse_own(
        &self,
        line: &mut Line,
        gate: &Gate,
        c: &Candidate,
        why: Vec<SettingsRefusal>,
        now: &str,
    ) -> Result<bool> {
        self.fails(line, gate, c, Tree::Refused(why), now)
    }

    /// Candidate `c`, whose tree the settings check fails as `tree` says,
    /// written so. Not where the store refused it.
    fn fails(
        &self,
        line: &mut Line,
        gate: &Gate,
        c: &Candidate,
        tree: Tree,
        now: &str,
    ) -> Result<bool> {
        let outcome = match &tree {
            Tree::Refused(_) => "failed",
            Tree::Held { .. } => "not-passed",
        };
        let read = holds::Read {
            gate: gate.clone(),
            combination: c.id.clone(),
            found: holds::Found::Fails(tree),
        };
        if self
            .settle(line, now, Request::TreeRead(read))
            .or_waits()?
            .is_none()
        {
            return Ok(false);
        }
        if !c.runs.is_empty() {
            self.seams.state.unpublish_candidate(&line.branch, &c.id)?;
        }
        info!(
            monotonic_counter.sluice.verdicts = 1u64,
            sluice.repository = self.peer.repository.as_str(),
            sluice.branch = %line.branch,
            sluice.outcome = outcome,
        );
        Ok(true)
    }

    /// Whether a run of candidate `c`, no check of which its combination can
    /// change, may end with no job started for it: a job's start makes
    /// the settings check, so this host makes it in its place. A tree that
    /// fails it is judged at once, since no claim of the run can end it;
    /// where the runner could not be started the run stays open, read again
    /// at the next round.
    pub(super) fn passes_unrun(
        &self,
        line: &mut Line,
        c: &RunOwner,
        gate: &Gate,
        now: &str,
    ) -> Result<bool> {
        match self.refusals_at(&line.branch, &c.revision, line.doc.base.as_ref()) {
            Ok(why) if why.is_empty() => {
                self.read_again(line, now)?;
                Ok(true)
            }
            Ok(why) => {
                self.read_again(line, now)?;
                if line.candidate(&c.id).is_some() {
                    self.refuse(line, gate, &c.id, why, now)?;
                }
                Ok(false)
            }
            Err(e) if passes_through(&e) => Err(e),
            Err(e) => {
                self.note_unread(line, &e, now)?;
                Ok(false)
            }
        }
    }

    /// Run `i` of combination `c`, claimed by the pool `pool` by `claim`,
    /// whose tree gives the pool's machine no setup, for `why`: ended by the
    /// settings check with no job started
    /// (`a-pool-names-the-setup-of-its-machines@6ba3a963658c`). A tree that
    /// this sluice refuses, as where one that knew its setup opened the run,
    /// is refused in those words, so a fault the branch has too is known for
    /// it; any other names no such pool. Where the branch's own fault makes
    /// that pool unusable ([`Sluice::unusable_pools`]), the run ends with no
    /// outcome and blames no one, its follow-up open for a host.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn refused_dispatch(
        &self,
        branch: &str,
        c: &RunOwner,
        i: usize,
        claim: &str,
        pool: &str,
        why: String,
        rules: &Rules,
    ) -> Result<()> {
        let base = self.read_line(branch)?.doc.base.clone();
        let read = self.settings_at(branch, &c.revision, base.as_ref(), None)?;
        let unusable = match (&base, &read) {
            (Some(base), SettingsRead::Read(_)) => match self.policy_at(base)? {
                Some(policy) => self.unusable_pools(branch, &policy, c)?.contains(pool),
                None => false,
            },
            _ => false,
        };
        let refused = match read {
            SettingsRead::Refused(refused) => refused,
            SettingsRead::Read(_) => vec![self.gives_no_setup(pool, why.clone())],
        };
        let end = End {
            run: run_ref(&c.id, i),
            hold: Hold::Claimed(claim.into()),
            rules: rules.clone(),
            left: false,
            how: match unusable {
                true => How::Unusable(format!("could not start: {why}")),
                false => How::Refused(refused),
            },
        };
        self.update(branch, |l| {
            self.end_in(l, &self.now(), end.clone())?;
            Ok(())
        })
    }

    /// The refusal of a tree that gives the machines of `pool` no setup, for
    /// `why`.
    fn gives_no_setup(&self, pool: &str, why: String) -> SettingsRefusal {
        SettingsRefusal {
            file: crate::policy::POLICY_PATH.into(),
            entry: Some(format!("[pools.{pool}]")),
            why,
            sluice: self.peer.version.clone(),
            ..SettingsRefusal::default()
        }
    }

    /// What the tree of `c` lacks for the pools that had its refused runs: a
    /// tree that passes the settings check can still name no setup for one,
    /// as where it renames that pool ([`Sluice::refused_dispatch`]).
    fn lacks_setups(&self, line: &Line, c: &Candidate) -> Result<Vec<SettingsRefusal>> {
        let Some(base) = &line.doc.base else {
            return Ok(Vec::new());
        };
        let Some(policy) = self.policy_at(base)? else {
            return Ok(Vec::new());
        };
        let mut lacks = Vec::new();
        for i in holds::to_confirm(&RunOwner::from(c)) {
            let pool = c.runs[i].holder().and_then(|by| by.strip_prefix("pool/"));
            let pool = pool.and_then(|by| by.split('/').next());
            let known = |p: &&crate::policy::Pool| Some(p.name.as_str()) == pool;
            // A pool of hosts has no setup.
            let Some(pool) = policy.pools.iter().find(known) else {
                continue;
            };
            if !pool.starts_jobs() {
                continue;
            }
            if let Err(why) = self.setup_at(&c.revision, &pool.name)? {
                let refusal = self.gives_no_setup(&pool.name, why);
                if !lacks.contains(&refusal) {
                    lacks.push(refusal);
                }
            }
        }
        Ok(lacks)
    }

    /// The pools of `policy`, the branch's own, that its own fault makes
    /// unusable for the runs of `c`: each whose setup there sluice does not
    /// know, where the tree of `c` gives that pool no setup either, as one
    /// that mends the branch by removing or renaming the pool. Such a run
    /// waits for a host that may take it, and blames no one.
    pub(super) fn unusable_pools(
        &self,
        branch: &str,
        policy: &Policy,
        c: &RunOwner,
    ) -> Result<BTreeSet<String>> {
        let mut unusable = BTreeSet::new();
        if c.asked() || policy.faults.is_empty() {
            return Ok(unusable);
        }
        for pool in &policy.pools {
            if !policy.setup_unread(&pool.name) {
                continue;
            }
            self.fetch_lacking(branch, c)?;
            if self.setup_at(&c.revision, &pool.name)?.is_err() {
                unusable.insert(pool.name.clone());
            }
        }
        Ok(unusable)
    }

    /// Run `i` of candidate `c`, claimed into `place`, whose tree fails the
    /// settings check for `why`: ended failed by it alone, so nothing is
    /// recorded under any check's key, and its checkout, where one was
    /// made, released once that end is written.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn refused_run(
        &self,
        branch: &str,
        rules: &Rules,
        c: &RunOwner,
        i: usize,
        place: &str,
        why: &[SettingsRefusal],
        releases: &mut Releases,
    ) -> Result<()> {
        let how = How::Refused(why.to_vec());
        self.end_placed(branch, rules, &c.id, i, place, how, releases)?;
        Ok(())
    }

    /// The tree of candidate `id`, read here where a run of it ended for a
    /// refusal of the settings check, whichever host or pool's job made it:
    /// its end holds the words alone. A tree that this host refuses too is
    /// judged for what it reads. Otherwise the tree has no fault, and what
    /// refused it is outside the tree, as an older sluice in the job that
    /// does not know a setup: the run is one that could not start, which
    /// blames no one, and the run that follows it says so
    /// (`a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`).
    /// Whether the candidate may be judged by the ends of its runs: not where
    /// this host could not read its tree, its runner not started, nor where
    /// the store refused the verdict. The next round reads it again.
    pub(super) fn confirm_refusals(
        &self,
        line: &mut Line,
        id: &str,
        gate: &Gate,
        now: &str,
    ) -> Result<bool> {
        // The reading of its runs can end it.
        let Some(c) = line.candidate(id).cloned() else {
            return Ok(true);
        };
        if holds::to_confirm(&RunOwner::from(&c)).is_empty() {
            return Ok(true);
        }
        let refused = match self.refusals_at(&line.branch, &c.revision, line.doc.base.as_ref()) {
            Ok(refused) => refused,
            Err(e) if passes_through(&e) => return Err(e),
            Err(e) => {
                self.note_unread(line, &e, now)?;
                return Ok(false);
            }
        };
        self.read_again(line, now)?;
        let refused = match refused.is_empty() {
            true => self.lacks_setups(line, &c)?,
            false => refused,
        };
        if refused.is_empty() {
            warn_refused_elsewhere(line, &c);
            return Ok(true);
        }
        // Beside a check that failed on its own, the tree is no fault of the
        // branch's that keeps the work waiting.
        let cut = |r: &SystemRun| r.ended.as_ref().is_some_and(|e| e.timed_out);
        match c.failed.is_empty() && !c.runs.iter().any(cut) {
            true => self.refuse(line, gate, id, refused, now),
            false => self.fails(line, gate, &c, Tree::Refused(refused), now),
        }
    }

    /// What the settings check refuses in the tree `rev` holds, by both of
    /// its readings, on a branch whose current revision is `own`; empty
    /// where it passes. An error where the runner could not be started.
    fn refusals_at(
        &self,
        branch: &str,
        rev: &Rev,
        own: Option<&Rev>,
    ) -> Result<Vec<SettingsRefusal>> {
        let settings = match self.settings_at(branch, rev, own, None)? {
            SettingsRead::Refused(why) => return Ok(why),
            SettingsRead::Read(settings) => settings,
        };
        let Some(listing) = settings.listing() else {
            return Ok(Vec::new());
        };
        Ok(match self.listed_at(rev, &listing)?.refused() {
            Some(refused) => settings.refusals(&refused),
            None => Vec::new(),
        })
    }

    /// `refused`, what the settings check refuses in a tree, parted: what is
    /// the tree's own, and the checks nothing gives that a gate of the
    /// policy at the branch's revision `tip` requires under the same
    /// pattern and that no task of the branch's own tree gives either, a
    /// runner that refuses to list the branch's tasks giving none, with the
    /// keys of that policy that sluice cannot read for the same reason. The
    /// runner is asked at `tip` only where such a gate requires one.
    pub(crate) fn part_refusals(
        &self,
        tip: &Rev,
        refused: &[SettingsRefusal],
    ) -> Result<(Vec<SettingsRefusal>, Vec<GateEntry>)> {
        let named = |e: &GateEntry| refused.iter().any(|r| is_of(r, e));
        let held = self.standing(tip, named)?;
        let own = refused
            .iter()
            .filter(|r| !held.iter().any(|e| is_of(r, e)))
            .cloned()
            .collect();
        Ok((own, held))
    }

    /// What the branch's own tree at `tip` fails for, of what `named`
    /// names: checks its gates require that none of its tasks gives, and
    /// keys of its policy that sluice cannot read.
    fn standing(&self, tip: &Rev, named: impl Fn(&GateEntry) -> bool) -> Result<Vec<GateEntry>> {
        let Some(policy) = self.policy_at(tip)? else {
            return Ok(Vec::new());
        };
        let of = |mut entries: Vec<GateEntry>| {
            entries.retain(&named);
            entries
        };
        let mut standing = self.ungiven(tip, of(gate_entries(&policy)))?;
        standing.extend(of(unread_keys(&policy)));
        Ok(standing)
    }

    /// Those of `entries` that no task of the branch's tree at `tip` gives.
    fn ungiven(&self, tip: &Rev, mut entries: Vec<GateEntry>) -> Result<Vec<GateEntry>> {
        let Some(policy) = self.policy_at(tip)?.filter(|_| !entries.is_empty()) else {
            return Ok(Vec::new());
        };
        let asked: BTreeSet<String> = entries.iter().map(|e| e.entry.clone()).collect();
        let listing = Listing {
            entries: asked.into_iter().collect(),
            tests: policy.tests,
        };
        match self.listed_at(tip, &listing)? {
            Listed::Given { missing } => entries.retain(|e| missing.contains(&e.entry)),
            Listed::Refused(_) => {}
            Listed::NotAsked => entries.clear(),
        }
        Ok(entries)
    }

    /// What candidate `c`'s refused runs, `refused`, are read as. A tree
    /// that fails only for what the branch itself names already blames
    /// nobody: its newest submission waits, and so does each ahead of it
    /// whose own combination, formed and not under test, fails the same
    /// way; one under test is judged by its own runs. `None`
    /// where the branch's own tasks could not be read here.
    pub(super) fn judge_refused(
        &self,
        line: &mut Line,
        c: &Candidate,
        refused: Vec<SettingsRefusal>,
        now: &str,
    ) -> Result<Option<Tree>> {
        let base = line.doc.base.clone().filter(|base| c.on == *base);
        let Some(tip) = base else {
            return Ok(Some(Tree::Refused(refused)));
        };
        let (own, mut entries) = match self.part_refusals(&tip, &refused) {
            Ok((own, held)) => {
                let of = |e: &GateEntry| HeldEntry::of(&line.branch, e);
                (own, held.iter().map(of).collect::<Vec<HeldEntry>>())
            }
            Err(e) if passes_through(&e) => return Err(e),
            Err(e) => {
                self.note_unread(line, &e, now)?;
                return Ok(None);
            }
        };
        if !own.is_empty() {
            return Ok(Some(Tree::Refused(own)));
        }
        let mut ahead = Vec::new();
        for p in &line.doc.candidates {
            let before = p.on == tip
                && p.state == CandidateState::Formed
                && p.submissions.len() < c.submissions.len()
                && c.submissions.starts_with(&p.submissions);
            if !before {
                continue;
            }
            // One that cannot be read here is tested as any other.
            let held = self.held_at(&line.branch, &tip, &p.revision);
            if let Some(more) = held.unwrap_or_default() {
                entries.extend(more.iter().map(|e| HeldEntry::of(&line.branch, e)));
                ahead.push(p.newest());
            }
        }
        Ok(Some(Tree::Held { entries, ahead }))
    }

    /// The checks the tree `rev` holds fails for, where they are only what
    /// the branch at `tip` names already; `None` where it passes or fails
    /// for more.
    fn held_at(&self, branch: &str, tip: &Rev, rev: &Rev) -> Result<Option<Vec<GateEntry>>> {
        let refused = self.refusals_at(branch, rev, Some(tip))?;
        if refused.is_empty() {
            return Ok(None);
        }
        let (own, held) = self.part_refusals(tip, &refused)?;
        Ok(own.is_empty().then_some(held))
    }

    /// What the branch's own tree at `tip` still fails for, of what its
    /// hold on its gate names, with the submissions whose own work on it no
    /// longer fails for what is left: `None` where nothing is to be read
    /// ([`holds::gate_to_read`]), or could not be here, which leaves the hold
    /// as it stands. A submission that cannot be read here still waits.
    pub(super) fn read_gate_hold(
        &self,
        line: &mut Line,
        tip: &Rev,
        now: &str,
    ) -> Result<Option<holds::GateRead>> {
        let hold = line.doc.gate_held.clone();
        let Some(hold) = hold.filter(|_| holds::gate_to_read(line, tip)) else {
            return Ok(None);
        };
        let named = |e: &GateEntry| hold.entries.iter().any(|h| holds::same(h, e));
        let left = match self.standing(tip, named) {
            Ok(left) => {
                let of = |e: &GateEntry| HeldEntry::of(&line.branch, e);
                left.iter().map(of).collect::<Vec<HeldEntry>>()
            }
            Err(e) if passes_through(&e) => return Err(e),
            Err(e) => {
                self.note_unread(line, &e, now)?;
                return Ok(None);
            }
        };
        let mut clear = BTreeSet::new();
        if !left.is_empty() && left.len() < hold.entries.len() {
            for id in &hold.ids {
                let Some(sub) = line.subs.get(id) else {
                    continue;
                };
                let passes = match self.seams.branch.form(tip, &sub.head) {
                    Ok(Formed::Revision(rev)) => {
                        matches!(self.held_at(&line.branch, tip, &rev), Ok(None))
                    }
                    Ok(Formed::Conflict { .. }) => true,
                    Err(_) => false,
                };
                if passes {
                    clear.insert(*id);
                }
            }
        }
        Ok(Some(holds::GateRead { left, clear }))
    }
}

/// Whether the refusal `r` is of the check `e`, in the same gate, or of the
/// key `e`, for the same reason.
fn is_of(r: &SettingsRefusal, e: &GateEntry) -> bool {
    let of = match &e.why {
        None => r.gate.as_deref() == Some(e.gate.as_str()),
        Some(why) => r.gate.is_none() && r.why == *why,
    };
    of && r.entry.as_deref() == Some(e.entry.as_str())
}

/// The operator is told of each host and pool that begins to refuse the tree
/// of `c`, in which this host finds no fault.
fn warn_refused_elsewhere(line: &Line, c: &Candidate) {
    for i in holds::to_confirm(&RunOwner::from(c)) {
        let r = &c.runs[i];
        let (Some(holder), Some(ended)) = (r.holder(), &r.ended) else {
            continue;
        };
        let host = start_failures::pool_of(holder).unwrap_or_else(|| holder.into());
        let mut standing = line.doc.start_failures.iter();
        if standing.any(|f| f.host == host && f.system == r.system && !f.asked) {
            continue;
        }
        let named = &line.doc.named;
        let step = named.run_id(&run_ref(&c.id, i));
        let step = step.and_then(|id| named.runs.get(id)?.failed_step.clone());
        let words: Vec<String> = ended.settings.iter().map(ToString::to_string).collect();
        let failed = StartFailed {
            step: step.unwrap_or_else(|| StartFailed::START.into()),
            words: words.join("; "),
        };
        warn_unstarted(&line.branch, &host, &failed);
    }
}

/// What the runs of `c` were refused for by the settings check, once each.
pub(super) fn refused_of(c: &Candidate) -> Vec<SettingsRefusal> {
    let mut refused: Vec<SettingsRefusal> = Vec::new();
    for e in c.runs.iter().filter_map(|r| r.ended.as_ref()) {
        for r in e.settings.iter().filter(|_| !holds::unconfirmed(e)) {
            if !refused.contains(r) {
                refused.push(r.clone());
            }
        }
    }
    refused
}
