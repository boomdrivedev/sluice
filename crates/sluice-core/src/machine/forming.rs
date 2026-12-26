//! Combinations: which ones the queue holds, in which order, the merge that
//! forms the next, and which of them are tested now.

use std::collections::{BTreeMap, BTreeSet};

use weir_decide::Act;

use super::act::{Job, Merge, Outcome};
use super::checks::{gate_of, lacking_runs, open_runs, to_open};
use super::{Change, Discard, Draft, Refusal, Taken};
use crate::line::Line;
use crate::policy::Rules;
use crate::records::{Candidate, CandidateState, SystemRun};
use sluice_seams::{Rev, MERGE_WITHIN};

/// The gate in force at a revision of the branch, as it was read there.
#[derive(Clone, Debug)]
pub struct Gate {
    /// The revision.
    pub at: Rev,
    /// The gate.
    pub rules: Rules,
    /// The policy's name for the system of the host that read it.
    pub home: Option<String>,
    /// The gate of the revision that the last landing landed on, where the
    /// branch is at what sluice landed.
    pub before: Option<Rules>,
}

impl Gate {
    /// Whether a verdict covers the branch: it stands on what sluice landed,
    /// whose tree asks for no check that the tree before it did not
    /// (`an-uncovered-revision-runs-every-required-check`).
    pub(crate) fn covered(&self, line: &Line) -> bool {
        let Some(before) = &self.before else {
            return line.doc.verified;
        };
        let asked = |check: &String| {
            let systems = self.rules.systems_of(check);
            let on = |s: &String| before.asks_of(check, Some(s));
            before.require.contains(check)
                && (before.systems_of(check).is_empty() || !systems.is_empty())
                && systems.iter().all(on)
        };
        line.doc.verified && self.rules.require.iter().all(asked)
    }

    /// Refuses a gate that was read at another revision than the branch
    /// holds.
    pub(super) fn check(&self, line: &Line) -> Result<(), Refusal> {
        match line.doc.base.as_ref() == Some(&self.at) {
            true => Ok(()),
            false => Err(Refusal::ReadAgain),
        }
    }
}

/// The queue is put in order, and its next combination formed. Asked again
/// until it answers with no merge, it forms each combination of the queue.
#[derive(Clone, Debug)]
pub struct Arrange {
    /// The gate in force.
    pub gate: Gate,
    /// The submissions that wait for an approval of their head.
    pub awaiting: BTreeSet<u64>,
    /// The takes of the base that this branch follows wait, while the
    /// branch's own work is in the base's queue.
    pub takes_wait: bool,
    /// The combinations that the work landed beside them no longer merges
    /// with.
    pub unfit: BTreeSet<String>,
    /// The submissions whose head this host lacks.
    pub lacking: BTreeSet<u64>,
    /// The systems whose runs a connected host can take, none among them for
    /// a run of no system.
    pub taken: BTreeSet<Option<String>>,
}

/// The queue in order, as far as its combinations are formed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chain {
    /// The combinations, each holding the one before it.
    pub ids: Vec<String>,
    /// The submissions with no combination, behind a head that this host
    /// lacks, itself with them.
    pub unformed: BTreeSet<u64>,
    /// The merge that forms the next combination.
    pub next: Option<Merge>,
}

