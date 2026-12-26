//! Who is connected, in memory: a test connects and disconnects hosts, lets
//! time pass, takes the cloud away, or has it refuse this computer. With
//! nothing scripted no cloud is set up, so this computer is alone. Every
//! branch has the one answer, but those that a test makes this computer's
//! own. Its clock is the process's, which only the test moves.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use sluice_seams::connected::{Connected, Connections, Facts, Here, Host, OLDEST};

type Tell = Arc<dyn Fn() + Send + Sync>;

/// The stand-in for [`Connections`].
#[derive(Default)]
pub struct FakeConnections {
    state: Mutex<State>,
    told: Mutex<Vec<Tell>>,
}

/// Each time is since the process began.
#[derive(Default)]
struct State {
    now: Duration,
    cloud: Cloud,
    /// The branches with no remote.
    own: BTreeSet<String>,
}

#[derive(Default)]
enum Cloud {
    #[default]
    NotSetUp,
    Away,
    Refuses(String),
    Here(Seen),
}

/// What this computer saw since it connected.
struct Seen {
    since: Duration,
    /// When the list was last read.
    read: Duration,
    hosts: BTreeMap<String, There>,
    left: BTreeMap<String, Duration>,
}

struct There {
    since: Duration,
    last_seen_at: String,
    facts: Facts,
    barred: BTreeMap<String, Duration>,
}

fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl FakeConnections {
    /// This computer connects, and sees nobody yet: what it saw before
    /// counts no more.
    pub fn connect(&self) {
        let mut state = held(&self.state);
        state.cloud = Cloud::Here(Seen {
            since: state.now,
            read: state.now,
            hosts: BTreeMap::new(),
            left: BTreeMap::new(),
        });
        drop(state);
        self.tell();
    }

    /// The store cannot be reached.
    pub fn lose(&self) {
        held(&self.state).cloud = Cloud::Away;
        self.tell();
    }

    /// The cloud refuses this computer's connect, in `words`.
    pub fn refuse(&self, words: &str) {
        held(&self.state).cloud = Cloud::Refuses(words.into());
        self.tell();
    }

    /// `branch` has no remote, so no other computer is looked for.
    pub fn own(&self, branch: &str) {
        held(&self.state).own.insert(branch.into());
        self.tell();
    }

    /// The cloud's list is read now and all along while `time` passes.
    pub fn pass(&self, time: Duration) {
        let mut state = held(&self.state);
        let before = state.now;
        state.now += time;
        let now = state.now;
        let anew = match &mut state.cloud {
            Cloud::Here(seen) => {
                let anew = seen.read_at(before);
                seen.read = now;
                anew
            }
            _ => false,
        };
        drop(state);
        if anew {
            self.tell();
        }
    }

    /// `time` passes, and the cloud's list is not read again, so it grows
    /// old. Past [`OLDEST`] nobody knows who is there.
    pub fn pass_unread(&self, time: Duration) {
        let mut state = held(&self.state);
        let before = state.now;
        state.now += time;
        let aged = match &state.cloud {
            Cloud::Here(seen) => !seen.old(before) && seen.old(state.now),
            _ => false,
        };
        drop(state);
        if aged {
            self.tell();
        }
    }

    /// The list, read now, holds `name` with `facts`, last seen by the cloud
    /// at `last_seen_at`. A host that was there already keeps its counts, and
    /// where its facts are the same too, nobody is told.
    pub fn arrive(&self, name: &str, last_seen_at: &str, facts: Facts) {
        self.read(|seen, now| {
            seen.left.remove(name);
            let before = seen.hosts.remove(name);
            let changed = before.as_ref().is_none_or(|b| b.facts != facts);
            let (since, was) = before.map_or((now, BTreeMap::new()), |b| (b.since, b.barred));
            let barred = |repository: &String| {
                let since = was.get(repository).copied().unwrap_or(now);
                (repository.clone(), since)
            };
            let there = There {
                since,
                last_seen_at: last_seen_at.into(),
                barred: facts.unpushable.iter().map(barred).collect(),
                facts,
            };
            seen.hosts.insert(name.into(), there);
            changed
        });
    }

    /// The list, read now, holds `name` no more.
    pub fn leave(&self, name: &str) {
        self.read(|seen, now| {
            let left = seen.hosts.remove(name).is_some();
            if left {
                seen.left.insert(name.into(), now);
            }
            left
        });
    }

    /// Reads the list now, as `change` makes it, and tells where it says that
    /// something changed.
    fn read(&self, change: impl FnOnce(&mut Seen, Duration) -> bool) {
        let mut state = held(&self.state);
        let now = state.now;
        let Cloud::Here(seen) = &mut state.cloud else {
            panic!("this computer is not connected");
        };
        let anew = seen.read_at(now);
        let changed = change(seen, now) || anew;
        drop(state);
        if changed {
            self.tell();
        }
    }

    /// Tells with no lock held, so that whoever is told can read again.
    fn tell(&self) {
        let told = held(&self.told).clone();
        told.iter().for_each(|tell| tell());
    }
}

