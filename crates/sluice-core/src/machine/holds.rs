//! What keeps a branch or a part of its queue waiting with nobody blamed:
//! a check's key that names a file its tree does not hold, the branch's own
//! gate that asks for what its own tree does not give, and a host that could
//! not list a tree's tasks. The settings check of a combination's tree is
//! read here, since what it finds is one of these or the tree's own fault.

use std::collections::BTreeSet;

use sluice_seams::{Refused, Rev, SettingsRefusal, StartFailed};

use super::checks::{
    failed_on_its_files, failure_ahead, given_checks, key_held_why, lost, with_none,
};
use super::forming::Gate;
use super::runs::refused_end;
use super::{Change, Draft, Judged, Refusal, RunRef};
use crate::line::RunOwner;
use crate::policy::Rules;
use crate::records::{CandidateState, CheckOutcome, Ended, FailedTask, RunState, SETTINGS_CHECK};
use crate::settings::GateEntry;

/// What the settings check of a combination's tree came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tree {
    /// It fails for these, its own work's fault.
    Refused(Vec<SettingsRefusal>),
    /// It fails only for what the branch itself names already, which nobody
    /// is blamed for.
    Held {
        /// The checks and the keys that it fails for.
        entries: Vec<GateEntry>,
        /// The submissions ahead of its newest whose own combinations,
        /// formed and not under test, fail the same way.
        ahead: Vec<u64>,
    },
}

impl Tree {
    /// The failed check that it gives a combination.
    pub(super) fn failed(&self) -> Option<FailedTask> {
        match self {
            Tree::Refused(why) => Some(FailedTask::settings_check(why.clone())),
            Tree::Held { .. } => None,
        }
    }
}

/// Whether both are one check of one gate, or one key, wherever each is
/// written and in whatever words a sluice refuses it.
pub fn same(a: &GateEntry, b: &GateEntry) -> bool {
    a.gate == b.gate && a.entry == b.entry && a.why.is_some() == b.why.is_some()
}

/// The settings check read a combination's tree before any run of it opened.
#[derive(Clone, Debug)]
pub struct Read {
    /// The gate in force.
    pub gate: Gate,
    /// The combination's id.
    pub combination: String,
    /// What it came to.
    pub found: Found,
}

/// What the settings check found before a combination's runs open.
#[derive(Clone, Debug)]
pub enum Found {
    /// The tree passes, and drops these checks of the gate with their tasks.
    Dropped(Vec<String>),
    /// The tree fails.
    Fails(Tree),
}

pub(super) fn read(draft: &mut Draft, read: &Read) -> Result<(), Refusal> {
    read.gate.check(&draft.line)?;
    let Some(c) = draft.line.candidate(&read.combination).cloned() else {
        return Ok(());
    };
    let tree = match &read.found {
        Found::Dropped(checks) => {
            if *checks != c.not_asked {
                draft.change(Change::NotAsked {
                    combination: c.id,
                    checks: checks.clone(),
                });
            }
            return Ok(());
        }
        Found::Fails(tree) => tree,
    };
    let result = match tree {
        Tree::Refused(_) => CandidateState::Failed,
        Tree::Held { .. } => CandidateState::NotPassed,
    };
    draft.held_by(&c.id, tree);
    let window = draft.line.doc.window;
    draft.change(Change::Judged(Box::new(Judged {
        combination: c.id,
        result,
        failed: tree.failed().into_iter().collect(),
        window,
    })));
    Ok(())
}

impl Draft {
    /// The branch waits on what `tree`, that of `combination`, fails for,
    /// where the branch itself names each: a wait that stands takes them in,
    /// with the submissions that wait.
    pub(super) fn held_by(&mut self, combination: &str, tree: &Tree) {
        let Tree::Held { entries, ahead } = tree else {
            return;
        };
        let Some(c) = self.line.candidate(combination) else {
            return;
        };
        let revision = c.revision.clone();
        let waits = ahead.iter().copied().chain([c.newest()]);
        let Some(hold) = self.line.doc.gate_held.clone() else {
            let mut named: Vec<GateEntry> = Vec::new();
            for e in entries {
                if !named.iter().any(|h| same(h, e)) {
                    named.push(e.clone());
                }
            }
            let mut submissions = Vec::new();
            for id in waits {
                if !submissions.contains(&id) {
                    submissions.push(id);
                }
            }
            self.change(Change::GateHeld {
                entries: named,
                combination: revision,
                submissions,
            });
            return;
        };
        let mut named = hold.entries.clone();
        for e in entries {
            if !named.iter().any(|h| same(h, e)) {
                named.push(e.clone());
            }
        }
        let mut submissions = hold.ids.clone();
        for id in waits {
            if !submissions.contains(&id) {
                submissions.push(id);
            }
        }
        if named != hold.entries || submissions != hold.ids {
            self.change(Change::GateHoldChanged {
                at: hold.at,
                entries: named,
                submissions,
            });
        }
    }
}