/// The queue of `line` in order, as `read` has it. The turn is at `now`.
pub fn chain(line: &Line, read: &Arrange, now: &str) -> Chain {
    let base = &read.gate.at;
    let mut chain = Chain::default();
    let mut ahead: Vec<(u64, Rev)> = Vec::new();
    let ids = standing(line, read, now);
    for (k, &id) in ids.iter().enumerate() {
        let formed = line.doc.candidates.iter().find(|c| {
            c.on == *base && c.submissions[..] == ids[..=k] && stands(c, now, &read.unfit)
        });
        if let Some(c) = formed {
            chain.ids.push(c.id.clone());
            ahead.push((id, c.revision.clone()));
            continue;
        }
        // A head that this host lacks ends the chain: nothing with it or
        // behind it is formed, and nobody is blamed for it, until its host
        // pushes it
        // (`a-submission-reaches-its-outcome-with-its-submitters-host-off`).
        if read.lacking.contains(&id) {
            chain.unformed.extend(&ids[k..]);
            break;
        }
        // Nobody is blamed for a combination that no host could take, and it
        // is not formed again at once.
        let again = line.doc.named.again.iter();
        let mut again = again.filter(|a| a.submissions[..] == ids[..=k]);
        if again.any(|a| a.waits(now, &read.taken)) {
            break;
        }
        let Some(s) = line.subs.get(&id) else {
            break;
        };
        chain.next = Some(Merge {
            on: base.clone(),
            ahead,
            submission: id,
            head: s.head.clone(),
        });
        break;
    }
    chain
}

/// Whether a formed combination is still one of the queue's. One that work
/// landed beside it no longer merges with is formed again. So is one that
/// did not pass, but for one that no live executor took and that this turn
/// read so, which stands for one round to show it.
fn stands(c: &Candidate, now: &str, unfit: &BTreeSet<String>) -> bool {
    let just_untaken = || {
        let ends = c.runs.iter().filter_map(|r| r.ended.as_ref());
        ends.into_iter().any(|e| e.untaken && e.at == now)
    };
    !unfit.contains(&c.id) && (c.state != CandidateState::NotPassed || just_untaken())
}

/// The submissions of the queue that are formed, in order. What a hold on a
/// key or on the branch's own policy keeps waits outside it, with each
/// submission after one of those, so that work which ends the hold can land.
/// A branch has one take of its base under test and one that waits.
fn standing(line: &Line, read: &Arrange, now: &str) -> Vec<u64> {
    // Where the events are named, a landing's push runs beside the queue: what
    // comes behind it is formed on what lands.
    let beside = !line.doc.named.is_empty();
    let order = line.order(Some(&read.gate.at), beside, &read.awaiting);
    let mut left_out = line.kept_by_hold();
    left_out.extend(line.doc.named.kept_out());
    left_out.extend(super::log::held::withheld(line, now));
    left_out.extend(line.own.unmerged.keys());
    if let Some(h) = &line.doc.gate_held {
        left_out.extend(&h.ids);
    }
    let follows = crate::takes::followed(&line.doc, Some(&read.gate.rules));
    let mut take_ahead = false;
    let mut ids = Vec::new();
    for id in order.chain {
        let Some(s) = line.subs.get(&id) else {
            continue;
        };
        let take = follows
            .as_deref()
            .is_some_and(|base| crate::takes::is_take_of(s, base));
        if left_out.contains(&id)
            || s.after.iter().any(|a| left_out.contains(a))
            || (take && (take_ahead || read.takes_wait))
        {
            left_out.insert(id);
        } else {
            ids.push(id);
        }
        take_ahead |= take;
    }
    ids
}

/// Why the queue holds the combination `c` no more.
pub(super) fn given_up(line: &Line, c: &Candidate, read: &Arrange) -> Discard {
    let left = |id: &u64| line.subs.get(id).is_none_or(|s| s.state.is_out());
    if c.submissions.iter().any(left) {
        Discard::Left
    } else if read.unfit.contains(&c.id) {
        Discard::Unfit
    } else if c.on != read.gate.at {
        Discard::Moved
    } else if c.submissions.iter().any(|id| read.awaiting.contains(id)) {
        Discard::Approval
    } else {
        Discard::Order
    }
}

/// The combinations of which fewer runs were planned than their count says,
/// and that lack no check any more, since the branch asks for fewer. Each one
/// that holds the work of such a one goes with it.
fn never_whole(line: &Line, gate: &Gate) -> Vec<String> {
    let named = &line.doc.named;
    let here = |id: &str| named.runs.values().filter(|p| p.combination == id).count();
    let short = |c: &&Candidate| {
        let planned = named.planned.get(&c.id).copied().unwrap_or_default();
        c.on == gate.at
            && c.state.under_test()
            && here(&c.id) < planned
            && lacking_runs(c, &gate.rules, gate.home.as_deref()).is_empty()
    };
    let all = &line.doc.candidates;
    let Some(first) = all.iter().filter(short).map(|c| c.submissions.len()).min() else {
        return Vec::new();
    };
    let gone = all
        .iter()
        .filter(|c| c.submissions.len() >= first && !c.state.failed());
    gone.map(|c| c.id.clone()).collect()
}

