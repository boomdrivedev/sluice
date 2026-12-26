//! sluice's store for each drive that its host serves (the change
//! `sluice-keeps-a-store-for-each-drive-its-host-serves`): the events
//! of each write of a branch's records, those of
//! each act of a preview, the deliveries of each drive's store, and each
//! repository's list of quarantined tests.

pub mod decided;
pub mod deliveries;
pub mod drive;
mod identifiers;
pub mod named;
pub mod previewed;
#[cfg(test)]
#[path = "../../sluice-events/tests/published/mod.rs"]
mod published;
pub mod quarantine;
mod queues;
pub mod state;
pub mod tables;

pub use deliveries::StoreDeliveries;
pub use previewed::Previewed;
pub use quarantine::StoreQuarantine;
pub use sluice_events::Event;
pub use state::{Git, StoreState};
