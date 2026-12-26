//! sluice-store's integration tests, one program, so that a change links them
//! once: each file is a module of it.
//!
//! The tests share a process under `cargo test` and run side by side, so a
//! test gives what it sets of a process to the child that it starts. A test
//! that must own its whole process is a program of its own, which says why
//! at its head
//! (`logic-is-tested-as-units-and-few-tests-run-the-binary@9ba7a748b86b`).

mod cloud;
mod decided;
mod git;
mod lives;
mod moves;
mod previews;
mod two_hosts;

use weir_resident::kit::{self, Kit, Setup};

/// Runs `test` with a kit whose clock runs. A store's commit looks at its
/// session by tokio's clock, and a paused clock stands still while the call
/// from the core that commits runs.
fn run<F: std::future::Future<Output = ()>>(test: impl FnOnce(Kit) -> F) {
    kit::run(Setup::default(), |kit| {
        tokio::time::resume();
        test(kit)
    });
}
