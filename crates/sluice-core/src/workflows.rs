//! Work that changes the forge's workflows, on a computer whose access to the
//! repository may not change them. GitHub refuses each push of such work, so
//! it is refused as it is submitted where the forge says beforehand that the
//! right is lacking, and is sent back once a push of it was refused for that
//! where nothing says.

use anyhow::Result;
use sluice_seams::{bars_workflows, Rev, SettingsRefusal, WORKFLOWS};

use crate::line::Line;
use crate::machine::forming::Gate;
use crate::ops::SubmitRefusal;
use crate::records::{Candidate, CandidateState};
use crate::Sluice;

/// Why work that changes a workflow is refused, and the way that it lands by.
pub const BARRED: &str = "this computer's access to the repository may not change workflows: open \
                          a pull request and merge it at GitHub; Sluice takes the new main from \
                          there";

/// Whether the settings check refused a tree for its workflows alone.
pub fn is_barred(refusals: &[SettingsRefusal]) -> bool {
    !refusals.is_empty() && refusals.iter().all(|r| r.why == BARRED)
}

/// Whether `e`, a push that failed, was refused since who pushes may not
/// change workflows.
fn barred(e: &anyhow::Error) -> bool {
    bars_workflows(&format!("{e:#}"))
}

impl Sluice<'_> {
    /// The workflows that `head`'s own work changes for a branch at `tip`. One
    /// that the head holds as the branch or the default branch does, or as
    /// either did where the head last took it in, is no change of its own.
    fn own_workflows(&self, tip: &Rev, head: &Rev) -> Result<Vec<String>> {
        let branch = self.seams.branch;
        let mut own = branch.changed_in(tip, head, WORKFLOWS)?;
        if own.is_empty() {
            return Ok(own);
        }
        let mut as_in = vec![branch.merge_base(tip, head)?];
        if let Some(name) = self.seams.quarantine.default_branch() {
            if let Some(main) = branch.held(&name)?.filter(|main| main != tip) {
                as_in.push(branch.merge_base(&main, head)?);
                as_in.push(Some(main));
            }
        }
        for at in as_in.iter().flatten() {
            let differ = branch.changed_in(at, head, WORKFLOWS)?;
            own.retain(|file| differ.contains(file));
        }
        Ok(own)
    }

    /// Refuses a submission of `head` to `branch`, whose revision is `tip`,
    /// where its own work changes a workflow and the forge says that this
    /// computer may not. The forge is asked only of work that changes one,
    /// and one that does not answer refuses nothing. Writes nothing.
    pub fn check_workflows(
        &self,
        head: &Rev,
        branch: &str,
        tip: &Rev,
    ) -> Result<std::result::Result<(), SubmitRefusal>> {
        let files = self.own_workflows(tip, head)?;
        if files.is_empty() {
            return Ok(Ok(()));
        }
        let may = self.seams.branch.may_write_workflows(branch);
        let may = may.unwrap_or_else(|e| {
            tracing::warn!(
                sluice.branch = branch,
                "whether this computer may change workflows could not be read: {e:#}"
            );
            None
        });
        Ok(match may {
            Some(false) => Err(SubmitRefusal::Workflows(files)),
            _ => Ok(()),
        })
    }

    /// The refusal of a submission of `head` whose push failed as `e`, where
    /// the remote refused it for its workflows; otherwise `e`.
    pub(crate) fn refused_workflows(
        &self,
        e: anyhow::Error,
        head: &Rev,
        tip: &Rev,
    ) -> Result<SubmitRefusal> {
        let files = match barred(&e) {
            true => self.own_workflows(tip, head)?,
            false => Vec::new(),
        };
        match files.is_empty() {
            true => Err(e),
            false => Ok(SubmitRefusal::Workflows(files)),
        }
    }

    /// Whether the work that `on_tip` lands on a branch at `tip` waits for its
    /// combination, since it changes a workflow and this computer is not known
    /// to have the right: only a combination's submission can be sent back.
    pub(crate) fn workflows_take_the_queue(
        &self,
        branch: &str,
        tip: &Rev,
        on_tip: &Rev,
    ) -> Result<bool> {
        let refs = self.seams.branch;
        Ok(!refs.changed_in(tip, on_tip, WORKFLOWS)?.is_empty()
            && refs.may_write_workflows(branch).unwrap_or(None) != Some(true))
    }

    /// The first of `ids`, submissions of `line` for a branch at `tip`, whose
    /// own work changes a workflow, with those that it changes. A take is
    /// nobody's own work.
    pub(crate) fn changes_workflows(
        &self,
        line: &Line,
        tip: &Rev,
        ids: &[u64],
    ) -> Result<Option<(u64, Vec<String>)>> {
        for id in ids {
            let Some(sub) = line.subs.get(id).filter(|s| s.takes.is_none()) else {
                continue;
            };
            let files = self.own_workflows(tip, &sub.head)?;
            if !files.is_empty() {
                return Ok(Some((*id, files)));
            }
        }
        Ok(None)
    }

    /// Submission `id`, whose own work changes `files`, is sent back by the
    /// settings check of its combination, in the words of a submission refused
    /// for them. A deeper combination that passed with it fails too, since it
    /// would land it all the same. Whether its own combination stands failed.
    pub(crate) fn send_back_workflows(
        &self,
        line: &mut Line,
        gate: &Gate,
        id: u64,
        files: &[String],
        now: &str,
    ) -> Result<bool> {
        let of = |file: &String| SettingsRefusal {
            file: file.clone(),
            why: BARRED.into(),
            ..SettingsRefusal::default()
        };
        let why: Vec<SettingsRefusal> = files.iter().map(of).collect();
        let holds = |c: &&Candidate| {
            let passed = c.state == CandidateState::Passed && c.submissions.contains(&id);
            c.on == gate.at && (c.newest() == id || passed)
        };
        let holding = line.doc.candidates.iter().filter(holds).cloned();
        let mut sent = false;
        for c in holding.collect::<Vec<_>>() {
            // One that failed already waits for its blame.
            let fails = c.state.failed() || self.refuse_own(line, gate, &c, why.clone(), now)?;
            sent |= fails && c.newest() == id;
        }
        Ok(sent)
    }

    /// What follows a push of the combination `id` of `line` that failed as
    /// `e`: where the remote refused it for a workflow, the submission that
    /// changes one is sent back, and no round fails for it. Any other is `e`.
    pub(crate) fn sent_back_or(
        &self,
        line: &mut Line,
        gate: &Gate,
        id: &str,
        e: anyhow::Error,
        now: &str,
    ) -> Result<()> {
        let ids = line.candidate(id).map(|c| c.submissions.clone());
        let Some(ids) = ids.filter(|_| barred(&e)) else {
            return Err(e);
        };
        // One behind work that was sent back already is formed again without it.
        let left = |id: &u64| line.subs.get(id).is_none_or(|s| s.state.is_out());
        if ids.iter().any(left) {
            return Ok(());
        }
        match self.changes_workflows(line, &gate.at, &ids)? {
            Some((sub, files)) if self.send_back_workflows(line, gate, sub, &files, now)? => Ok(()),
            _ => Err(e),
        }
    }
}
