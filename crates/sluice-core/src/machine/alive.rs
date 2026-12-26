//! A host's sign of life, as a lead reads it. It is of the host, and of no
//! branch.

use sluice_seams::{Alive, HostRoom};

/// `alive`, shown at `at`, with the `room` that the host's own count holds. A
/// drained host starts no run, so it shows no room: no allocation, and a
/// bound that its runs fill
/// (`a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`).
pub(crate) fn shown(alive: Alive, room: &HostRoom, at: &str) -> Alive {
    let open = !alive.drained;
    Alive {
        bound: if open { alive.bound } else { alive.held },
        allocation: open.then_some(room.allocation),
        holds: open.then_some(room.holds),
        share: open.then_some(room.share),
        at: Some(at.into()),
        ..alive
    }
}
