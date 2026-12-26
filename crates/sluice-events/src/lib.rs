//! The events of sluice's store: the Rust that weir's generator writes from
//! the schema of the store, `stores/sluice/` of the published set that
//! `devenv.yaml` pins
//! (`each-stores-events-have-one-schema-and-one-generator`).
//!
//! It holds no runtime, network client, git binding or database, so the
//! crate that decides reads and writes the events by their own types.

// As weir writes it, byte for byte.
#[rustfmt::skip]
mod generated;

pub use generated::*;

/// The events of the computer's own store, version 1 of
/// `sluice-host-store`, as weir writes their Rust from
/// `stores/sluice-host-store/` of the pinned set. They say what is so on
/// this computer alone, and the store that holds them never syncs
/// (`a-hosts-own-bookkeeping-stays-apart-from-every-drive@b134ed8b4a89`).
#[rustfmt::skip]
#[path = "generated-host/mod.rs"]
pub mod host;
