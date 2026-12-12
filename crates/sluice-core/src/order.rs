//! The order of a branch's one chain, as a pure function
//! (`entries-are-ordered-by-priority-then-by-submission`,
//! `every-entry-is-in-the-branchs-one-chain-and-lands-in-its-order`).

use std::collections::{BTreeMap, BTreeSet};

use crate::records::{State, Submission};

/// A submission as ordering sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: u64,
    pub priority: i64,
    pub after: Vec<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Order {
    /// The branch's chain, in landing order.
    pub chain: Vec<u64>,
    /// Submissions whose `after` is neither landed nor ahead of them, which
    /// hold no other (`a-waiting-entry-holds-no-other-entry`).
    pub waiting: BTreeSet<u64>,
    /// Submissions to a manual branch whose head no approval that the gate
    /// counts names: out of the chain, untested, and holding no other
    /// (`a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`).
    pub awaiting_approval: BTreeSet<u64>,
}

/// Order `entries` into the branch's chain.
///
/// - The order of submissions in a combination under test or judged
///   (`pinned`) is kept: priority orders only the rest.
/// - The rest follow by priority, then by order of submission, each only
///   once every `after` is landed or ahead of it in the chain.
/// - An entry the gate holds for an approval (`awaiting`) joins neither the
///   chain nor `waiting`, and a combination holding one pins nothing. Once
///   out of the set, it joins the chain at its place by priority, then by
///   submission; an entry whose `after` awaits an approval waits on it.
pub fn order(
    entries: &[Entry],
    landed: &BTreeSet<u64>,
    pinned: &[Vec<u64>],
    awaiting: &BTreeSet<u64>,
) -> Order {
    let (held, entries): (Vec<&Entry>, Vec<&Entry>) =
        entries.iter().partition(|e| awaiting.contains(&e.id));
    let by_id: BTreeMap<u64, &Entry> = entries.iter().map(|e| (e.id, *e)).collect();
    let pinned: Vec<Vec<u64>> = pinned
        .iter()
        .filter(|c| !c.iter().any(|i| awaiting.contains(i)))
        .cloned()
        .collect();
    let mut chain: Vec<u64> = pinned_prefix(&pinned)
        .into_iter()
        .filter(|i| by_id.contains_key(i))
        .collect();
    let mut rest: Vec<&Entry> = entries
        .iter()
        .copied()
        .filter(|e| !chain.contains(&e.id))
        .collect();
    rest.sort_by_key(|e| (std::cmp::Reverse(e.priority), e.id));
    let mut n = 0;
    while n < rest.len() {
        let e = rest[n];
        if e.after
            .iter()
            .all(|a| landed.contains(a) || chain.contains(a))
        {
            chain.push(e.id);
            rest.remove(n);
            // An admission may free one waiting ahead of it in the sort:
            // start the pass again.
            n = 0;
        } else {
            n += 1;
        }
    }
    Order {
        chain,
        waiting: rest.iter().map(|e| e.id).collect(),
        awaiting_approval: held.iter().map(|e| e.id).collect(),
    }
}

/// The chain of a branch's live submissions `subs`: those still in its
/// queue, ordered by [`order`] with `landed` and the combinations
/// `pinned` on the branch's revision, each pinned only while every one of
/// its submissions is in the queue. What is landing is left out where
/// `landing` is false, as a round leaves it, its landing under way; a
/// reader shown the queue keeps it, ahead of what is still to be tested.
/// What `awaiting` names waits for an approval, out of the chain.
pub fn chain<'a>(
    subs: impl IntoIterator<Item = &'a Submission>,
    landed: &BTreeSet<u64>,
    pinned: &[Vec<u64>],
    landing: bool,
    awaiting: &BTreeSet<u64>,
) -> Order {
    let entries: Vec<Entry> = subs
        .into_iter()
        .filter(|s| !s.state.is_out() && (landing || s.state != State::Landing))
        .map(|s| Entry {
            id: s.id,
            priority: s.priority,
            after: s.after.clone(),
        })
        .collect();
    let ids: BTreeSet<u64> = entries.iter().map(|e| e.id).collect();
    let pinned: Vec<Vec<u64>> = pinned
        .iter()
        .filter(|c| c.iter().all(|i| ids.contains(i)))
        .cloned()
        .collect();
    order(&entries, landed, &pinned, awaiting)
}

