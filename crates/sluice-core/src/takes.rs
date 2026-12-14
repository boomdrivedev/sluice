//! A branch sluice made from another follows it: each landing on the base
//! is taken into it, through its own queue and gate, with no agent and no
//! call to a remote beyond the landing's own
//! (`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`,
//! `a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

use anyhow::Result;

use crate::line::Line;
use crate::policy::Rules;
use crate::records::BranchDoc;
use crate::Sluice;

/// The base a branch follows: the branch its records say sluice made it
/// from, where its rules at its revision give `follow_base`; `None` for a
/// branch sluice did not make, one whose rules opt out, and one with no
/// rules there.
pub(crate) fn followed(doc: &BranchDoc, rules: Option<&Rules>) -> Option<String> {
    doc.made_from
        .clone()
        .filter(|_| rules.is_some_and(|r| r.follow_base))
}

impl Sluice<'_> {
    /// The base `branch` follows: its records' `made_from`, read as the
    /// host holds them, where the rules for it at its revision as the host
    /// holds it give `follow_base`; `None` otherwise, and for a branch the
    /// host holds no revision of. It asks no remote and fetches nothing.
    pub fn follows(&self, branch: &str) -> Result<Option<String>> {
        let line = Line::load(branch, self.seams.state.read_held(branch)?)?;
        if line.doc.made_from.is_none() {
            return Ok(None);
        }
        let Some(at) = self.seams.branch.held(branch)? else {
            return Ok(None);
        };
        Ok(followed(&line.doc, self.rules_at(branch, &at)?.as_ref()))
    }
}
