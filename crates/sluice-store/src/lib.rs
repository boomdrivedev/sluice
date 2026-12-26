//! sluice's store for each drive that its host serves (the change
//! `sluice-keeps-a-store-for-each-drive-its-host-serves`): the events of each
//! branch, those of each act of a preview, the deliveries of each drive's
//! store, and each repository's list of quarantined tests.

pub mod branch;
mod branch_tables;
pub mod deliveries;
pub mod drive;
pub mod files;
pub mod host_events;
mod identifiers;
pub mod live;
mod news;
pub mod previewed;
#[cfg(test)]
#[path = "../../sluice-events/tests/published/mod.rs"]
mod published;
pub mod quarantine;
mod queues;
pub mod read;
pub mod state;
pub mod tables;

pub use deliveries::StoreDeliveries;
pub use previewed::Previewed;
pub use quarantine::StoreQuarantine;
pub use sluice_events::Event;
pub use state::{Git, StoreState};
