//! sluice's end-to-end set: each test that starts a process, the sluice
//! binary, git, moon, a shell or the resident, or serves a socket to a real
//! client, and no other
//! (`logic-is-tested-as-units-and-few-tests-run-the-binary@aaa03cb1719c`).
//! The set has one test for each command's main path, one contract test for
//! each seam with a real tool, and one test for each part of the resident's
//! life. Each other behaviour is a unit test in the crate that holds its
//! logic, over the seam's fake. Each test runs in the kit: each child it
//! starts goes through the kit's children, in a process group of its own
//! that the kit ends, and the kit holds the stop command of each `sluice
//! host` it starts, by itself or through a command, which the kit runs at
//! its end (`a-leaked-child-fails-its-test@9a82a5147ba6`).
//!
//! The tests that need a real tool beyond `sh` (git, moon, wt, a
//! container engine) are in the check-tools tier, under `--features
//! tools`; the AWS seam's, in `aws`, run in the fast tier too, in their
//! own task. Each test whose name holds `sandbox` starts a sandbox and runs
//! in the `sandbox` task alone; each whose name holds `speed` runs in the
//! `speed` task alone.

#[path = "../support/mod.rs"]
mod support;

/// The resident's life against the real `sluice host`, and the main paths
/// of the commands that drive it.
mod resident;

/// The supervisor, the command runner, the sandbox and the workers'
/// process groups against real processes, and the container engine's
/// client over its sockets.
mod processes;

/// The records and refs on a remote against real git, and the commands
/// that make and land branches on it.
mod remote;

/// The local refs, the branch protection and its hook, the git worktree
/// places and worktrunk against real git.
mod git;

/// The forge over GitHub's fake on HTTP, and the commands that read it.
mod forge;

/// The AWS SDK's calls over the fake of AWS on HTTP.
mod aws;

/// moon, and the main paths of the commands that run checks, previews,
/// equip and the overview.
mod commands;

/// The OpenTelemetry exporters against a collector over HTTP.
mod telemetry;
