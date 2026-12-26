//! Who leads a branch, from what a host sees now: the live connection, which
//! says who is there, and its own remotes. All of it comes as plain values
//! through one seam, and no event says any of it
//! (`only-a-branchs-lead-decides-for-the-branch@14ac211cb757`).

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// What a host sees of the lead of one branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sight {
    /// The cloud that gives the branch's events their order.
    pub cloud: Cloud,
    /// Who leads.
    pub lead: Lead,
    /// The remote refused this host's last move of the branch's lead ref, and
    /// whether its wait for the next has ended.
    pub refused: Option<Waited>,
    /// How long a lead may be away.
    pub lease: Duration,
}

/// The cloud, as a host sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cloud {
    /// None is set up, or the branch has no remote: one computer has it.
    None,
    /// It does not answer, so nobody is known to be gone.
    Away,
    /// It is connected.
    Here,
}

/// Who leads a branch, as another process sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lead {
    /// Nobody did yet.
    Nobody,
    /// This process, in its own term.
    This,
    /// Another process.
    Other {
        /// How long this host, itself connected all that time, did not see
        /// it; none while it is connected.
        unseen: Option<Duration>,
        /// How long it has said that it can not push to the branch's
        /// repository; none where it can.
        barred: Option<Duration>,
        /// How long this host has seen that the branch's policy does not let
        /// it lead; none where it does.
        unfit: Option<Duration>,
    },
    /// Another computer, which the branch's lead ref names where no cloud is
    /// set up.
    Computer(String),
}

/// Whether a wait has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waited {
    /// It goes on.
    NotYet,
    /// It ended.
    Ended,
}

/// What a host does about the lead of a branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// It leads, and goes on.
    Leads,
    /// It does nothing.
    Waits,
    /// It pushes nothing to the remote, and takes a term once that was
    /// answered.
    Takes,
    /// This other computer leads, until a person moves the lead.
    LedBy(String),
}

impl Sight {
    /// What the host does next. A quiet lead that is connected and can push
    /// stays the lead. One that can not push, or that the policy does not let
    /// lead, counts as away.
    pub fn next(&self) -> Next {
        let (unseen, absent) = match (&self.lead, self.cloud) {
            (Lead::This, _) => return Next::Leads,
            (Lead::Computer(name), _) => return Next::LedBy(name.clone()),
            // One computer reads its own processes.
            (_, Cloud::None) => return Next::Takes,
            (_, Cloud::Away) => return Next::Waits,
            (Lead::Nobody, Cloud::Here) => (Some(self.lease), None),
            (
                Lead::Other {
                    unseen,
                    barred,
                    unfit,
                },
                Cloud::Here,
            ) => (*unseen, (*barred).max(*unfit)),
        };
        let gone = unseen.max(absent).is_some_and(|away| away >= self.lease);
        // Two hosts that the remote refuses do not take the branch from each
        // other again and again.
        let held = self.refused == Some(Waited::NotYet) && unseen.is_none();
        match gone && !held {
            true => Next::Takes,
            false => Next::Waits,
        }
    }
}

/// What a lead does after the lead ref did not hold the value that its push
/// expected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reread {
    /// Another host leads, and it stops.
    Stops,
    /// It moves the ref from the value just read, and reads the branch.
    Moves,
    /// Its earlier move arrived: it reads the branch and goes on.
    GoesOn,
}

/// What the lead `own`, by its computer and its term, does where the lead ref
/// now names `found`, or nobody. A push of an old lead that arrived late can
/// have left a lower term there.
pub fn reread(own: (&str, u64), found: Option<(&str, u64)>) -> Reread {
    match found {
        Some(found) if found == own => Reread::GoesOn,
        Some((_, term)) if term >= own.1 => Reread::Stops,
        _ => Reread::Moves,
    }
}

/// How long a host waits after a first refusal. Each further one in a row
/// doubles it, up to the lease.
const FIRST: Duration = Duration::from_secs(5);

/// The refusals of one thing, in a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Row {
    times: u32,
    last: Duration,
}

