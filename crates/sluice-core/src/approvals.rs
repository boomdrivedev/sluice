//! The approvals a manual branch's gate counts: which of its queued
//! submissions wait for an approval of their head
//! (`a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`,
//! `an-approval-lets-through-only-the-artifact-it-names@65f106971a42`).
//!
//! An approval is Rollway's record, read through [`Approvals`] at each
//! round and written nowhere of sluice's: the gate counts it for a
//! submission only where it names the submission's head, in the
//! submission's drive, and its approver is one of the branch's
//! `approvers`, or any member where the branch names none.

use std::collections::BTreeSet;

use sluice_seams::{Approvals, Rev};

use crate::deliveries::LOCAL;
use crate::policy::{Promotion, Rules};
use crate::records::{State, Submission};

/// Whether a submission in `state` is in its branch's queue on its way to
/// the gate: queued, waiting on its `after`, under test, or passed and
/// not yet landing. What is landing is past the gate, and what is out of
/// the queue is no longer the gate's.
pub fn before_the_gate(state: State) -> bool {
    matches!(
        state,
        State::Queued | State::Waiting | State::Testing | State::Passed
    )
}

/// The queued submissions of `subs`, on a branch whose gate is `rules`,
/// whose head no approval that the gate counts names. It asks `approvals`
/// for each one's head in its drive, `local` where it names none, and
/// counts an approver among the gate's `approvers`, or any approver where
/// they are empty. An auto branch asks nothing and gives none. A read that
/// fails is returned as its words, and the caller holds the branch's round
/// (design.md D4).
pub fn awaiting_approval<'a>(
    rules: &Rules,
    subs: impl IntoIterator<Item = &'a Submission>,
    approvals: &dyn Approvals,
) -> Result<BTreeSet<u64>, String> {
    let queued = subs
        .into_iter()
        .map(|s| (s.id, &s.head, s.drive.as_deref(), s.state));
    awaiting_of(rules, queued, approvals)
}

/// [`awaiting_approval`] of each submission as its number, head, drive and
/// state, as a forecast holds them.
pub(crate) fn awaiting_of<'a>(
    rules: &Rules,
    queued: impl IntoIterator<Item = (u64, &'a Rev, Option<&'a str>, State)>,
    approvals: &dyn Approvals,
) -> Result<BTreeSet<u64>, String> {
    if rules.policy == Promotion::Auto {
        return Ok(BTreeSet::new());
    }
    let mut awaiting = BTreeSet::new();
    for (id, head, drive, _) in queued.into_iter().filter(|q| before_the_gate(q.3)) {
        let approvers = approvals
            .approvers(drive.unwrap_or(LOCAL), head.as_str())
            .map_err(|e| format!("{e:#}"))?;
        let counted = approvers
            .iter()
            .any(|a| rules.approvers.is_empty() || rules.approvers.contains(a));
        if !counted {
            awaiting.insert(id);
        }
    }
    Ok(awaiting)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sluice_fakes::Fakes;

    /// A full head for submission `id`.
    fn head(id: u64) -> String {
        format!("{id:040x}")
    }

    fn sub(id: u64, state: &str, drive: Option<&str>) -> Submission {
        serde_json::from_value(serde_json::json!({
            "schema": crate::records::SUBMISSION_SCHEMA, "id": id, "branch": "main",
            "head": head(id), "from": { "agent": "a", "worktree": format!("w{id}") },
            "submitted": "2026-12-12T10:00:00Z", "after": [], "priority": 0,
            "attempt": 1, "state": state, "drive": drive,
        }))
        .unwrap()
    }

    fn manual(approvers: &[&str]) -> Rules {
        Rules {
            policy: Promotion::Manual,
            approvers: approvers.iter().map(|a| a.to_string()).collect(),
            ..Rules::default()
        }
    }

    /// An approval counts only by one of the gate's approvers, or by any
    /// member where the gate names none, and only in the submission's own
    /// drive; what is landing or out of the queue is not asked.
    #[test]
    fn an_approval_counts_only_by_an_approver_of_the_gate() {
        let f = Fakes::new();
        let subs = [
            sub(4, "queued", None),
            sub(5, "testing", Some("acme")),
            sub(6, "landing", None),
            sub(7, "failed", None),
        ];
        let named = manual(&["member-7f3a"]);
        let read = |rules: &Rules| awaiting_approval(rules, &subs, &f.approvals).unwrap();
        assert_eq!(read(&named), BTreeSet::from([4, 5]));
        f.approvals.approve("local", &head(4), "member-91c2");
        assert_eq!(read(&named), BTreeSet::from([4, 5]));
        assert_eq!(read(&manual(&[])), BTreeSet::from([5]));
        f.approvals.approve("local", &head(4), "member-7f3a");
        f.approvals.approve("local", &head(5), "member-7f3a");
        assert_eq!(read(&named), BTreeSet::from([5]));
        f.approvals.approve("acme", &head(5), "member-7f3a");
        assert!(read(&named).is_empty());
    }

    /// A new head is a new artifact: an approval of an earlier head of the
    /// same work counts for nothing.
    #[test]
    fn an_approval_of_another_head_counts_for_nothing() {
        let f = Fakes::new();
        let earlier = "abc1234".to_string() + &"0".repeat(33);
        f.approvals.approve("local", &earlier, "member-7f3a");
        let again = sub(8, "queued", None);
        let awaiting = awaiting_approval(&manual(&[]), [&again], &f.approvals).unwrap();
        assert_eq!(awaiting, BTreeSet::from([8]));
    }

    /// An auto branch asks for no approval, so a host that cannot read
    /// them holds none of its submissions; a manual branch's read that
    /// fails is returned as its words.
    #[test]
    fn an_auto_branch_reads_no_approval() {
        let f = Fakes::new();
        f.approvals.unread(Some("this host reads no approvals"));
        let subs = [sub(4, "queued", None)];
        let auto = Rules {
            approvers: vec!["member-7f3a".into()],
            ..Rules::default()
        };
        assert_eq!(
            awaiting_approval(&auto, &subs, &f.approvals),
            Ok(BTreeSet::new())
        );
        assert_eq!(
            awaiting_approval(&manual(&[]), &subs, &f.approvals),
            Err("this host reads no approvals".into())
        );
    }
}
