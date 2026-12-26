//! sluice-events' integration tests, one program, so that a change links them
//! once: each file is a module of it
//! (`logic-is-tested-as-units-and-few-tests-run-the-binary@9ba7a748b86b`).

#[path = "../published/mod.rs"]
mod published;

mod host;
mod schema;