/// What is ahead of submission `id` in a branch's queue whose chain is
/// `chain`, `sub` giving each live submission by its number: the chain's
/// submissions before it; for one waiting on an `after`, the whole chain
/// and then each submission it waits on that is still in the queue, as a
/// forecast reads it; and nothing for one out of the queue or not in it.
pub fn ahead_of<'a>(
    id: u64,
    chain: &[u64],
    sub: impl Fn(u64) -> Option<&'a Submission>,
) -> Vec<u64> {
    if let Some(n) = chain.iter().position(|i| *i == id) {
        return chain[..n].to_vec();
    }
    let in_queue = |i: u64| sub(i).is_some_and(|s| !s.state.is_out());
    match sub(id) {
        Some(s) if in_queue(id) => {
            let mut ahead = chain.to_vec();
            for a in &s.after {
                if !ahead.contains(a) && in_queue(*a) {
                    ahead.push(*a);
                }
            }
            ahead
        }
        _ => Vec::new(),
    }
}

/// The pinned submissions, in order: each pinned list keeps its own
/// order, and lists that are not prefixes of one another are merged by
/// order of submission, so no submission under test is put behind one
/// submitted after it.
fn pinned_prefix(pinned: &[Vec<u64>]) -> Vec<u64> {
    let mut lists: Vec<&Vec<u64>> = pinned.iter().filter(|l| !l.is_empty()).collect();
    lists.sort_by_key(|l| std::cmp::Reverse(l.len()));
    let mut kept: Vec<Vec<u64>> = Vec::new();
    for l in lists {
        if !kept.iter().any(|k| k.starts_with(l)) {
            kept.push(l.clone());
        }
    }
    let mut out: Vec<u64> = Vec::new();
    let mut heads: Vec<usize> = vec![0; kept.len()];
    loop {
        let next = kept
            .iter()
            .enumerate()
            .filter_map(|(n, l)| l.get(heads[n]).map(|&id| (id, n)))
            .min();
        let Some((id, n)) = next else { break };
        heads[n] += 1;
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(id: u64) -> Entry {
        Entry {
            id,
            priority: 0,
            after: vec![],
        }
    }

    /// No entry awaiting an approval.
    fn none() -> BTreeSet<u64> {
        BTreeSet::new()
    }

    /// An entry awaiting an approval joins neither the chain nor `waiting`,
    /// and holds no other: one submitted after it is tested in its place,
    /// a combination holding it pins nothing, and one whose `after` names
    /// it waits on its `after`
    /// (`a-manual-branchs-submission-waits-outside-the-chain-until-an-approval-names-its-head@c7c5a90c0d75`,
    /// `a-waiting-entry-holds-no-other-entry@860efbabce8b`).
    #[test]
    fn an_entry_awaiting_an_approval_holds_no_other() {
        let mut behind = e(6);
        behind.after = vec![4];
        let awaiting = BTreeSet::from([4]);
        let o = order(
            &[e(4), e(5), behind],
            &BTreeSet::new(),
            &[vec![4, 5]],
            &awaiting,
        );
        assert_eq!(o.chain, [5]);
        assert_eq!(o.waiting, BTreeSet::from([6]));
        assert_eq!(o.awaiting_approval, BTreeSet::from([4]));
    }

    /// Once its approval counts, an entry joins the chain at its place by
    /// priority, then by submission, ahead of one submitted after it that
    /// was tested while it waited, unless that one is pinned under test
    /// (`entries-are-ordered-by-priority-then-by-submission@0b89e50a40f1`).
    #[test]
    fn an_approved_entry_joins_the_chain_at_its_place() {
        let mut behind = e(6);
        behind.after = vec![4];
        let o = order(
            &[e(4), e(5), behind.clone()],
            &BTreeSet::new(),
            &[],
            &none(),
        );
        assert_eq!(o.chain, [4, 5, 6]);
        assert!(o.waiting.is_empty() && o.awaiting_approval.is_empty());
        let o = order(&[e(4), e(5), behind], &BTreeSet::new(), &[vec![5]], &none());
        assert_eq!(o.chain, [5, 4, 6]);
        let mut urgent = e(7);
        urgent.priority = 1;
        let o = order(&[e(4), e(5), urgent], &BTreeSet::new(), &[], &none());
        assert_eq!(o.chain, [7, 4, 5]);
    }

    #[test]
    fn every_entry_is_in_one_chain_in_order_of_submission() {
        let o = order(&[e(1), e(2), e(3)], &BTreeSet::new(), &[], &none());
        assert_eq!(o.chain, vec![1, 2, 3]);
    }

    #[test]
    fn priority_orders_only_what_is_not_pinned() {
        let mut high = e(3);
        high.priority = 5;
        let o = order(&[e(1), e(2), high], &BTreeSet::new(), &[vec![1]], &none());
        assert_eq!(o.chain, vec![1, 3, 2]);
    }

    #[test]
    fn after_waits_for_landed_or_ahead() {
        let mut first = e(2);
        first.after = vec![3];
        first.priority = 1;
        let mut blocked = e(4);
        blocked.after = vec![9];
        let o = order(&[first, e(3), blocked], &BTreeSet::new(), &[], &none());
        assert_eq!(o.chain, vec![3, 2]);
        assert_eq!(o.waiting, BTreeSet::from([4]));
    }

    fn sub(id: u64, state: &str, priority: i64, after: &[u64]) -> Submission {
        serde_json::from_value(serde_json::json!({
            "schema": crate::records::SUBMISSION_SCHEMA, "id": id, "branch": "main",
            "head": format!("h{id}"), "from": { "agent": "a", "worktree": format!("w{id}") },
            "submitted": "2026-11-07T10:00:00Z", "after": after, "priority": priority,
            "attempt": 1, "state": state,
        }))
        .unwrap()
    }

    /// A round's chain leaves what is landing out, and a reader's keeps it;
    /// what is out of the queue is in neither, and a combination one of
    /// whose submissions left the queue pins nothing.
    #[test]
    fn a_chain_of_submissions_keeps_landing_only_where_asked() {
        let subs = [
            sub(1, "landing", 0, &[]),
            sub(2, "failed", 0, &[]),
            sub(3, "queued", 0, &[]),
            sub(4, "queued", 1, &[]),
        ];
        let landed = BTreeSet::new();
        let pinned = [vec![1], vec![2, 3]];
        assert_eq!(chain(&subs, &landed, &pinned, false, &none()).chain, [4, 3]);
        assert_eq!(
            chain(&subs, &landed, &pinned, true, &none()).chain,
            [1, 4, 3]
        );
    }

    /// Ahead of one in the chain is what precedes it there; ahead of one
    /// waiting on an `after` is the whole chain and then what it waits on that
    /// is in the queue; ahead of one out of the queue, or unknown, is nothing.
    #[test]
    fn ahead_of_follows_the_chain() {
        let subs = [
            sub(1, "queued", 0, &[]),
            sub(2, "queued", 5, &[]),
            sub(3, "queued", 0, &[4]),
            sub(4, "queued", 0, &[9]),
            sub(5, "conflict", 0, &[]),
        ];
        let o = chain(&subs, &BTreeSet::new(), &[], true, &none());
        assert_eq!(o.chain, [2, 1]);
        let get = |i: u64| subs.iter().find(|s| s.id == i);
        assert_eq!(ahead_of(1, &o.chain, get), [2]);
        assert!(ahead_of(2, &o.chain, get).is_empty());
        assert_eq!(ahead_of(3, &o.chain, get), [2, 1, 4]);
        assert_eq!(ahead_of(4, &o.chain, get), [2, 1]);
        assert!(ahead_of(5, &o.chain, get).is_empty());
        assert!(ahead_of(6, &o.chain, get).is_empty());
    }

    #[test]
    fn pinned_lists_merge_by_order_of_submission() {
        let o = order(
            &[e(1), e(2), e(3), e(4)],
            &BTreeSet::new(),
            &[vec![1], vec![1, 3], vec![2]],
            &none(),
        );
        assert_eq!(o.chain, vec![1, 2, 3, 4]);
    }
}