impl Seen {
    /// Whether the list is older than it may be at `now`.
    fn old(&self, now: Duration) -> bool {
        now - self.read > OLDEST
    }

    /// The list is read at `now`. One that had grown too old starts every
    /// count again, as a reconnect does, and gives true.
    fn read_at(&mut self, now: Duration) -> bool {
        let anew = self.old(now);
        self.read = now;
        if anew {
            self.since = now;
            self.left.clear();
            for there in self.hosts.values_mut() {
                there.since = now;
                there.barred.values_mut().for_each(|since| *since = now);
            }
        }
        anew
    }

    fn at(&self, now: Duration) -> Here {
        let host = |(name, there): (&String, &There)| {
            let barred = there.barred.iter();
            let host = Host {
                connected_for: self.read - there.since,
                last_seen_at: there.last_seen_at.clone(),
                facts: there.facts.clone(),
                barred: barred.map(|(r, s)| (r.clone(), self.read - *s)).collect(),
            };
            (name.clone(), host)
        };
        let left = self.left.iter();
        Here {
            age: now - self.read,
            connected_for: self.read - self.since,
            hosts: self.hosts.iter().map(host).collect(),
            left: left.map(|(n, s)| (n.clone(), self.read - *s)).collect(),
        }
    }
}

impl Connections for FakeConnections {
    fn connected(&self, branch: &str) -> Connected {
        let state = held(&self.state);
        if state.own.contains(branch) {
            return Connected::Alone;
        }
        match &state.cloud {
            Cloud::NotSetUp => Connected::Alone,
            Cloud::Away => Connected::Unknown,
            Cloud::Refuses(words) => Connected::Refused(words.clone()),
            Cloud::Here(seen) if seen.old(state.now) => Connected::Unknown,
            Cloud::Here(seen) => Connected::Here(seen.at(state.now)),
        }
    }

    fn on_change(&self, tell: Tell) {
        held(&self.told).push(tell);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use sluice_seams::connected::Presence;

    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);
    const AT: &str = "2026-12-26T09:00:00Z";

    fn here(fake: &FakeConnections) -> Here {
        match fake.connected("main") {
            Connected::Here(here) => here,
            other => panic!("{other:?}"),
        }
    }

    fn unseen(fake: &FakeConnections, minutes: u32) {
        let unseen = minutes * MINUTE;
        let now = fake.connected("main");
        assert_eq!(now.of("vega"), Presence::NotConnected { unseen });
    }

    /// How often `fake` tells from now on.
    fn count(fake: &FakeConnections) -> Arc<AtomicUsize> {
        let times = Arc::new(AtomicUsize::new(0));
        let more = times.clone();
        fake.on_change(Arc::new(move || {
            more.fetch_add(1, Ordering::Relaxed);
        }));
        times
    }

    /// A host that leaves is missed from then; one that comes back counts
    /// anew; and after this computer's own reconnect every count starts
    /// again.
    #[test]
    fn each_count_starts_again_after_this_computers_reconnect() {
        let fake = FakeConnections::default();
        assert_eq!(fake.connected("main"), Connected::Alone);
        fake.connect();
        fake.pass(3 * MINUTE);
        unseen(&fake, 3);
        fake.arrive("vega", AT, Facts::default());
        fake.pass(MINUTE);
        assert_eq!(here(&fake).hosts["vega"].connected_for, MINUTE);
        fake.leave("vega");
        fake.pass(2 * MINUTE);
        unseen(&fake, 2);
        fake.arrive("vega", AT, Facts::default());
        assert_eq!(here(&fake).hosts["vega"].connected_for, Duration::ZERO);
        fake.leave("vega");

        fake.lose();
        fake.pass(60 * MINUTE);
        assert_eq!(fake.connected("main").of("vega"), Presence::NotKnown);
        fake.connect();
        unseen(&fake, 0);
    }

    /// A clock that jumps moves no count: the time that the cloud gives goes
    /// a year ahead and back, and is given as it came.
    #[test]
    fn a_clock_that_jumps_moves_no_count() {
        let fake = FakeConnections::default();
        fake.connect();
        fake.arrive("deneb", AT, Facts::default());
        fake.arrive("vega", AT, Facts::default());
        fake.leave("vega");
        fake.pass(MINUTE);
        for jumped in ["2027-12-26T09:00:00Z", "2025-12-26T09:00:00Z"] {
            fake.arrive("deneb", jumped, Facts::default());
            let deneb = &here(&fake).hosts["deneb"];
            assert_eq!(deneb.last_seen_at, jumped);
            assert_eq!(deneb.connected_for, MINUTE);
            unseen(&fake, 1);
        }
    }

