//! The settings check of a round: each combination's own settings read
//! before its checks run, what its refusal is read as, and the branch that
//! already names a check nothing gives
//! (`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check`).

use std::collections::BTreeSet;

use anyhow::Result;
use sluice_seams::{Listed, Listing, Rev, SettingsRefusal, SettingsRefused, StartFailed};
use tracing::{info, warn};

use super::{
    capped, end_run, failed_step, given_checks, lacking_runs, lost, note_unstarted, passes_through,
    warn_unstarted, with_none, Releases,
};
use crate::line::{Line, RunOwner};
use crate::policy::{Policy, Rules};
use crate::records::{
    Candidate, CandidateState, CheckOutcome, Ended, Event, FailedTask, GateHold, RunState,
    SETTINGS_CHECK,
};
use crate::settings::{gate_entries, unread_keys, GateEntry, SettingsRead};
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

/// What one round's judgement of refused runs came to.
pub(super) enum Judged {
    /// The tree's own fault, for these.
    Blamed(Vec<SettingsRefusal>),
    /// Only what the branch itself names already: its newest submissions
    /// wait, and nobody is blamed.
    Held,
    /// The branch's own tasks could not be read here: judged again at the
    /// next round.
    Waits,
}

/// Candidate `id` asks for no result of `checks`, those of the gate it
/// drops with their tasks, said in the log where they were others before.
fn leave_out(line: &mut Line, id: &str, checks: Vec<String>, now: &str) {
    let c = line.candidate_mut(id).expect("a read candidate");
    if c.not_asked == checks {
        return;
    }
    c.not_asked = checks.clone();
    let combination = c.revision.clone();
    line.log(
        now,
        Event::NotAsked {
            combination,
            checks,
        },
    );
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
            self.read_again(line, now);
            gate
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
        Ok(match self.listed_at(rev, &listing) {
            Ok(Listed::Given { missing }) => read(line, GateRead::Asked(missing)),
            Ok(Listed::NotAsked) => read(line, GateRead::Asked(Vec::new())),
            Ok(Listed::Refused(words)) => {
                let refused = settings.refusals(&SettingsRefused::Refused(words));
                read(line, GateRead::Refused(refused))
            }
            Err(e) if passes_through(&e) => return Err(e),
            Err(e) => {
                self.note_unread(line, &e, now);
                GateRead::Waits
            }
        })
    }

    /// A tree's tasks were listed on this host, so the readings it could
    /// not make before are over ([`Sluice::note_unread`]).
    fn read_again(&self, line: &mut Line, now: &str) {
        let standing = &mut line.doc.start_failures;
        for event in start_failures::end_unread(standing, &self.peer.name, now) {
            line.log(now, event);
        }
    }

    /// The task runner could not be started on this host to list a tree's
    /// tasks: kept as any start that failed is, blaming nobody
    /// (`a-run-whose-gate-never-started-blames-no-one`), but with no wait
    /// begun, since no run was tried and the next round reads it again.
    fn note_unread(&self, line: &mut Line, e: &anyhow::Error, now: &str) {
        let failed = failed_step(e);
        let host = &self.peer.name;
        let first = line.doc.first_combination().cloned();
        let unread = start_failures::Unstarted {
            host,
            system: None,
            asked: false,
            step: &failed.step,
            words: &failed.words,
            claimed: None,
            first: first.as_ref(),
        };
        let standing = &mut line.doc.start_failures;
        for event in start_failures::note_unread(standing, &unread, now) {
            line.log(now, event);
        }
        warn!(
            sluice.branch = %line.branch,
            sluice.host = %host,
            "a combination's tasks could not be listed on {host}; it is read again \
             at the next round: {}",
            failed.words
        );
    }

    /// Read the settings of each candidate `open` names before a run of it
    /// opens: one whose tree fails the settings check is written failed,
    /// or waiting on the branch, with no run opened and no checkout made;
    /// one whose reading must wait is added to `waits`. Whether any was
    /// written so, after which the chain is arranged again.
    pub(super) fn read_opening(
        &self,
        line: &mut Line,
        rules: &Rules,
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
            match self.read_gate(line, &rev, rules, now)? {
                GateRead::Asked(none) => leave_out(line, id, none, now),
                GateRead::Refused(why) => match self.refuse(line, id, why, now)? {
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
    /// the branch's own tasks could not be read here.
    fn refuse(
        &self,
        line: &mut Line,
        id: &str,
        why: Vec<SettingsRefusal>,
        now: &str,
    ) -> Result<bool> {
        let c = line.candidate(id).expect("a read candidate").clone();
        let (state, failed) = match self.judge_refused(line, &c, why, now)? {
            Judged::Blamed(why) => (
                CandidateState::Failed,
                Some(FailedTask::settings_check(why)),
            ),
            Judged::Held => (CandidateState::NotPassed, None),
            Judged::Waits => return Ok(false),
        };
        let c = line.candidate_mut(id).expect("a read candidate");
        let opened = !c.runs.is_empty();
        c.state = state;
        c.passed_at = None;
        c.failed.extend(failed);
        let event = Event::Result {
            combination: c.revision.clone(),
            result: c.result_word().to_string(),
            failed: c.failed.iter().map(|f| f.task.clone()).collect(),
        };
        if opened {
            self.seams.state.unpublish_candidate(&line.branch, id)?;
        }
        info!(
            monotonic_counter.sluice.verdicts = 1u64,
            sluice.repository = self.peer.repository.as_str(),
            sluice.branch = %line.branch,
            sluice.outcome = match state {
                CandidateState::Failed => "failed",
                _ => "not-passed",
            },
        );
        line.log(now, event);
        Ok(true)
    }

    /// Before the runs candidate `id` lacks open, as a landing that changed
    /// the gate leaves it: the checks of that gate it drops with their
    /// tasks. Whether its runs may be judged this round: not where the
    /// reading waits, when it stays under test.
    pub(super) fn read_lacking(
        &self,
        line: &mut Line,
        id: &str,
        rules: &Rules,
        home: Option<&str>,
        now: &str,
    ) -> Result<Option<bool>> {
        let c = line.candidate(id).expect("a lacking candidate").clone();
        match self.read_gate(line, &c.revision, rules, now)? {
            GateRead::Asked(none) => {
                leave_out(line, id, none, now);
                let x = line.candidate(id).expect("a lacking candidate");
                return Ok(Some(!lacking_runs(x, rules, home).is_empty()));
            }
            GateRead::Refused(why) => {
                if self.refuse(line, id, why, now)? {
                    return Ok(Some(false));
                }
            }
            GateRead::Waits => {}
        }
        let passed = c.state == CandidateState::Passed;
        if passed && rules.signed {
            let state = self.seams.state;
            state.publish_candidate(&line.branch, id, &c.revision)?;
        }
        let x = line.candidate_mut(id).expect("a lacking candidate");
        x.state = CandidateState::Testing;
        x.passed_at = None;
        Ok(None)
    }

    /// Whether run `i` of candidate `c`, no check of which its combination
    /// can change, may end with no job started for it: a job's start makes
    /// the settings check, so this host makes it in its place. A tree that
    /// fails it has the run ended by it; where the runner could not be
    /// started the run stays open, read again at the next round.
    pub(super) fn passes_unrun(
        &self,
        line: &mut Line,
        c: &RunOwner,
        i: usize,
        now: &str,
    ) -> Result<bool> {
        match self.refusals_at(&line.branch, &c.revision, line.doc.base.as_ref()) {
            Ok(why) if why.is_empty() => {
                self.read_again(line, now);
                Ok(true)
            }
            Ok(why) => {
                self.read_again(line, now);
                end_run(line, &c.id, i, refused_end(why, now), now);
                Ok(false)
            }
            Err(e) if passes_through(&e) => Err(e),
            Err(e) => {
                self.note_unread(line, &e, now);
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
            SettingsRead::Read(_) => vec![SettingsRefusal {
                file: crate::policy::POLICY_PATH.into(),
                entry: Some(format!("[pools.{pool}]")),
                why: why.clone(),
                sluice: self.peer.version.clone(),
                ..SettingsRefusal::default()
            }],
        };
        self.update(branch, |l| {
            let now = self.now();
            let Some(r) = l.owner_mut(&c.id).and_then(|x| x.runs.get_mut(i)) else {
                return Ok(());
            };
            if r.state == RunState::Claimed && r.holder() == Some(claim) {
                let end = match unusable {
                    true => {
                        let given = given_checks(c, r, rules);
                        with_none(&lost(&given, &format!("could not start: {why}")), &now)
                    }
                    false => refused_end(refused.clone(), &now),
                };
                r.place = None;
                end_run(l, &c.id, i, end, &now);
            }
            Ok(())
        })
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
    pub(super) fn refused_run(
        &self,
        branch: &str,
        c: &RunOwner,
        i: usize,
        place: &str,
        why: &[SettingsRefusal],
        releases: &mut Releases,
    ) -> Result<()> {
        let made = self.seams.checkout.made()?.iter().any(|p| p == place);
        self.update(branch, |l| {
            let now = self.now();
            let Some(r) = l.owner_mut(&c.id).and_then(|x| x.runs.get_mut(i)) else {
                return Ok(());
            };
            if r.state != RunState::Claimed || r.place.as_deref() != Some(place) {
                return Ok(());
            }
            if !made {
                r.place = None;
            }
            end_run(l, &c.id, i, refused_end(why.to_vec(), &now), &now);
            Ok(())
        })?;
        if made {
            self.release_ended(branch, &c.id, i, place, releases)?;
        }
        Ok(())
    }

    /// Each run of candidate `id` that a pool's job ended for a refusal it
    /// read, read here, since the job's word is unsigned: ended failed by
    /// the settings check for this host's own refusals where it reads one
    /// too. Otherwise the tree has no fault, and what refused it is outside
    /// the tree, as an older sluice in the job that does not know a setup:
    /// the run is one that could not start, which blames no one, and its
    /// pool waits before it is tried again, its fault holding what the job
    /// refused and the version of the sluice that did
    /// (`a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`).
    /// Whether each was read: one this host could not read, its runner not
    /// started, stands as the job ended it, for the next round to read.
    pub(super) fn confirm_refusals(
        &self,
        line: &mut Line,
        id: &str,
        rules: &Rules,
        now: &str,
    ) -> Result<bool> {
        let c = line.candidate(id).expect("a polled candidate").clone();
        let mut every = true;
        for (i, r) in c.runs.iter().enumerate() {
            let Some(ended) = r.ended.as_ref().filter(|e| unconfirmed(e)) else {
                continue;
            };
            let read = match self.refusals_at(&line.branch, &c.revision, line.doc.base.as_ref()) {
                Ok(read) => read,
                Err(e) if passes_through(&e) => return Err(e),
                Err(e) => {
                    self.note_unread(line, &e, now);
                    every = false;
                    continue;
                }
            };
            self.read_again(line, now);
            let end = if read.is_empty() {
                let failed = refused_elsewhere(&ended.settings);
                let holder = r.holder().unwrap_or(&self.peer.name);
                let host = start_failures::pool_of(holder).unwrap_or_else(|| holder.into());
                if note_unstarted(line, &host, &RunOwner::from(&c), i, &failed, now) {
                    warn_unstarted(&line.branch, &host, &failed);
                }
                let why = format!("could not start: {}", failed.words);
                with_none(&lost(&given_checks(&c, r, rules), &why), now)
            } else {
                refused_end(read, now)
            };
            line.candidate_mut(id).expect("a polled candidate").runs[i].ended = Some(end);
        }
        Ok(every)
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
    /// way; one under test is judged by its own runs.
    pub(super) fn judge_refused(
        &self,
        line: &mut Line,
        c: &Candidate,
        refused: Vec<SettingsRefusal>,
        now: &str,
    ) -> Result<Judged> {
        let base = line.doc.base.clone().filter(|base| c.on == *base);
        let Some(tip) = base else {
            return Ok(Judged::Blamed(refused));
        };
        let (own, mut held) = match self.part_refusals(&tip, &refused) {
            Ok(parted) => parted,
            Err(e) if passes_through(&e) => return Err(e),
            Err(e) => {
                self.note_unread(line, &e, now);
                return Ok(Judged::Waits);
            }
        };
        if !own.is_empty() {
            return Ok(Judged::Blamed(own));
        }
        let ahead: Vec<(u64, Rev)> = line
            .doc
            .candidates
            .iter()
            .filter(|p| p.on == tip && p.state == CandidateState::Formed)
            .filter(|p| p.submissions.len() < c.submissions.len())
            .filter(|p| c.submissions.starts_with(&p.submissions))
            .map(|p| (p.newest(), p.revision.clone()))
            .collect();
        let mut ids = Vec::new();
        for (id, rev) in ahead {
            // One that cannot be read here is tested as any other.
            if let Some(more) = self.held_at(&line.branch, &tip, &rev).unwrap_or_default() {
                held.extend(more);
                ids.push(id);
            }
        }
        ids.push(c.newest());
        hold_on_gate(line, &c.revision, &tip, held, ids, now);
        Ok(Judged::Held)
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

    /// The branch's wait on what its own policy names, weighed against its
    /// revision `tip`: it ends where no submission is left to wait, or
    /// where `tip` gives or drops each check, and names no key that this
    /// sluice cannot read; and it keeps only what `tip` still fails for,
    /// with the submissions that still fail for it. A key is weighed each
    /// round, since a newer sluice may read what an older one could not. A reading that cannot be made leaves it as it stands. Its
    /// end is logged once.
    pub(super) fn weigh_gate_hold(&self, line: &mut Line, tip: &Rev, now: &str) -> Result<()> {
        let Some(mut hold) = line.doc.gate_held.clone() else {
            return Ok(());
        };
        hold.ids
            .retain(|id| line.subs.get(id).is_some_and(|s| !s.state.is_out()));
        let mut revision = None;
        let keys = hold.entries.iter().any(|e| e.why.is_some());
        if !hold.ids.is_empty() && (hold.at != *tip || keys) {
            let named = |e: &GateEntry| hold.entries.iter().any(|h| same(h, e));
            let left = match self.standing(tip, named) {
                Ok(left) => left,
                Err(e) if passes_through(&e) => return Err(e),
                Err(e) => {
                    self.note_unread(line, &e, now);
                    line.doc.gate_held = Some(hold);
                    return Ok(());
                }
            };
            if left.is_empty() {
                revision = Some(tip.clone());
            } else {
                if left.len() < hold.entries.len() {
                    self.keep_failing(line, &mut hold, tip);
                }
                hold.entries = left;
                hold.at = tip.clone();
            }
        }
        if revision.is_some() || hold.ids.is_empty() {
            line.doc.gate_held = None;
            let entries = hold.entries;
            line.log(now, Event::GateHoldEnded { entries, revision });
        } else {
            line.doc.gate_held = Some(hold);
        }
        Ok(())
    }

    /// Some of the checks a branch waits on are given at `tip`: each
    /// submission of `hold` whose own work on it no longer fails for what is
    /// left waits no more. One that cannot be read here still waits.
    fn keep_failing(&self, line: &Line, hold: &mut GateHold, tip: &Rev) {
        hold.ids.retain(|id| {
            let Some(sub) = line.subs.get(id) else {
                return false;
            };
            match self.seams.branch.form(tip, &sub.head) {
                Ok(sluice_seams::Formed::Revision(rev)) => {
                    !matches!(self.held_at(&line.branch, tip, &rev), Ok(None))
                }
                Ok(sluice_seams::Formed::Conflict { .. }) => false,
                Err(_) => true,
            }
        });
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

/// Whether both are one check of one gate, or one key, wherever each is
/// written and in whatever words a sluice refuses it.
fn same(a: &GateEntry, b: &GateEntry) -> bool {
    a.gate == b.gate && a.entry == b.entry && a.why.is_some() == b.why.is_some()
}

/// The branch waits on `entries`, found in the combination `rev`, with the
/// submissions `ids`. A wait that stands takes them in; one that begins is
/// logged once.
fn hold_on_gate(
    line: &mut Line,
    rev: &Rev,
    tip: &Rev,
    entries: Vec<GateEntry>,
    ids: Vec<u64>,
    now: &str,
) {
    let begins = line.doc.gate_held.is_none();
    let hold = line.doc.gate_held.get_or_insert_with(|| GateHold {
        entries: Vec::new(),
        at: tip.clone(),
        ids: Vec::new(),
        since: now.into(),
    });
    for e in entries {
        if !hold.entries.iter().any(|h| same(h, &e)) {
            hold.entries.push(e);
        }
    }
    for id in ids {
        if !hold.ids.contains(&id) {
            hold.ids.push(id);
        }
    }
    if begins {
        let event = Event::GateHeld {
            entries: hold.entries.clone(),
            combination: rev.clone(),
            ids: hold.ids.clone(),
        };
        line.log(now, event);
    }
}

/// The end of a run whose tree fails the settings check for `why`.
fn refused_end(why: Vec<SettingsRefusal>, now: &str) -> Ended {
    Ended {
        at: now.to_string(),
        outcomes: [(SETTINGS_CHECK.to_string(), CheckOutcome::Failed)].into(),
        timed_out: false,
        why: None,
        untaken: false,
        never_cached: Vec::new(),
        settings: why,
    }
}

/// What a pool's job refused in a tree that has no fault, as a start that
/// failed: at the step `setup` where it is a pool's setup.
fn refused_elsewhere(refused: &[SettingsRefusal]) -> StartFailed {
    let of_setup = |r: &SettingsRefusal| {
        let entry = r.entry.as_deref().unwrap_or_default();
        entry.starts_with("[pools.") && entry.ends_with("] setup")
    };
    let step = match refused.iter().any(of_setup) {
        true => StartFailed::SETUP,
        false => StartFailed::START,
    };
    let words: Vec<String> = refused.iter().map(ToString::to_string).collect();
    StartFailed {
        step: step.into(),
        words: capped(&words.join("; ")),
    }
}

/// Whether `ended` holds a refusal a pool's job read and no host has.
fn unconfirmed(ended: &Ended) -> bool {
    !ended.settings.is_empty() && !ended.outcomes.contains_key(SETTINGS_CHECK)
}

/// What the runs of `c` were refused for by the settings check, once each.
pub(super) fn refused_of(c: &Candidate) -> Vec<SettingsRefusal> {
    let mut refused: Vec<SettingsRefusal> = Vec::new();
    for e in c.runs.iter().filter_map(|r| r.ended.as_ref()) {
        for r in e.settings.iter().filter(|_| !unconfirmed(e)) {
            if !refused.contains(r) {
                refused.push(r.clone());
            }
        }
    }
    refused
}
