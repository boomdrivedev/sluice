//! sluice's store for each drive that its host serves (the change
//! `sluice-keeps-a-store-for-each-drive-its-host-serves`): the events of
//! its schema, in `schema/`, as weir's generator writes them in Rust, and
//! the events of each write of a branch's records.

pub mod drive;
pub mod events;
pub mod open;
pub mod recorded;
pub mod tables;
pub mod written;

pub use recorded::Recorded;
pub use written::Event;
