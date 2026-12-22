//! The settings check of a round: each combination's own settings read
//! before its checks run, what its refusal is read as, and the branch that
//! already names a check nothing gives
//! (`a-candidate-whose-tree-gives-no-readable-gate-fails-the-settings-check`).

use std::collections::BTreeSet;

use anyhow::Result;
use sluice_seams::{Listed, Listing, NotRun, Rev, SettingsRefusal, SettingsRefused, StartFailed};
use tracing::{info, warn};

use super::{
    add_failed, asked, capped, count_not_run, end_run, failing, given_checks, lacking_runs,
    passes_through, with_none, Releases, START,
};
use crate::line::Line;
use crate::policy::Rules;
use crate::records::{
    Candidate, CandidateState, CheckOutcome, Ended, Event, FailedTask, GateHold, RunState,
    SETTINGS_CHECK,
};
use crate::settings::{gate_entries, GateEntry, SettingsRead};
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
    /// under the gate `rules`. The task runner is asked only for the checks of the gate
    /// that the combination's own policy drops for the branch.
    pub(super) fn read_gate(
        &self,
        line: &mut Line,
        rev: &Rev,
        rules: &Rules,
        now: &str,
    ) -> Result<GateRead> {
        let settings = match self.settings_at(&line.branch, rev)? {
            SettingsRead::Refused(why) => return Ok(GateRead::Refused(why)),
            SettingsRead::Read(settings) => settings,
        };
        let own = settings.policy.rules_for(&line.branch)?;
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
            Ok(Listed::Given { missing }) => GateRead::Asked(missing),
            Ok(Listed::NotAsked) => GateRead::Asked(Vec::new()),
            Ok(Listed::Refused(words)) => {
                GateRead::Refused(settings.refusals(&SettingsRefused::Refused(words)))
            }
            Err(e) if passes_through(&e) => return Err(e),
            Err(e) => {
                self.note_unread(line, &e, now);
                GateRead::Waits
            }
        })
    }

    /// The task runner could not be started on this host to list a tree's
    /// tasks: kept as any start that failed is, blaming nobody
    /// (`a-run-whose-gate-never-started-blames-no-one`).
    fn note_unread(&self, line: &mut Line, e: &anyhow::Error, now: &str) {
        let failed = match sluice_seams::start_failed(e) {
            Some(f) => StartFailed {
                step: f.step.clone(),
                words: capped(&f.words),
            },
            None => StartFailed {
                step: START.into(),
                words: capped(&format!("{e:#}")),
            },
        };
        let host = &self.peer.name;
        let standing = &mut line.doc.start_failures;
        for event in start_failures::note(standing, host, &failed.step, &failed.words, now) {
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
    /// with no run opened and no checkout made; one whose reading must wait
    /// is added to `waits`. Whether any was written failed, after which the
    /// chain is arranged again.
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
                GateRead::Refused(why) => {
                    self.fail_settings(line, id, why, now)?;
                    refused = true;
                }
                GateRead::Waits => {
                    waits.insert(id.clone());
                }
            }
        }
        Ok(refused)
    }

    /// Candidate `id` written failed by the settings check for `why`, its
    /// newest submission to be blamed as for any failed candidate.
    pub(super) fn fail_settings(
        &self,
        line: &mut Line,
        id: &str,
        why: Vec<SettingsRefusal>,
        now: &str,
    ) -> Result<()> {
        let c = line.candidate_mut(id).expect("a read candidate");
        let opened = !c.runs.is_empty();
        c.state = CandidateState::Failed;
        c.passed_at = None;
        c.failed.push(FailedTask::settings_check(why));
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
            sluice.outcome = "failed",
        );
        line.log(now, event);
        Ok(())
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
                Ok(Some(!lacking_runs(x, rules, home).is_empty()))
            }
            GateRead::Refused(why) => {
                self.fail_settings(line, id, why, now)?;
                Ok(Some(false))
            }
            GateRead::Waits => {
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
        }
    }

    /// Run `i` of candidate `c`, claimed into `place`, whose tree fails the
    /// settings check for `why`: ended failed by it alone, so nothing is
    /// recorded under any check's key, and its checkout, where one was
    /// made, released once that end is written.
    pub(super) fn refused_run(
        &self,
        branch: &str,
        c: &Candidate,
        i: usize,
        place: &str,
        why: &[SettingsRefusal],
        releases: &mut Releases,
    ) -> Result<()> {
        let made = self.seams.checkout.made()?.iter().any(|p| p == place);
        self.update(branch, |l| {
            let now = self.now();
            let Some(r) = l.candidate_mut(&c.id).and_then(|x| x.runs.get_mut(i)) else {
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
    /// too, and otherwise lost, which counts toward the runs in a row
    /// (`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed`).
    pub(super) fn confirm_refusals(
        &self,
        line: &mut Line,
        id: &str,
        rules: &Rules,
        home: Option<&str>,
        now: &str,
    ) -> Result<()> {
        let c = line.candidate(id).expect("a polled candidate").clone();
        for (i, r) in c.runs.iter().enumerate() {
            let Some(ended) = r.ended.as_ref().filter(|e| unconfirmed(e)) else {
                continue;
            };
            let read = match self.refusals_at(&line.branch, &c.revision) {
                Ok(read) => read,
                Err(e) if passes_through(&e) => return Err(e),
                Err(e) => {
                    self.note_unread(line, &e, now);
                    Vec::new()
                }
            };
            let end = if read.is_empty() {
                let why = ended.why.clone().unwrap_or_default();
                let reason = format!("{why}; the leading host read no such fault");
                let none: Vec<NotRun> = given_checks(&c, r, rules)
                    .into_iter()
                    .map(|task| NotRun {
                        task,
                        reason: reason.clone(),
                        key: None,
                    })
                    .collect();
                line.log(
                    now,
                    Event::Lost {
                        combination: c.revision.clone(),
                        not_run: none.clone(),
                    },
                );
                let system = r.system.as_deref().or(home);
                let host = r.holder().unwrap_or(&self.peer.name).to_string();
                match count_not_run(line, &c, i, &none, false, system, &host) {
                    Some(named) => {
                        let end = failing(&named, now);
                        add_failed(line, id, named);
                        end
                    }
                    None => with_none(&none, now),
                }
            } else {
                refused_end(read, now)
            };
            line.candidate_mut(id).expect("a polled candidate").runs[i].ended = Some(end);
        }
        Ok(())
    }

    /// What the settings check refuses in the tree `rev` holds, by both of
    /// its readings; empty where it passes. An error where the runner could
    /// not be started.
    fn refusals_at(&self, branch: &str, rev: &Rev) -> Result<Vec<SettingsRefusal>> {
        let settings = match self.settings_at(branch, rev)? {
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
    /// runner that refuses to list the branch's tasks giving none. The
    /// runner is asked at `tip` only where such a gate requires one.
    pub(crate) fn part_refusals(
        &self,
        tip: &Rev,
        refused: &[SettingsRefusal],
    ) -> Result<(Vec<SettingsRefusal>, Vec<GateEntry>)> {
        let named: Vec<GateEntry> = match self.policy_at(tip)? {
            Some(policy) => gate_entries(&policy)
                .into_iter()
                .filter(|e| refused.iter().any(|r| is_of(r, e)))
                .collect(),
            None => Vec::new(),
        };
        let held = self.ungiven(tip, named)?;
        let own = refused
            .iter()
            .filter(|r| !held.iter().any(|e| is_of(r, e)))
            .cloned()
            .collect();
        Ok((own, held))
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
        let refused = self.refusals_at(branch, rev)?;
        if refused.is_empty() {
            return Ok(None);
        }
        let (own, held) = self.part_refusals(tip, &refused)?;
        Ok(own.is_empty().then_some(held))
    }

    /// The branch's wait on checks nothing gives, weighed against its
    /// revision `tip`: it ends where no submission is left to wait, or
    /// where `tip` gives or drops each check, and keeps only those `tip`
    /// still names and does not give, with the submissions that still fail
    /// for them. A reading that cannot be made leaves it as it stands. Its
    /// end is logged once.
    pub(super) fn weigh_gate_hold(&self, line: &mut Line, tip: &Rev, now: &str) -> Result<()> {
        let Some(mut hold) = line.doc.gate_held.clone() else {
            return Ok(());
        };
        hold.ids
            .retain(|id| line.subs.get(id).is_some_and(|s| !s.state.is_out()));
        let mut revision = None;
        if !hold.ids.is_empty() && hold.at != *tip {
            let named: Vec<GateEntry> = match self.policy_at(tip)? {
                Some(policy) => gate_entries(&policy)
                    .into_iter()
                    .filter(|e| hold.entries.iter().any(|h| same(h, e)))
                    .collect(),
                None => Vec::new(),
            };
            let left = match self.ungiven(tip, named) {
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

/// Whether the refusal `r` is of the check `e`, in the same gate.
fn is_of(r: &SettingsRefusal, e: &GateEntry) -> bool {
    r.entry.as_deref() == Some(e.entry.as_str()) && r.gate.as_deref() == Some(e.gate.as_str())
}

/// Whether both are one check of one gate, wherever each is written.
fn same(a: &GateEntry, b: &GateEntry) -> bool {
    a.gate == b.gate && a.entry == b.entry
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
        settings: why,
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

/// The runs that open for candidate `c` under the gate `rules`: those of
/// what the gate asks of it.
pub(super) fn opening_runs(
    c: &Candidate,
    rules: &Rules,
    home: Option<&str>,
) -> Vec<crate::records::SystemRun> {
    super::open_runs(&asked(c, rules), home)
}
