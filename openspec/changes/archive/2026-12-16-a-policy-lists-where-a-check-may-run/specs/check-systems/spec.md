# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: A combination opens one run per system`
- TO: `### Requirement: A combination opens one run per system and place`

## MODIFIED Requirements

### Requirement: Every result records its system
Every recorded result SHALL name the system it ran on. One check run on
two systems SHALL be two results, and a pass on one system SHALL never
stand for another (85, 69).

#### Scenario: One key on two systems
- **WHEN** `cli:build` passes on `linux-x64` and has never run on `macos-arm64`
- **THEN** a gate that needs `cli:build` on `macos-arm64` reads it as missing there

#### Scenario: A worktree's pass proves the gate's replay on its system
- **WHEN** `bolt/x`'s state is on its remote, its policy names `macos-arm64` and lets its signer `sessions` claim `macos-arm64` alone, and on a macOS host that signs as `sessions` a worktree's `sluice exec bolt/x` passes `a:test`, and its submission's combination replays `a:test` on that host
- **THEN** both results name `macos-arm64`, the replay is proven by the worktree's pass, and the submission lands with no run of `a:test` again
  (`a_pass_a_worktrees_run_signs_proves_the_gates_replay_on_its_system` in
  `crates/sluice-conformance/tests/peers.rs`)

### Requirement: A combination opens one run per system and place
The lead SHALL open, for each combination, one run per system some
required check needs and per list of places its checks may run in,
holding the checks that need that system and may run in those places.
Checks needing no system SHALL go in one of the runs of their places,
or in a run any system may take when there is none (86;
`a-policy-lists-where-a-check-may-run@45e88444965b`).

#### Scenario: Runs of one combination
- **WHEN** a combination of `main` is opened under the policy above
- **THEN** three runs are open: `linux-x64` with every required check, `linux-arm64` and `macos-arm64` with `cli:build` alone

#### Scenario: Two places on one system
- **WHEN** `main` requires `#check-static` and `cli:dist-aarch64-darwin`, each on `macos-arm64`, and `[place]` gives `"cli:dist-*" = ["github"]` alone
- **THEN** two runs of `macos-arm64` are open: one with `#check-static`, which a host or a pool may take, and one with `cli:dist-aarch64-darwin`, which only `github` may take

## ADDED Requirements

### Requirement: A host names its system alike on every result
A host SHALL name its system in the same way on each result it records,
whether `sluice exec` ran the result or a combination's run did: the
system that the branch's policy names for the host, or the system the
run was opened for. A host for which the policy names no system SHALL
name none.
(`a-replay-counts-only-through-a-trusted-pass-for-its-key@36c75975cce1`,
`a-run-counts-only-through-a-signer-the-gate-trusts@40b9459a228e`)

#### Scenario: A host the policy names no system for
- **WHEN** a branch's policy names `macos-arm64` alone, and on a Linux host a worktree's `sluice exec` passes `a:test`
- **THEN** each result it records names no system
  (`a_signed_pass_on_no_system_proves_no_replay_on_a_named_one` in
  `crates/sluice-conformance/tests/peers.rs`)