/// A pool's job refused a run's tree. Its word is unsigned, so this host
/// read the tree itself.
#[derive(Clone, Debug)]
pub struct Confirm {
    /// The run.
    pub run: RunRef,
    /// The gate in force.
    pub rules: Rules,
    /// What this host refuses in the tree; empty where it has no fault.
    pub refused: Vec<SettingsRefusal>,
    /// What the job's refusal is read as where the tree has no fault: a
    /// start that failed for something outside the tree, as an older sluice
    /// in the job that does not know a setup
    /// (`a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`).
    pub outside: StartFailed,
    /// The host that held the run, or `pool/<pool>`.
    pub host: String,
}

/// Whether `ended` holds a refusal that a pool's job read and no host has.
pub fn unconfirmed(ended: &Ended) -> bool {
    !ended.settings.is_empty() && !ended.outcomes.contains_key(SETTINGS_CHECK)
}

pub(super) fn confirm(draft: &mut Draft, confirm: &Confirm) {
    let Some(owner) = draft.line.owner(&confirm.run.owner) else {
        return;
    };
    let Some(r) = owner.runs.get(confirm.run.run) else {
        return;
    };
    if !r.ended.as_ref().is_some_and(unconfirmed) {
        return;
    }
    let at = draft.turn.at.clone();
    let ended = if confirm.refused.is_empty() {
        let why = format!("could not start: {}", confirm.outside.words);
        let ended = with_none(&lost(&given_checks(&owner, r, &confirm.rules), &why), &at);
        draft.change(Change::StartFailed {
            run: confirm.run.clone(),
            host: confirm.host.clone(),
            failed: confirm.outside.clone(),
        });
        ended
    } else {
        refused_end(confirm.refused.clone(), &at)
    };
    draft.change(Change::EndReadAgain {
        run: confirm.run.clone(),
        ended: Box::new(ended),
    });
}

/// A host listed a tree's tasks, or could not start the runner that does.
#[derive(Clone, Debug)]
pub struct Listing {
    /// The step that failed, with its words; none where the tasks were
    /// listed.
    pub failed: Option<StartFailed>,
}

pub(super) fn listing(draft: &mut Draft, listing: &Listing) {
    let host = draft.turn.host.clone();
    match &listing.failed {
        Some(failed) => draft.change(Change::TasksUnread {
            host,
            failed: failed.clone(),
        }),
        None => {
            let standing = &draft.line.doc.start_failures;
            if crate::start_failures::unread(standing, &host) {
                draft.change(Change::TasksRead { host });
            }
        }
    }
}

/// The checks that runs of a combination left with no outcome, since each
/// one's key names a file that its tree does not hold.
#[derive(Clone, Debug)]
pub struct Lacks {
    /// The combination's id.
    pub combination: String,
    /// Each run, by its place among the combination's, with those checks.
    pub lacking: Vec<(usize, Vec<Refused>)>,
}

/// The branch holds on the first of them
/// (`a-key-the-tree-does-not-bear-out-holds-the-branch`). A failure is
/// reported before a hold: where a run of the combination failed on files
/// that it has, or one ahead of it failed and is still to be blamed, nothing
/// is held.
pub(super) fn lacks(draft: &mut Draft, lacks: &Lacks) {
    let on = lacks.lacking.iter().find_map(|(_, l)| l.first());
    let Some((on, file)) = on.and_then(|r| Some((r, r.file.clone()?))) else {
        return;
    };
    let Some(c) = draft.line.candidate(&lacks.combination).cloned() else {
        return;
    };
    if failed_on_its_files(&c) || failure_ahead(&draft.line, &c) {
        return;
    }
    for (run, refused) in &lacks.lacking {
        let Some(mut ended) = c.runs.get(*run).and_then(|r| r.ended.clone()) else {
            continue;
        };
        for r in refused {
            if let Some(CheckOutcome::None { why }) = ended.outcomes.get_mut(&r.task) {
                *why = key_held_why(&r.why);
            }
            if ended.why.as_ref() == Some(&r.why) {
                ended.why = Some(key_held_why(&r.why));
            }
        }
        draft.change(Change::EndReadAgain {
            run: RunRef {
                owner: c.id.clone(),
                run: *run,
            },
            ended: Box::new(ended),
        });
    }
    match &draft.line.doc.key_held {
        Some(hold) => {
            let submissions: Vec<u64> = c
                .submissions
                .iter()
                .filter(|id| !hold.ids.contains(id))
                .copied()
                .collect();
            if !submissions.is_empty() {
                draft.change(Change::KeyHoldJoined { submissions });
            }
        }
        None => draft.change(Change::KeyHeld {
            check: on.task.clone(),
            file,
            why: on.why.clone(),
            combination: c.revision,
            submissions: c.submissions,
        }),
    }
}

