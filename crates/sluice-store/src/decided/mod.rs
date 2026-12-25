//! Each decision of a branch as one event of its drive's store,
//! `v8.Decided`: what it read and what it changes, whole
//! (`each-decision-of-a-branch-is-one-event@034eacc11e84`). The events are
//! the one record of a branch
//! (`a-branchs-records-are-events-in-sluices-store@863b834af166`), and the
//! tables are what they give
//! (`each-branchs-queue-is-a-state-machine-built-from-its-events@5dd71e94416f`).
//!
//! - The core's [`guard`] says whether a decision stands, over plain data.
//! - [`tables`] holds the tables, and [`materialize`] writes them from each
//!   decision. The state of a branch is written by the core's one reader
//!   of an event, so no second reading of a change is here.
//! - [`files`] gives the reader the small files that an event names by
//!   their digest.
//! - [`write`] checks a decision before its commit, and commits it.
//! - [`read`] gives what the core reads.

pub mod files;
pub mod materialize;
pub mod read;
pub mod tables;
pub mod write;

pub use files::HostFiles;
pub use materialize::decided;
pub use sluice_core::machine::things as guard;
pub use sluice_core::machine::things::{BranchKey, Changed, Thing};
pub use write::{commit, input, stands, write, NotWritten, Written};
