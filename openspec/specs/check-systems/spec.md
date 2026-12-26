# check-systems Specification

## Purpose
Lets a branch require a check to pass on each system the repository
ships for: the policy names its systems, a branch names the systems each
required check needs, and a combination's result is read over every
check on every system named (85 to 87, 69).

## Requirements

### Requirement: The policy names its systems
The policy SHALL accept a `[systems]` table naming each system with its
`os` and `arch`, as the toolchain names them. A branch's `systems`,
`systems_for`, a signer's `systems` or a pool's runners naming a system
the table lacks SHALL be refused with a message naming it.

#### Scenario: An unknown system
- **WHEN** `[branches.main] systems = ["linux-riscv"]` and `[systems]` has no `linux-riscv`
- **THEN** the policy is refused and the message names `linux-riscv`

### Requirement: Every result records its system

Every recorded result SHALL name the system it ran on. One check run on
two systems SHALL be two results, and a pass on one system SHALL never
stand for another (85, 69).

#### Scenario: One key on two systems

- **WHEN** `cli:build` passes on `linux-x64` and has never run on
  `macos-arm64`
- **THEN** a gate that needs `cli:build` on `macos-arm64` reads it as
  missing there

#### Scenario: A worktree's pass proves the gate's replay on its system

- **WHEN** `bolt/x` has signers and a remote, its policy names
  `macos-arm64` and lets its signer `sessions` claim `macos-arm64`
  alone, and on a macOS host that signs as `sessions` a worktree's
  `sluice exec bolt/x` passes `a:test`, and its submission's combination
  replays `a:test` on that host
- **THEN** both results name `macos-arm64`, the replay is proven by the
  worktree's pass, and the submission lands with no run of `a:test`
  again
  (`a_pass_a_worktrees_run_signs_proves_the_gates_replay_on_its_system`
  in `crates/sluice-conformance/tests/conformance/peers.rs`)

### Requirement: A branch names the systems each check needs
A branch's table SHALL accept `systems`, the systems every required
check needs, and `[branches."<pattern>".systems_for]`, the systems one
check needs in place of those. A combination SHALL pass only when every
required check passes on every system named for it. A check with none
named SHALL take one pass from any system (86).

#### Scenario: A build on three systems
- **WHEN** `main` has `systems = ["linux-x64"]` and `systems_for."cli:build" = ["linux-x64", "linux-arm64", "macos-arm64"]`
- **THEN** a combination passes only when `cli:build` passed on all three and every other required check passed on `linux-x64`

#### Scenario: No systems named
- **WHEN** `bolt/*` names no systems and `#check-fast` passed on `macos-arm64` alone
- **THEN** `#check-fast` reads as passed for a combination of a bolt

### Requirement: A combination opens one run per system and place
The lead SHALL open, for each combination, one run per system some
required check needs and per list of places its checks may run in,
holding the checks that need that system and may run in those places.
Checks needing no system SHALL go in one of the runs of their places,
or in a run any system may take when there is none (86;
`a-policy-lists-where-a-check-may-run@840893b4924b`).

#### Scenario: Runs of one combination
- **WHEN** a combination of `main` is opened under the policy above
- **THEN** three runs are open: `linux-x64` with every required check, `linux-arm64` and `macos-arm64` with `cli:build` alone

#### Scenario: Two places on one system
- **WHEN** `main` requires `#check-static` and `cli:dist-aarch64-darwin`, each on `macos-arm64`, and `[runs_on]` gives `"cli:dist-*" = ["github"]` alone
- **THEN** two runs of `macos-arm64` are open: one with `#check-static`, which a host or a pool may take, and one with `cli:dist-aarch64-darwin`, which only `github` may take

#### Scenario: A pool of hosts on one system
- **WHEN** `main` requires `#check-static` and `a:test`, each on `macos-arm64`, `[pools.studio]` is a pool of hosts, and `[runs_on]` gives `"a:test" = ["studio"]` alone
- **THEN** two runs of `macos-arm64` are open: one with `#check-static`, which any trusted host may take, and one with `a:test`, which only `studio`'s machines may take

### Requirement: A combination gets a run of each check the gate in force requires
A combination under test or passed whose runs hold no result for a check
on a system that the gate at the branch's revision requires, as a
landing ahead of it that changed the gate leaves it, SHALL get a run of
each it lacks, opened as its other runs were, and SHALL land only once
they pass. A landing ahead that keeps the gate SHALL open no run of it
(`every-required-check-has-a-verdict-before-the-branch-moves@f2b8c5b43bf7`).

#### Scenario: A landing ahead adds a check
- **WHEN** `bolt/x` requires `a:test` with a window of two, `#1` adds `b:test` to its `require`, `#2`'s combination is formed on `#1`'s and both are under test, and `#1` passes and lands
- **THEN** `#2`'s combination gets a run of `b:test` and lands only once it passes
  (`a_combination_behind_a_landing_that_adds_a_check_runs_it_before_it_lands` in
  `crates/sluice-conformance/tests/conformance/verdicts.rs`)

#### Scenario: It had passed
- **WHEN** `#3`'s combination passed behind `#2`'s, still under test, as `#1`, ahead of both, lands and adds `b:test`
- **THEN** `#3`'s combination is under test again with a run of `b:test`, and lands only once it passes
  (`a_passed_combination_behind_a_landing_that_adds_a_check_runs_it_before_it_lands`)

#### Scenario: A landing ahead keeps the gate
- **WHEN** `#1` changes only `a/lib` and lands while `#2`'s combination is under test
- **THEN** `#2`'s combination lands on the runs it was opened with, and no run of it opens again
  (`a_combination_behind_a_landing_that_keeps_the_gate_lands_on_its_own_runs`)

### Requirement: A run is taken only on its system
A run SHALL be claimed only by a host whose system it is and whose
signer may claim that system, or started on a pool that has a runner for
it. A run that no live host or pool can take SHALL stay open, and once
the combination's `timeout` has passed since the run opened it SHALL end
with no outcome: the combination is not passed and nobody is blamed
(66, 87; run-life).

#### Scenario: Nobody runs the system
- **WHEN** a run needs `macos-arm64` and no host or pool lists it
- **THEN** the run stays open, and when the branch's `timeout` passes it ends with no outcome, `cli:build` on `macos-arm64` named as having had no host that may take it live, the combination not passed and no submission blamed

### Requirement: The CLI shows a result per check per system
`sluice status`, `sluice overview` and a blamed submission's report SHALL
name the system of every result they show, and a failure SHALL name the
check and the system it failed on.

#### Scenario: A failure on one system
- **WHEN** `cli:build` fails on `linux-arm64` only
- **THEN** the blamed submission's report names `cli:build` on `linux-arm64` and the place its output is kept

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
  `crates/sluice-conformance/tests/conformance/peers.rs`)