/// Each hold of the branch, weighed against the branch's revision.
#[derive(Clone, Debug)]
pub struct Weigh {
    /// The revision, which the branch holds now.
    pub at: Rev,
    /// The held check's inputs differ there from those at the revision that
    /// the hold on a key was read on.
    pub key_changed: bool,
    /// What the branch's own tree still fails for, of what the hold on its
    /// gate names; none where it was not read, or could not be.
    pub gate: Option<GateRead>,
}

/// What a branch's own tree fails for, of what the hold on its gate names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GateRead {
    /// Those of the hold's checks and keys.
    pub left: Vec<GateEntry>,
    /// The submissions of the hold whose own work no longer fails for them.
    pub clear: BTreeSet<u64>,
}

/// Whether the hold on the branch's gate asks for a reading of the branch's
/// tree at `at`: a check only where the branch moved, and a key at each
/// weighing, since a newer sluice may read what an older one could not.
pub fn gate_to_read(line: &crate::line::Line, at: &Rev) -> bool {
    line.doc.gate_held.as_ref().is_some_and(|h| {
        let waits = h.ids.iter().any(|id| queued(line, *id));
        waits && (h.at != *at || h.entries.iter().any(|e| e.why.is_some()))
    })
}

fn queued(line: &crate::line::Line, id: u64) -> bool {
    line.subs.get(&id).is_some_and(|s| !s.state.is_out())
}

pub(super) fn weigh(draft: &mut Draft, weigh: &Weigh) -> Result<(), Refusal> {
    if draft.line.doc.base.as_ref() != Some(&weigh.at) {
        return Err(Refusal::ReadAgain);
    }
    if let Some(hold) = draft.line.doc.key_held.clone() {
        let waits = hold.ids.iter().any(|id| queued(&draft.line, *id));
        let ended = match waits {
            false => Some(None),
            true => (hold.at != weigh.at && weigh.key_changed).then(|| Some(weigh.at.clone())),
        };
        if let Some(revision) = ended {
            draft.change(Change::KeyHoldEnded {
                check: hold.check,
                revision,
            });
        }
    }
    let Some(hold) = draft.line.doc.gate_held.clone() else {
        return Ok(());
    };
    let mut submissions = hold.ids.clone();
    submissions.retain(|id| queued(&draft.line, *id));
    let mut entries = hold.entries.clone();
    let mut at = hold.at.clone();
    let mut revision = None;
    if !submissions.is_empty() {
        if let Some(read) = &weigh.gate {
            if read.left.is_empty() {
                revision = Some(weigh.at.clone());
            } else {
                submissions.retain(|id| !read.clear.contains(id));
                entries.clone_from(&read.left);
                at = weigh.at.clone();
            }
        }
    }
    if revision.is_some() || submissions.is_empty() {
        draft.change(Change::GateHoldEnded { entries, revision });
    } else if entries != hold.entries || submissions != hold.ids || at != hold.at {
        draft.change(Change::GateHoldChanged {
            at,
            entries,
            submissions,
        });
    }
    Ok(())
}

/// Each submission that the hold on a key keeps waiting, and that was not
/// told of it, is told once
/// (`a-key-the-tree-does-not-bear-out-holds-the-branch@96f536086318`).
pub(super) fn tell(draft: &mut Draft) {
    let Some(hold) = &draft.line.doc.key_held else {
        return;
    };
    let kept = draft.line.kept_by_hold().into_iter();
    let submissions: Vec<u64> = kept.filter(|id| !hold.told.contains(id)).collect();
    if !submissions.is_empty() {
        draft.change(Change::HoldTold { submissions });
    }
}

/// The runs of `owner` that a pool's job ended for a refusal that no host
/// has read yet.
pub fn to_confirm(owner: &RunOwner) -> Vec<usize> {
    let mut runs = Vec::new();
    for (n, r) in owner.runs.iter().enumerate() {
        let ended = matches!(r.state, RunState::Ended | RunState::Closed);
        if ended && r.ended.as_ref().is_some_and(unconfirmed) {
            runs.push(n);
        }
    }
    runs
}
