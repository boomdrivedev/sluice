//! Who is connected to the store that holds a branch's events: a plain
//! value through one trait, read from the live connection alone. No event
//! and no file holds any of it.
//!
//! The cloud answers with each host's facts and when it last saw the host,
//! and says nothing of a host that left. So the profile notes when it first
//! saw a host there and when it no longer did, by this computer's clock and
//! only while this computer is itself connected; each of those counts starts
//! again with its next connection.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Who is connected to the stores of this computer's branches.
pub trait Connections {
    /// Who is connected now to the store that holds the events of `branch`.
    /// A store that cannot be reached is an answer, never an error.
    fn connected(&self, branch: &str) -> Connected;

    /// Calls `tell` after each change of an answer of
    /// [`Connections::connected`]: a host that came or left, a fact of one,
    /// or this computer's own connection. It names no branch, and whoever is
    /// told reads again. The time a host was last seen is no change.
    fn on_change(&self, tell: Arc<dyn Fn() + Send + Sync>);
}

/// Who is connected to one store, as this computer sees it.
#[derive(Clone, Debug, PartialEq)]
pub enum Connected {
    /// The store has no cloud, or the branch has no remote: this computer
    /// alone has it, and no other is looked for.
    Alone,
    /// This computer is connected.
    Here(Here),
    /// The cloud refused this computer's connect to the store, in the
    /// cloud's words, such as where it holds the computer under another
    /// name. It is of this computer, not of a branch, and says nothing of
    /// who else is there.
    Refused(String),
    /// The store cannot be reached. Nobody is known to be there, and nobody
    /// is known to be gone.
    Unknown,
}

/// What this computer sees while it is itself connected.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Here {
    /// Since when it is connected without a break, RFC 3339.
    pub since: String,
    /// Each host that is connected, this one among them, by the one name
    /// that the cloud holds for it.
    pub hosts: BTreeMap<String, Host>,
    /// Each host that was connected since then and is no more, and when it
    /// was first missed, RFC 3339.
    pub left: BTreeMap<String, String>,
}

/// A connected host: what it says of itself, and when it was seen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Host {
    /// Since when this computer sees it connected without a break, RFC 3339.
    pub since: String,
    /// When the cloud last saw it, RFC 3339, by the cloud's clock.
    pub last_seen_at: String,
    /// The signer of its results, by its name in the branch's policy.
    pub signer: Option<String>,
    /// The systems whose runs it can take, by their names in the branch's
    /// policy.
    pub systems: BTreeSet<String>,
    /// The CPU cores that it has free for new work.
    pub free_cores: f64,
    /// The memory that it has free for new work, in bytes.
    pub free_memory: u64,
    /// It takes no new work.
    pub draining: bool,
    /// The repositories whose remote takes no push from it, `owner/name`.
    pub unpushable: BTreeSet<String>,
}

/// What this computer knows of one host.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Presence<'a> {
    /// It is connected.
    Connected(&'a Host),
    /// It is not connected, and has not been since this time, RFC 3339: when
    /// it was first missed, or, for a host that this computer never saw,
    /// when this computer connected.
    NotConnected { since: &'a str },
    /// The cloud refused this computer's connect, in these words.
    Refused(&'a str),
    /// Nothing says whether it is there, so it is not gone.
    NotKnown,
}

impl Connected {
    /// What is known of `host`.
    pub fn of(&self, host: &str) -> Presence<'_> {
        match self {
            Connected::Alone | Connected::Unknown => Presence::NotKnown,
            Connected::Refused(words) => Presence::Refused(words),
            Connected::Here(here) => match here.hosts.get(host) {
                Some(there) => Presence::Connected(there),
                None => Presence::NotConnected {
                    since: here.left.get(host).unwrap_or(&here.since),
                },
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A store that is not reached, or that refused this computer, names no
    /// host as gone; only a computer that is connected does, and it counts a
    /// host that it never saw from its own connect.
    #[test]
    fn only_a_connected_computer_says_that_a_host_is_gone() {
        assert_eq!(Connected::Unknown.of("vega"), Presence::NotKnown);
        assert_eq!(Connected::Alone.of("vega"), Presence::NotKnown);
        let refused = Connected::Refused("the cloud holds this host as vega".into());
        assert_eq!(
            refused.of("vega"),
            Presence::Refused("the cloud holds this host as vega")
        );

        let deneb = Host {
            systems: BTreeSet::from(["aarch64-darwin".to_string()]),
            ..Host::default()
        };
        let here = Connected::Here(Here {
            since: "2026-12-26T09:00:00Z".into(),
            hosts: BTreeMap::from([("deneb".to_string(), deneb.clone())]),
            left: BTreeMap::from([("vega".to_string(), "2026-12-26T09:05:00Z".to_string())]),
        });
        assert_eq!(here.of("deneb"), Presence::Connected(&deneb));
        let gone = |since| Presence::NotConnected { since };
        assert_eq!(here.of("vega"), gone("2026-12-26T09:05:00Z"));
        assert_eq!(here.of("rigel"), gone("2026-12-26T09:00:00Z"));
    }
}
