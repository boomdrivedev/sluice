//! Who is connected to the store that holds a branch's events: a plain
//! value through one trait, read from the live connection alone. No event
//! and no file holds any of it.
//!
//! The cloud answers with each host's facts and when it last saw the host,
//! and says nothing of a host that left. So the profile counts how long it
//! sees a host there and how long it misses one, only while this computer is
//! itself connected; each count starts again with its next connection. It
//! counts by the clock of the process, never by the computer's wall clock or
//! by the cloud's: those can jump, and a run would be taken from a computer
//! that works.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

/// How old the cloud's list may grow, from the moment it was asked for. Nobody
/// knows who came and went while it was not read, so past this age the answer
/// is [`Connected::Unknown`], and the next read starts every count again, as a
/// reconnect does. The list is asked for every 30 seconds, so one read that
/// fails, or two in a row, end no count.
pub const OLDEST: Duration = Duration::from_secs(90);

/// Who is connected to the stores of this computer's branches.
pub trait Connections {
    /// Who is connected now to the store that holds the events of `branch`.
    /// A store that cannot be reached is an answer, never an error.
    fn connected(&self, branch: &str) -> Connected;

    /// Calls `tell` after each change of an answer of
    /// [`Connections::connected`]: a host that came or left, a fact of one,
    /// or this computer's own connection, a list that grew past [`OLDEST`] and
    /// the read after it among them. It names no branch, and whoever is
    /// told reads again. No time is a change, neither a count that went on
    /// nor when the cloud last saw a host.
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
    /// The store cannot be reached, or its list is older than [`OLDEST`].
    /// Nobody is known to be there, and nobody is known to be gone.
    Unknown,
}

/// What this computer sees while it is itself connected: the cloud's last
/// list of the hosts. Each count in it ends when that list was read, and
/// goes over no time in which the list was not read for longer than
/// [`OLDEST`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Here {
    /// How long ago the list was asked for, at most [`OLDEST`].
    pub age: Duration,
    /// How long this computer had been connected without a break.
    pub connected_for: Duration,
    /// Each host that is connected, this one among them, by the one name
    /// that the cloud holds for it.
    pub hosts: BTreeMap<String, Host>,
    /// Each host that this connection saw and sees no more, and how long it
    /// has missed it.
    pub left: BTreeMap<String, Duration>,
}

/// A connected host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Host {
    /// How long this computer has seen it connected without a break.
    pub connected_for: Duration,
    /// When the cloud last saw it, RFC 3339, by the cloud's clock: for a
    /// reader, and never counted from.
    pub last_seen_at: String,
    /// What it says of itself.
    pub facts: Facts,
    /// How long it has said, without a break, that it cannot push, by each
    /// repository of [`Facts::unpushable`].
    pub barred: BTreeMap<String, Duration>,
}

/// What a host says of itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The signer of its results, by its name in the branch's policy.
    pub signer: Option<String>,
    /// The SHA-256 fingerprint of the key that it signs them with, as
    /// `SHA256:` and its base64; none where it signs nothing. Whether a
    /// branch's policy lists that key is for each reader to judge.
    pub signer_key: Option<String>,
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

/// Whose results a host signs, and with which key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signs {
    /// The signer, by its name in a branch's policy.
    pub signer: String,
    /// The fingerprint of the key, `SHA256:…`; none where it was not said.
    pub key: Option<String>,
}

impl Facts {
    /// How it signs; none where it names no signer.
    pub fn signs(&self) -> Option<Signs> {
        let (signer, key) = (self.signer.clone()?, self.signer_key.clone());
        Some(Signs { signer, key })
    }
}

/// What this computer knows of one host.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Presence<'a> {
    /// It is connected.
    Connected(&'a Host),
    /// It is not connected, and this computer, itself connected all that
    /// time, did not see it for so long. A host that this connection never
    /// saw counts from the connection's start.
    NotConnected { unseen: Duration },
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
            Connected::Here(here) if here.age > OLDEST => Presence::NotKnown,
            Connected::Here(here) => match here.hosts.get(host) {
                Some(there) => Presence::Connected(there),
                None => Presence::NotConnected {
                    unseen: *here.left.get(host).unwrap_or(&here.connected_for),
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

        let (deneb, minute) = (Host::default(), Duration::from_secs(60));
        let here = Connected::Here(Here {
            age: Duration::ZERO,
            connected_for: 9 * minute,
            hosts: BTreeMap::from([("deneb".to_string(), deneb.clone())]),
            left: BTreeMap::from([("vega".to_string(), 4 * minute)]),
        });
        assert_eq!(here.of("deneb"), Presence::Connected(&deneb));
        let gone = |unseen| Presence::NotConnected { unseen };
        assert_eq!(here.of("vega"), gone(4 * minute));
        assert_eq!(here.of("rigel"), gone(9 * minute));

        let Connected::Here(here) = here else {
            unreachable!()
        };
        let age = OLDEST + Duration::from_secs(1);
        let old = Connected::Here(Here { age, ..here });
        assert_eq!(old.of("vega"), Presence::NotKnown);
        assert_eq!(old.of("deneb"), Presence::NotKnown);
    }
}
