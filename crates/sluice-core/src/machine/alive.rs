//! A host's sign of life, between the event that says it and what a lead
//! reads of it. It is a fact of the host, and of no branch.

use sluice_events::v8;
use sluice_seams::{Alive, Cost, HostRoom};

/// The sign of life of `alive`, with the `room` that its own count holds.
pub(crate) fn said(alive: &Alive, room: &HostRoom) -> v8::Change {
    let number = |n: u64| v8::Count(n.try_into().unwrap_or(i64::MAX));
    let cost = |c: &Cost| v8::Room {
        cores: number(c.cores as u64),
        memory_bytes: number(c.memory),
    };
    v8::Change::HostAlive {
        allocation: cost(&room.allocation),
        bound: number(alive.bound),
        drained: v8::Bool(alive.drained),
        held: number(alive.held),
        holds: cost(&room.holds),
        host: v8::Name(alive.host.clone()),
        share: number(room.share as u64),
        signer: v8::NameOrNone(alive.signer.clone()),
        system: v8::NameOrNone(alive.system.clone()),
        systems: alive.systems.iter().cloned().map(v8::Name).collect(),
    }
}

/// The sign of life that `change`, said at `at`, holds; none where it is
/// another change. A drained host starts no run, so it shows no room: no
/// allocation, and a bound that its runs fill
/// (`a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`).
pub fn read(change: &v8::Change, at: &str) -> Option<Alive> {
    let v8::Change::HostAlive {
        allocation,
        bound,
        drained,
        held,
        holds,
        host,
        share,
        signer,
        system,
        systems,
    } = change
    else {
        return None;
    };
    let number = |n: &v8::Count| u64::try_from(n.0).unwrap_or_default();
    let cores = |n: &v8::Count| usize::try_from(n.0).unwrap_or_default();
    let cost = |r: &v8::Room| Cost {
        cores: cores(&r.cores),
        memory: number(&r.memory_bytes),
    };
    let open = !drained.0;
    Some(Alive {
        host: host.0.clone(),
        signer: signer.0.clone(),
        system: system.0.clone(),
        systems: systems.iter().map(|s| s.0.clone()).collect(),
        held: number(held),
        bound: number(if open { bound } else { held }),
        allocation: open.then(|| cost(allocation)),
        holds: open.then(|| cost(holds)),
        share: open.then(|| cores(share)),
        drained: drained.0,
        at: Some(at.into()),
    })
}
