//! sluice-store's integration tests, one program, so that a change links them
//! once: each file is a module of it.
//!
//! The tests share a process under `cargo test` and run side by side, so a
//! test gives what it sets of a process to the child that it starts. A test
//! that must own its whole process is a program of its own, which says why
//! at its head
//! (`logic-is-tested-as-units-and-few-tests-run-the-binary@9ba7a748b86b`).

#[path = "../published/mod.rs"]
mod published;

mod cloud;
mod lives;
mod previews;
mod schema;