    /// Only a change is told: not a host's last-seen time alone, nor time
    /// that passes.
    #[test]
    fn a_new_last_seen_time_alone_is_not_told() {
        let fake = FakeConnections::default();
        fake.connect();
        fake.arrive("vega", AT, Facts::default());
        let told = count(&fake);
        fake.arrive("vega", "2026-12-26T09:00:10Z", Facts::default());
        fake.pass(MINUTE);
        assert_eq!(told.load(Ordering::Relaxed), 0);
        assert_eq!(
            here(&fake).hosts["vega"].last_seen_at,
            "2026-12-26T09:00:10Z"
        );
        let drains = Facts {
            draining: true,
            ..Facts::default()
        };
        fake.arrive("vega", AT, drains);
        assert_eq!(told.load(Ordering::Relaxed), 1);
        fake.leave("vega");
        assert_eq!(told.load(Ordering::Relaxed), 2);
    }

    /// A host that cannot push has a count for each repository, which goes on
    /// while it says so and starts again once it could push between.
    #[test]
    fn each_repository_counts_how_long_it_is_barred() {
        let fake = FakeConnections::default();
        let says = |names: &[&str]| {
            let facts = Facts {
                unpushable: names.iter().map(|n| n.to_string()).collect(),
                ..Facts::default()
            };
            fake.arrive("vega", AT, facts);
        };
        let barred = |name: &str| here(&fake).hosts["vega"].barred.get(name).copied();
        fake.connect();
        says(&["acme/shop"]);
        fake.pass(2 * MINUTE);
        says(&["acme/shop", "acme/site"]);
        fake.pass(MINUTE);
        assert_eq!(barred("acme/shop"), Some(3 * MINUTE));
        assert_eq!(barred("acme/site"), Some(MINUTE));
        says(&["acme/site"]);
        assert_eq!(barred("acme/shop"), None);
        says(&["acme/shop", "acme/site"]);
        assert_eq!(barred("acme/shop"), Some(Duration::ZERO));
    }

    /// A list that is not read again says its age, and past the oldest that
    /// it may be, nobody is known to be there or gone.
    #[test]
    fn a_list_that_grew_too_old_knows_nobody() {
        let fake = FakeConnections::default();
        fake.connect();
        fake.arrive("vega", AT, Facts::default());
        fake.leave("vega");
        fake.pass(MINUTE);
        let told = count(&fake);
        fake.pass_unread(OLDEST);
        assert_eq!(here(&fake).age, OLDEST);
        unseen(&fake, 1);
        assert_eq!(told.load(Ordering::Relaxed), 0);
        fake.pass_unread(Duration::from_secs(1));
        assert_eq!(fake.connected("main"), Connected::Unknown);
        assert_eq!(told.load(Ordering::Relaxed), 1);
    }

    /// Time in which the list was not read is no absence: a host that was
    /// missed before it can have been there since, and is counted anew from
    /// the next read, as is how long another is there and barred.
    #[test]
    fn unread_time_counts_as_no_absence() {
        let fake = FakeConnections::default();
        let barred = Facts {
            unpushable: BTreeSet::from(["acme/shop".to_string()]),
            ..Facts::default()
        };
        fake.connect();
        fake.arrive("vega", AT, Facts::default());
        fake.arrive("deneb", AT, barred);
        fake.leave("vega");
        fake.pass(MINUTE);
        fake.pass_unread(9 * MINUTE);
        let told = count(&fake);
        fake.pass(MINUTE);
        assert_eq!(told.load(Ordering::Relaxed), 1, "known again");
        unseen(&fake, 1);
        let now = here(&fake);
        assert_eq!(now.connected_for, MINUTE);
        let deneb = &now.hosts["deneb"];
        assert_eq!(deneb.connected_for, MINUTE);
        assert_eq!(deneb.barred["acme/shop"], MINUTE);

        fake.pass_unread(9 * MINUTE);
        fake.leave("deneb");
        let gone = fake.connected("main");
        let unseen = Duration::ZERO;
        assert_eq!(gone.of("deneb"), Presence::NotConnected { unseen });
    }

    /// Whoever is told reads the new answer; a refusal leaves a branch with
    /// no remote as it is.
    #[test]
    fn a_refusal_is_told_and_spares_a_branch_of_this_computer_alone() {
        let fake = Arc::new(FakeConnections::default());
        fake.own("mine");
        let refusals = Arc::new(AtomicUsize::new(0));
        let (seen, reads) = (refusals.clone(), Arc::downgrade(&fake));
        fake.on_change(Arc::new(move || {
            let now = reads.upgrade().unwrap().connected("main");
            if now == Connected::Refused("held as vega".into()) {
                seen.fetch_add(1, Ordering::Relaxed);
            }
        }));
        fake.connect();
        assert_eq!(refusals.load(Ordering::Relaxed), 0);
        fake.refuse("held as vega");
        assert_eq!(refusals.load(Ordering::Relaxed), 1);
        assert_eq!(fake.connected("mine"), Connected::Alone);
    }
}