/// The next merge of the queue; or, where each combination is formed, those
/// that the queue no longer holds are dropped, and the newest submission of
/// the first failed one is sent back.
pub(super) fn arrange(draft: &mut Draft, read: &Arrange) -> Result<(), Refusal> {
    read.gate.check(&draft.line)?;
    // Nothing is formed of work that is to leave.
    super::landing::let_go(draft);
    for combination in never_whole(&draft.line, &read.gate) {
        draft.apart(|draft| {
            draft.change(Change::CombinationDropped {
                combination,
                why: Discard::Checks,
            });
        });
    }
    let chain = chain(&draft.line, read, &draft.turn.at);
    if let Some(merge) = chain.next {
        let id = draft.act_id();
        draft
            .reads
            .push(Act::new(id, MERGE_WITHIN, Job::Merge(merge)));
        return Ok(());
    }
    // One that did not pass has its end already, which its event says.
    let named = draft.named();
    let ended = |c: &Candidate| named && c.state == CandidateState::NotPassed;
    let obsolete: Vec<(String, Discard)> = draft
        .line
        .doc
        .candidates
        .iter()
        .filter(|c| !chain.ids.contains(&c.id) && !ended(c))
        .map(|c| (c.id.clone(), given_up(&draft.line, c, read)))
        .collect();
    for (combination, why) in obsolete {
        draft.apart(|draft| draft.change(Change::CombinationDropped { combination, why }));
    }
    // Each combination ahead of the failed one has its verdict
    // (`a-failed-candidate-blames-the-newest-entry-of-the-first-failed-candidate`).
    let first = chain
        .ids
        .iter()
        .filter_map(|id| draft.line.candidate(id))
        .find(|c| c.state != CandidateState::Passed);
    if let Some(c) = first.filter(|c| c.state.failed()) {
        let (submission, combination) = (c.newest(), c.id.clone());
        draft.apart(|draft| {
            draft.change(Change::Blamed {
                submission,
                combination,
            });
        });
    }
    Ok(())
}

/// What a merge came to: its combination, or the submission sent back for a
/// conflict. A merge that the queue no longer asks for changes nothing.
pub(super) fn merged(draft: &mut Draft, merge: &Merge, outcome: &Outcome) {
    if draft.named() && draft.decides().is_err() {
        return;
    }
    let submissions = merge.submissions();
    let queued = |id: &u64| {
        let s = draft.line.subs.get(id);
        s.is_some_and(|s| !s.state.is_out())
    };
    let asked = draft.line.doc.base.as_ref() == Some(&merge.on)
        && submissions.iter().all(queued)
        && draft
            .line
            .subs
            .get(&merge.submission)
            .is_some_and(|s| s.head == merge.head);
    if !asked {
        return;
    }
    match outcome {
        Outcome::Merged(revision) => {
            let combination = match draft.named() {
                true => super::event_id(&[draft.turn.id.as_bytes(), b"combination"]),
                false => format!("c{}", draft.line.doc.next_candidate),
            };
            draft.change(Change::Combined {
                combination,
                on: merge.on.clone(),
                revision: revision.clone(),
                submissions,
                every_check: false,
            });
        }
        Outcome::Conflict { paths, with } => draft.change(Change::Conflicted {
            submission: merge.submission,
            paths: paths.clone(),
            with: with.clone(),
        }),
        _ => {}
    }
}

