//! sluice's integration tests that start no shipped program, one program, so
//! that a change links them once: each file is a module of it. The tests that
//! start one are `end_to_end`'s.
//!
//! The tests share a process under `cargo test` and run side by side, so a
//! test gives what it sets of a process to the child that it starts. A test
//! that must own its whole process is a program of its own, which says why
//! at its head
//! (`logic-is-tested-as-units-and-few-tests-run-the-binary@9ba7a748b86b`).

#[path = "../support/in_process.rs"]
mod support;

mod branch_lead;
mod cli;
mod codebuild_pool;
mod dist;
mod equip;
mod exec;
mod gate_targets;
mod instance;
mod outcomes;
mod overview_watch;
mod plugin_docs;
mod pool_hand_over;
mod previews;
mod reader_tick;
mod requests;
mod sessions;
mod telemetry;
mod usage;
