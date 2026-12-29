//! The lead asks for the branch's own list of checks at its newest merged
//! commit (`the-policy-names-the-checks-that-run-after-each-merge@a2f57776ffc8`).
//! It comes just before the last step of a round, which runs what it asks for
//! with everything else that was asked for.

use sluice_seams::{ListRead, TasksOf};

use super::*;
use crate::asked::AskedFor;
use crate::machine::asks;
use crate::turns::OrWaits;

/// How long the lead waits, in seconds, before it asks a runner that could not
/// list the tasks of a merged commit once more.
const LISTED_AGAIN_AFTER: f64 = 60.0;

/// The branch's list, and the merged commit where it has yet to be asked for.
pub(crate) struct OwedList {
    pub merged: Rev,
    pub list: Vec<String>,
}

impl Sluice<'_> {
    /// The list of `line`'s branch by its policy at `tip`, its current
    /// revision, where it has names, `tip` holds the newest merge, and no ask
    /// of the list stands there.
    pub(crate) fn due_list_at(&self, line: &Line, tip: &Rev) -> Result<Option<OwedList>> {
        let merged = line.doc.merged.as_ref();
        let Some(merged) = merged.filter(|at| !line.doc.list_asked_at(at)) else {
            return Ok(None);
        };
        let list = match self.rules_in_force(&line.branch, tip)? {
            Some(rules) => rules.after_merge,
            None => return Ok(None),
        };
        if list.is_empty() || !self.commit_holds(tip, merged)? {
            return Ok(None);
        }
        Ok(Some(OwedList {
            merged: merged.clone(),
            list,
        }))
    }

    /// [`Sluice::due_list_at`] that is to be looked at: none where this host
    /// read that no name of it has a task there, or was refused the tasks
    /// less than a minute ago.
    fn owed_list_at(&self, line: &Line, tip: &Rev) -> Result<Option<OwedList>> {
        let Some(due) = self.due_list_at(line, tip)? else {
            return Ok(None);
        };
        let read = line.own.list_read.as_ref();
        let read = read.filter(|r| r.merged == due.merged && r.list == due.list);
        let over = read.is_some_and(|read| match read.nothing {
            Some(_) => read.has_no_check(),
            None => seconds_since(&read.at, &self.now()).is_some_and(|s| s < LISTED_AGAIN_AFTER),
        });
        Ok((!over).then_some(due))
    }

    /// [`Sluice::owed_list_at`] the revision that the branch's records last
    /// saw, by which [`Sluice::ask_list`] reads the list too, where the list
    /// is to be asked for now: no run of it is under way. The branch itself is
    /// read only where the list is owed, to learn that it is there, so an idle
    /// pass reads no branch for it (`an-idle-tick-starts-no-process`).
    pub(crate) fn owed_list(&self, line: &Line) -> Result<Option<OwedList>> {
        // Told by the records alone on a branch with nothing owed.
        let merged = line.doc.merged.as_ref();
        if merged.is_none_or(|at| line.doc.list_asked_at(at)) || line.doc.list_goes() {
            return Ok(None);
        }
        let Some(base) = line.doc.base.as_ref() else {
            return Ok(None);
        };
        let Some(owed) = self.owed_list_at(line, base)? else {
            return Ok(None);
        };
        let there = self.seams.branch.held(&line.branch)?.is_some();
        Ok(there.then_some(owed))
    }

    /// Whether the owed list of `line`'s branch is work of this host: it
    /// leads the branch or is to take it, or it has not looked in a round
    /// since the merge. Another lead asks for it, and this host only watches
    /// that the lead is there. A list that cannot be read is no work.
    pub(crate) fn owes_list(&self, line: &Line) -> bool {
        let Ok(Some(owed)) = self.owed_list(line) else {
            return false;
        };
        let another = line.doc.lead.as_ref().is_some_and(|l| *l != self.peer.name);
        !another
            || line.own.list_left_to_lead.as_ref() != Some(&owed.merged)
            || matches!(self.sight(line).map(|s| s.next()), Ok(Next::Takes))
    }

    /// Another host leads `line`'s branch: `owed`, where its list is yet to be
    /// asked for, is that host's to ask for.
    pub(super) fn leave_list(&self, line: &Line, owed: Option<OwedList>) -> Result<()> {
        let left = owed.map(|o| o.merged);
        if left == line.own.list_left_to_lead {
            return Ok(());
        }
        let note = &mut |own: &mut sluice_seams::Own| own.list_left_to_lead.clone_from(&left);
        self.seams.state.change_own(&line.branch, note)
    }

    /// The lead's ask for the branch's list, whose failure is its own: it is
    /// logged and fails no round.
    pub(super) fn ask_list(&self, branch: &str) -> Result<()> {
        self.aside(branch, || self.ask_list_now(branch))?;
        Ok(())
    }

    fn ask_list_now(&self, branch: &str) -> Result<()> {
        let line = self.read_line(branch)?;
        let Some(base) = line.doc.base.clone() else {
            return Ok(());
        };
        if line.doc.list_goes() || self.seams.branch.held(branch)?.is_none() {
            return Ok(());
        }
        let Some(owed) = self.owed_list_at(&line, &base)? else {
            return Ok(());
        };
        let Some(policy) = self.policy_at(&base)? else {
            return Ok(());
        };
        let _span = info_span!("sluice.after_merge").entered();
        let held = self.seams.tests.tasks_of(&TasksOf {
            required: owed.list.clone(),
            tests: policy.tests.clone(),
            at: owed.merged.clone(),
            run_alone: true,
        });
        let mut checks = Vec::new();
        let nothing = held.as_ref().ok().map(|held| {
            let mut nothing = BTreeMap::new();
            for check in &owed.list {
                let of = held.get(check).cloned().unwrap_or_default();
                if of.tasks.is_empty() {
                    nothing.insert(check.clone(), of.kept_out);
                    continue;
                }
                let tasks: BTreeSet<String> = of.tasks.into_iter().collect();
                checks.push(AskedFor {
                    check: check.clone(),
                    tasks: tasks.into_iter().collect(),
                });
            }
            nothing
        });
        let read = ListRead {
            merged: owed.merged.clone(),
            list: owed.list.clone(),
            at: self.now(),
            nothing,
        };
        let note = &mut |own: &mut sluice_seams::Own| own.list_read = Some(read.clone());
        self.seams.state.change_own(branch, note)?;
        held.with_context(|| {
            format!(
                "the tasks of {branch}'s after_merge at {} could not be listed",
                owed.merged.short()
            )
        })?;
        if checks.is_empty() {
            return Ok(());
        }
        let rules = self.gate(branch, &base)?;
        let home = self.home_system(&base)?;
        self.update(branch, |line| {
            let ask = asks::AskList {
                gate: self.gate_at(line, &rules, home.as_deref())?,
                merged: owed.merged.clone(),
                checks: checks.clone(),
            };
            self.settle(line, &self.now(), Request::AskList(ask))
                .or_waits()?;
            Ok(())
        })
    }
}
