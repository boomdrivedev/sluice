## MODIFIED Requirements

### Requirement: A claim counts only when its signer may make it
A result's executor kind, whether it was confined, and its system SHALL
be claims in its signed record. A result SHALL be read as confined only
when its record claims it and its signer has `confined = true`, and as
on a system only when its signer's `systems` include it. sluice SHALL
never infer confinement (79, 29). sluice SHALL never infer a signed
result's system either: every host SHALL read a signed result on the
system its record claims, and on no system where its record claims none.
A run's own reading and its landing's reading SHALL agree on it.
(`a-claim-counts-only-when-its-signer-may-make-it@e1caead038ec`,
`a-replay-counts-only-through-a-trusted-pass-for-its-key@36c75975cce1`)

#### Scenario: An unconfined signer claims confinement
- **WHEN** a result signed by `sessions`, whose table has `confined = false`, claims it was confined
- **THEN** a branch with `confined = true` reads it as not confined, and a bolt whose `trust` lists `sessions` reads it as it is, unconfined

#### Scenario: A signed pass on no system
- **WHEN** `bolt/x`'s policy names `macos-arm64` alone, a host the policy names no system for signs a pass of `a:test` as `sessions` on no system, and a macOS host's run of a combination replays `a:test`
- **THEN** the run reads the replay as unproven, its follow-up runs `a:test` with no replay on `macos-arm64`, and the submission lands with no check read as not signed
  (`a_signed_pass_on_no_system_proves_no_replay_on_a_named_one` in
  `crates/sluice-conformance/tests/peers.rs`)

#### Scenario: A run's end and its landing agree on a replay
- **WHEN** a macOS host's run of a combination of `bolt/x` replays `a:test`, and the only pass of its key is a worktree's, signed as `sessions`
- **THEN** the run's end and the landing both read the replay as proven where that pass names `macos-arm64`, and both read it as unproven where it names no system
  (`a_runs_end_and_its_landing_agree_on_a_replay_only_a_session_pass_proves`
  in `crates/sluice-core/src/step.rs`)
