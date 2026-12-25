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