/// What this process can not push to. It says the repositories of it on its
/// live connection, and nothing of it is stored. Times are since the process
/// began.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Barred {
    /// The repositories whose remote it does not reach, or whose remote
    /// refuses its credential.
    remotes: BTreeMap<String, Row>,
    /// The branches whose lead ref the remote did not let it move, though its
    /// value was the one expected.
    refs: BTreeMap<(String, String), Row>,
    /// The repositories whose remote let it move a lead ref since it started.
    moves: BTreeSet<String>,
}

impl Barred {
    /// The remote of `repository` was not reached, or refused the credential.
    pub fn unreached(&mut self, repository: &str, now: Duration) {
        again(self.remotes.entry(repository.into()), now);
    }

    /// The remote of `repository` refused to move the lead ref of `branch`.
    pub fn refused(&mut self, repository: &str, branch: &str, now: Duration) {
        again(self.refs.entry((repository.into(), branch.into())), now);
    }

    /// The remote of `repository` answered a push, one that changes nothing
    /// among them. That clears no refused move of a lead ref.
    pub fn answered(&mut self, repository: &str) {
        self.remotes.remove(repository);
    }

    /// The remote of `repository` moved the lead ref of `branch`.
    pub fn moved(&mut self, repository: &str, branch: &str) {
        self.answered(repository);
        self.moves.insert(repository.into());
        self.refs.remove(&(repository.into(), branch.into()));
    }