/// The runs of the combinations that are tested now are opened.
#[derive(Clone, Debug)]
pub struct Open {
    /// The gate in force.
    pub gate: Gate,
    /// The combinations of the queue, in order ([`Chain::ids`]).
    pub chain: Vec<String>,
    /// Those that wait: their settings could not be read, or the host that
    /// alone tests this branch has no room.
    pub waits: BTreeSet<String>,
    /// The run that this host takes of each, with its part of the host's
    /// room held.
    pub taken: BTreeMap<String, Taken>,
}

pub(super) fn open(draft: &mut Draft, open: &Open) -> Result<(), Refusal> {
    open.gate.check(&draft.line)?;
    let rules = &open.gate.rules;
    // On a revision that no verdict covers, every check runs
    // (`an-uncovered-revision-runs-every-required-check`).
    let every_check = !open.gate.covered(&draft.line);
    let chain: Vec<String> = open
        .chain
        .iter()
        .filter(|id| draft.line.candidate(id).is_some())
        .cloned()
        .collect();
    for id in to_open(&draft.line, rules, &chain) {
        if open.waits.contains(&id) {
            continue;
        }
        let Some(c) = draft.line.candidate(&id) else {
            continue;
        };
        let runs = open_runs(&gate_of(c, rules), open.gate.home.as_deref());
        let runs = draft.opened(runs);
        let taken = open.taken.get(&id).filter(|t| t.run < runs.len());
        draft.apart(|draft| {
            draft.change(Change::TestBegan {
                taken: taken.cloned(),
                combination: id,
                every_check,
                runs,
            });
        });
    }
    Ok(())
}

/// The combinations on the branch's revision, under test or passed, whose
/// runs hold no result for a check that the gate in force asks for, as a
/// landing ahead of them that changed the gate leaves them
/// (`every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`).
pub fn lacking(line: &Line, gate: &Gate) -> Vec<String> {
    let queued = |id: &u64| line.subs.get(id).is_some_and(|s| !s.state.is_out());
    line.doc
        .candidates
        .iter()
        .filter(|c| c.on == gate.at)
        .filter(|c| c.state.under_test() || c.state == CandidateState::Passed)
        .filter(|c| c.submissions.iter().all(queued))
        .filter(|c| !lacking_runs(c, &gate.rules, gate.home.as_deref()).is_empty())
        .map(|c| c.id.clone())
        .collect()
}

/// A combination gets a run of each check that it lacks under the gate in
/// force, and is under test again.
#[derive(Clone, Debug)]
pub struct OpenLacking {
    /// The gate in force.
    pub gate: Gate,
    /// The combination's id.
    pub combination: String,
    /// The checks of that gate that it drops with their tasks; none where
    /// they could not be read, so that it waits, under test.
    pub dropped: Option<Vec<String>>,
}

pub(super) fn open_lacking(draft: &mut Draft, open: &OpenLacking) -> Result<(), Refusal> {
    open.gate.check(&draft.line)?;
    let combination = &open.combination;
    let Some(c) = draft.line.candidate(combination) else {
        return Ok(());
    };
    if let Some(checks) = open.dropped.as_ref().filter(|d| **d != c.not_asked) {
        draft.change(Change::NotAsked {
            combination: combination.clone(),
            checks: checks.clone(),
        });
    }
    let Some(c) = draft.line.candidate(combination) else {
        return Ok(());
    };
    let runs: Vec<SystemRun> = match open.dropped {
        Some(_) => lacking_runs(c, &open.gate.rules, open.gate.home.as_deref()),
        None => Vec::new(),
    };
    if runs.is_empty() && open.dropped.is_some() {
        return Ok(());
    }
    let known = c.every_check;
    if !c.state.under_test() {
        draft.change(Change::TestedAgain {
            combination: combination.clone(),
        });
    }
    // The gate asks for more than the one before it, so no verdict covers
    // what the runs would be narrowed by.
    if !known && !runs.is_empty() && !open.gate.covered(&draft.line) {
        draft.change(Change::EveryCheck {
            combination: combination.clone(),
        });
    }
    for run in draft.opened(runs) {
        draft.change(Change::RunOpened {
            owner: combination.clone(),
            opened: Box::new(run),
        });
    }
    Ok(())
}
