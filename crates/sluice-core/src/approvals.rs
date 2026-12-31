//! The approvals a manual branch's gate counts: which of its queued
//! submissions wait for the approvals of their head that the gate asks
//! for, and the approvers counted for each
//! (`a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`,
//! `an-approval-lets-through-only-the-artifact-it-names@65f106971a42`,
//! `a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`).
//!
//! An approval is Rollway's record, read through [`Approvals`] at each
//! round and written nowhere of sluice's: the gate counts it for a
//! submission only where it names the submission's head, in the
//! submission's drive, and its approver is one of the branch's
//! `approvers`, or any member where the branch names none. Each approver
//! counts once, however many approvals of the head they give, and a
//! submission waits until the approvers counted number the gate's
//! `approvals`. Where nothing reads approvals none can come, so a submission
//! to such a branch is refused, and its status says why nothing lands.

use std::collections::{BTreeMap, BTreeSet};

use sluice_seams::{Approvals, Rev};

use crate::deliveries::LOCAL;
use crate::ops::SubmitRefusal;
use crate::policy::{Promotion, Rules, POLICY_PATH};
use crate::records::{State, Submission};
use crate::settings::{past_the_queue, Kept};
use crate::Sluice;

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
/// whose head fewer approvals that the gate counts name than its
/// `approvals`, each with the approvers counted for it, distinct and
/// sorted. It asks `approvals` for each one's head in its drive, `local`
/// where it names none, and counts an approver among the gate's
/// `approvers`, or any approver where they are empty. An auto branch asks
/// nothing and gives none. A read that fails is returned as its words, and
/// the caller holds the branch's round.
pub fn awaiting_approval<'a>(
    rules: &Rules,
    subs: impl IntoIterator<Item = &'a Submission>,
    approvals: &dyn Approvals,
) -> Result<BTreeMap<u64, Vec<String>>, String> {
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
) -> Result<BTreeMap<u64, Vec<String>>, String> {
    if rules.policy == Promotion::Auto {
        return Ok(BTreeMap::new());
    }
    let mut awaiting = BTreeMap::new();
    for (id, head, drive, _) in queued.into_iter().filter(|q| before_the_gate(q.3)) {
        let read = approvals
            .approvals(drive.unwrap_or(LOCAL), head.as_str())
            .map_err(|e| format!("{e:#}"))?;
        // A set, so an approver's second approval of the head counts for
        // nothing more, whatever the reader returns.
        let counted: BTreeSet<String> = read
            .into_iter()
            .map(|a| a.approver)
            .filter(|a| rules.approvers.is_empty() || rules.approvers.contains(a))
            .collect();
        if counted.len() < rules.approvals {
            awaiting.insert(id, counted.into_iter().collect());
        }
    }
    Ok(awaiting)
}

/// That the gate `rules` of `of`, a branch or a pattern of them, asks for
/// approvals that nothing reads, with the policy's line.
fn nothing_reads(of: &str, rules: &Rules) -> String {
    let line = rules.policy_line.map(|line| format!(" line {line}"));
    format!(
        "nothing reads approvals yet, so nothing can land here: {of}'s policy is \"manual\" \
         ({POLICY_PATH}{})",
        line.unwrap_or_default()
    )
}

impl Sluice<'_> {
    /// Why nothing can land on `branch`, whose gate is `rules`, and the way
    /// out, where the gate asks for approvals and nothing reads them. No queue
    /// can land the mend: the gate is read from the branch's own revision
    /// (`a-branchs-gate-is-read-from-its-current-revision`).
    pub(crate) fn never_approved(&self, branch: &str, rules: &Rules) -> Option<String> {
        if rules.policy == Promotion::Auto || self.seams.approvals.reads() {
            return None;
        }
        let kept = match &rules.remote {
            Some(remote) => Kept::On(remote),
            None => Kept::Here,
        };
        Some(format!(
            "{}; set policy = \"auto\" there: {}",
            nothing_reads(branch, rules),
            past_the_queue(branch, kept)
        ))
    }

    /// Refuses a submission to `branch`, whose revision is `tip`, where its
    /// gate asks for approvals and nothing reads them, so that it does not
    /// wait for ever. Writes nothing.
    pub fn check_approvals(
        &self,
        branch: &str,
        tip: &Rev,
    ) -> anyhow::Result<Result<(), SubmitRefusal>> {
        let rules = self.rules_in_force(branch, tip)?;
        let why = rules.and_then(|rules| self.never_approved(branch, &rules));
        Ok(why.map_or(Ok(()), |why| Err(SubmitRefusal::NeverApproved(why))))
    }

    /// The warning of the settings check for each table of the policy at
    /// `rev` whose gate asks for approvals, where nothing reads them. It
    /// refuses nothing: only a submission to such a branch is.
    pub(crate) fn warns_never_approved(&self, rev: &Rev) -> anyhow::Result<Vec<String>> {
        if self.seams.approvals.reads() {
            return Ok(Vec::new());
        }
        let tables = self.policy_at(rev)?.map(|p| p.branches).unwrap_or_default();
        let manual = tables.iter().filter(|(_, r)| r.policy == Promotion::Manual);
        Ok(manual.map(|(of, rules)| nothing_reads(of, rules)).collect())
    }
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
        let none = |ids: &[u64]| -> BTreeMap<u64, Vec<String>> {
            ids.iter().map(|i| (*i, Vec::new())).collect()
        };
        assert_eq!(read(&named), none(&[4, 5]));
        f.approvals.approve("local", &head(4), "member-91c2");
        assert_eq!(read(&named), none(&[4, 5]));
        assert_eq!(read(&manual(&[])), none(&[5]));
        f.approvals.approve("local", &head(4), "member-7f3a");
        f.approvals.approve("local", &head(5), "member-7f3a");
        assert_eq!(read(&named), none(&[5]));
        f.approvals.approve("acme", &head(5), "member-7f3a");
        assert!(read(&named).is_empty());
    }

    /// With `approvals = 2`, one approver's two approvals of a head leave
    /// it waiting with that approver counted once, and a second approver's
    /// approval lets it through, with approvers named and with none
    /// (`a-manual-gate-asks-for-a-number-of-approvals-one-unless-set@882eb460356b`).
    #[test]
    fn a_gate_counts_one_approval_from_each_approver_up_to_its_number() {
        for named in [&["member-7f3a", "member-91c2", "member-c044"][..], &[]] {
            let f = Fakes::new();
            let subs = [sub(4, "queued", None)];
            let two = Rules {
                approvals: 2,
                ..manual(named)
            };
            let read = || awaiting_approval(&two, &subs, &f.approvals).unwrap();
            assert_eq!(read(), BTreeMap::from([(4, Vec::new())]));
            f.approvals.approve("local", &head(4), "member-7f3a");
            f.approvals.approve("local", &head(4), "member-7f3a");
            assert_eq!(
                read(),
                BTreeMap::from([(4, vec!["member-7f3a".to_string()])]),
                "{named:?}"
            );
            f.approvals.approve("local", &head(4), "member-91c2");
            assert!(read().is_empty(), "{named:?}");
        }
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
        assert_eq!(awaiting, BTreeMap::from([(8, Vec::new())]));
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
            Ok(BTreeMap::new())
        );
        assert_eq!(
            awaiting_approval(&manual(&[]), &subs, &f.approvals),
            Err("this host reads no approvals".into())
        );
    }
}