    /// The repositories that it says it can not push to. A remote that moved
    /// one lead ref of a repository for it and refuses another is one that it
    /// can push to: the refusal is of that branch alone.
    pub fn repositories(&self) -> Vec<&str> {
        let refs = self.refs.keys().map(|(repository, _)| repository);
        let refs = refs.filter(|repository| !self.moves.contains(*repository));
        let mut all: Vec<&str> = self
            .remotes
            .keys()
            .chain(refs)
            .map(String::as_str)
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Whether it may ask the remote of `repository` again.
    pub fn may_ask(&self, repository: &str, lease: Duration, now: Duration) -> bool {
        let row = self.remotes.get(repository);
        row.is_none_or(|row| row.ended(lease, now))
    }

    /// Its last move of the lead ref of `branch` was refused, and whether its
    /// wait for the next has ended.
    pub fn of_ref(
        &self,
        repository: &str,
        branch: &str,
        lease: Duration,
        now: Duration,
    ) -> Option<Waited> {
        let row = self.refs.get(&(repository.into(), branch.into()))?;
        Some(match row.ended(lease, now) {
            true => Waited::Ended,
            false => Waited::NotYet,
        })
    }
}

impl Row {
    fn ended(&self, lease: Duration, now: Duration) -> bool {
        let doubled = FIRST.saturating_mul(1 << (self.times - 1).min(16));
        now.saturating_sub(self.last) >= doubled.min(lease)
    }
}

fn again<K: Ord>(row: std::collections::btree_map::Entry<'_, K, Row>, now: Duration) {
    let row = row.or_insert(Row {
        times: 0,
        last: now,
    });
    row.times += 1;
    row.last = now;
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEASE: Duration = Duration::from_secs(300);

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn next(cloud: Cloud, unseen: Option<u64>, barred: Option<u64>, own: Option<Waited>) -> Next {
        let lead = Lead::Other {
            unseen: unseen.map(secs),
            barred: barred.map(secs),
            unfit: None,
        };
        let sight = Sight {
            cloud,
            lead,
            refused: own,
            lease: LEASE,
        };
        sight.next()
    }

    #[test]
    fn a_lead_that_may_not_lead_goes_after_the_lease() {
        let of = |unfit: u64, cloud| {
            let lead = Lead::Other {
                unseen: None,
                barred: None,
                unfit: Some(secs(unfit)),
            };
            let sight = Sight {
                cloud,
                lead,
                refused: None,
                lease: LEASE,
            };
            sight.next()
        };
        assert_eq!(of(299, Cloud::Here), Next::Waits);
        assert_eq!(of(300, Cloud::Here), Next::Takes);
        assert_eq!(of(900, Cloud::Away), Next::Waits);
    }

    #[test]
    fn a_lead_goes_once_it_is_away_or_can_not_push_for_the_lease() {
        use Cloud::{Away, Here};
        assert_eq!(next(Here, None, None, None), Next::Waits);
        assert_eq!(next(Here, Some(299), None, None), Next::Waits);
        assert_eq!(next(Here, Some(300), None, None), Next::Takes);
        assert_eq!(next(Here, None, Some(299), None), Next::Waits);
        assert_eq!(next(Here, None, Some(300), None), Next::Takes);
        // While the cloud is away, nobody is declared gone.
        assert_eq!(next(Away, Some(900), Some(900), None), Next::Waits);
        // One computer reads its own processes.
        assert_eq!(next(Cloud::None, None, None, None), Next::Takes);
        // One that the remote refuses too waits its own time, unless the lead
        // is not there at all.
        let own = Some(Waited::NotYet);
        assert_eq!(next(Here, None, Some(300), own), Next::Waits);
        assert_eq!(next(Here, Some(300), None, own), Next::Takes);
        assert_eq!(
            next(Here, None, Some(300), Some(Waited::Ended)),
            Next::Takes
        );
    }

    #[test]
    fn another_computer_leads_until_a_person_moves_the_lead() {
        let sight = Sight {
            cloud: Cloud::None,
            lead: Lead::Computer("studio".into()),
            refused: None,
            lease: LEASE,
        };
        assert_eq!(sight.next(), Next::LedBy("studio".into()));
    }

    #[test]
    fn a_lead_ref_that_changed_says_who_leads() {
        let own = ("studio", 7);
        assert_eq!(reread(own, Some(("studio", 7))), Reread::GoesOn);
        assert_eq!(reread(own, Some(("laptop", 7))), Reread::Stops);
        assert_eq!(reread(own, Some(("laptop", 8))), Reread::Stops);
        assert_eq!(reread(own, Some(("studio", 8))), Reread::Stops);
        assert_eq!(reread(own, Some(("laptop", 6))), Reread::Moves);
        assert_eq!(reread(own, None), Reread::Moves);
    }

    /// A remote that refuses the lead ref of one branch, and moves that of
    /// another, takes no other branch of the repository from its lead.
    #[test]
    fn a_ref_refused_beside_one_that_moves_is_of_its_branch_alone() {
        let mut own = Barred::default();
        own.refused("o/r", "main", secs(0));
        assert_eq!(own.repositories(), ["o/r"]);
        own.moved("o/r", "next");
        assert!(own.repositories().is_empty());
        own.refused("o/r", "main", secs(9));
        assert!(own.repositories().is_empty());
        let waits = own.of_ref("o/r", "main", LEASE, secs(10));
        assert_eq!(waits, Some(Waited::NotYet));
    }

    #[test]
    fn a_refused_lead_ref_is_cleared_by_its_own_move_alone() {
        let mut own = Barred::default();
        own.refused("o/r", "main", secs(0));
        own.unreached("o/r", secs(0));
        assert_eq!(own.repositories(), ["o/r"]);
        own.answered("o/r");
        assert!(own.may_ask("o/r", LEASE, secs(0)));
        let of = |own: &Barred, now| own.of_ref("o/r", "main", LEASE, secs(now));
        assert_eq!(own.repositories(), ["o/r"], "an answer moves no ref");
        assert_eq!(of(&own, 4), Some(Waited::NotYet));
        assert_eq!(of(&own, 5), Some(Waited::Ended));
        // Each further refusal doubles the wait, up to the lease.
        own.refused("o/r", "main", secs(10));
        assert_eq!(of(&own, 19), Some(Waited::NotYet));
        assert_eq!(of(&own, 20), Some(Waited::Ended));
        for _ in 0..20 {
            own.refused("o/r", "main", secs(100));
        }
        assert_eq!(of(&own, 399), Some(Waited::NotYet));
        assert_eq!(of(&own, 400), Some(Waited::Ended));
        own.moved("o/r", "main");
        assert!(own.repositories().is_empty());
        assert_eq!(of(&own, 400), None);
    }
}
