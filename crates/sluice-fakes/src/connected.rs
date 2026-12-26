//! Who is connected, in memory: a test connects and disconnects hosts, takes
//! the cloud away, or has it refuse this computer. With nothing scripted no
//! cloud is set up, so this computer is alone. Every branch has the one
//! answer, but those that a test makes this computer's own.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use sluice_seams::connected::{Connected, Connections, Here, Host};

type Tell = Arc<dyn Fn() + Send + Sync>;

/// The stand-in for [`Connections`].
pub struct FakeConnections {
    answer: Mutex<Connected>,
    /// The branches with no remote.
    own: Mutex<BTreeSet<String>>,
    told: Mutex<Vec<Tell>>,
}

fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Default for FakeConnections {
    fn default() -> FakeConnections {
        FakeConnections {
            answer: Mutex::new(Connected::Alone),
            own: Mutex::default(),
            told: Mutex::default(),
        }
    }
}

impl FakeConnections {
    /// This computer connects at `at`, and sees nobody yet: what it saw
    /// before counts no more.
    pub fn connect(&self, at: &str) {
        self.set(Connected::Here(Here {
            since: at.into(),
            ..Here::default()
        }));
    }

    /// The store cannot be reached.
    pub fn lose(&self) {
        self.set(Connected::Unknown);
    }

    /// The cloud refuses this computer's connect, in `words`.
    pub fn refuse(&self, words: &str) {
        self.set(Connected::Refused(words.into()));
    }

    /// `branch` has no remote, so no other computer is looked for.
    pub fn own(&self, branch: &str) {
        held(&self.own).insert(branch.into());
        self.tell();
    }

    /// `name` is there at `at` with the facts of `host`, new or changed. One
    /// that was there already keeps its `since`.
    pub fn arrive(&self, name: &str, at: &str, host: Host) {
        self.seen(|here| {
            here.left.remove(name);
            let since = here.hosts.get(name).map(|h| h.since.clone());
            let since = since.unwrap_or_else(|| at.into());
            let last_seen_at = at.into();
            let host = Host {
                since,
                last_seen_at,
                ..host
            };
            here.hosts.insert(name.into(), host);
        });
    }

    /// `name` is missed at `at`.
    pub fn leave(&self, name: &str, at: &str) {
        self.seen(|here| {
            if here.hosts.remove(name).is_some() {
                here.left.insert(name.into(), at.into());
            }
        });
    }

    fn seen(&self, change: impl FnOnce(&mut Here)) {
        match &mut *held(&self.answer) {
            Connected::Here(here) => change(here),
            other => panic!("this computer is not connected: {other:?}"),
        }
        self.tell();
    }

    fn set(&self, answer: Connected) {
        *held(&self.answer) = answer;
        self.tell();
    }

    /// Tells with no lock held, so that whoever is told can read again.
    fn tell(&self) {
        let told = held(&self.told).clone();
        told.iter().for_each(|tell| tell());
    }
}

impl Connections for FakeConnections {
    fn connected(&self, branch: &str) -> Connected {
        match held(&self.own).contains(branch) {
            true => Connected::Alone,
            false => held(&self.answer).clone(),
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

    fn at(minute: u32) -> String {
        format!("2026-12-26T09:{minute:02}:00Z")
    }

    /// A host that leaves is missed from then; one that comes back counts
    /// anew; and after this computer's own reconnect every count starts
    /// again.
    #[test]
    fn each_count_starts_again_after_this_computers_reconnect() {
        let fake = FakeConnections::default();
        assert_eq!(fake.connected("main"), Connected::Alone);
        let gone_since = |minute| {
            let now = fake.connected("main");
            assert_eq!(
                now.of("vega"),
                Presence::NotConnected { since: &at(minute) }
            );
        };
        let since = || match fake.connected("main") {
            Connected::Here(here) => here.hosts["vega"].since.clone(),
            other => panic!("{other:?}"),
        };

        fake.connect(&at(0));
        gone_since(0);
        fake.arrive("vega", &at(1), Host::default());
        let drains = Host {
            draining: true,
            ..Host::default()
        };
        fake.arrive("vega", &at(2), drains);
        assert_eq!(since(), at(1), "a changed fact is no new connection");
        fake.leave("vega", &at(3));
        gone_since(3);
        fake.arrive("vega", &at(4), Host::default());
        assert_eq!(since(), at(4));
        fake.leave("vega", &at(5));

        fake.lose();
        assert_eq!(fake.connected("main").of("vega"), Presence::NotKnown);
        fake.connect(&at(9));
        gone_since(9);
    }

    /// Each change is told, and whoever is told reads the new answer; a
    /// refusal leaves a branch with no remote as it is.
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
        fake.connect(&at(0));
        assert_eq!(refusals.load(Ordering::Relaxed), 0);
        fake.refuse("held as vega");
        assert_eq!(refusals.load(Ordering::Relaxed), 1);
        assert_eq!(fake.connected("mine"), Connected::Alone);
    }
}
