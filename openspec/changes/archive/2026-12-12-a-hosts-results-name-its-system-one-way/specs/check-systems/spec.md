## MODIFIED Requirements

### Requirement: Every result records its system
Every recorded result SHALL name the system it ran on. One check run on
two systems SHALL be two results, and a pass on one system SHALL never
stand for another (85, 69). A host SHALL name its system in the same way
on each result it records, whether `sluice exec` ran the result or a
combination's run did: the system that the branch's policy names for the
host, or the system the run was opened for. A host for which the policy
names no system SHALL name none.
(`a-replay-counts-only-through-a-trusted-pass-for-its-key@36c75975cce1`,
`a-run-counts-only-through-a-signer-the-gate-trusts@40b9459a228e`)

#### Scenario: One key on two systems
- **WHEN** `cli:build` passes on `linux-x64` and has never run on `macos-arm64`
- **THEN** a gate that needs `cli:build` on `macos-arm64` reads it as missing there

#### Scenario: A worktree's pass proves the gate's replay on its system
- **WHEN** `bolt/x`'s state is on its remote, its policy names `macos-arm64` and lets its signer `sessions` claim `macos-arm64` alone, and on a macOS host that signs as `sessions` a worktree's `sluice exec bolt/x` passes `a:test`, and its submission's combination replays `a:test` on that host
- **THEN** both results name `macos-arm64`, the replay is proven by the worktree's pass, and the submission lands with no run of `a:test` again
  (`a_pass_a_worktrees_run_signs_proves_the_gates_replay_on_its_system` in
  `crates/sluice-conformance/tests/peers.rs`)
