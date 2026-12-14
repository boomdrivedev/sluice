## MODIFIED Requirements

### Requirement: A claim counts only when its signer may make it
A result's executor kind, whether it was confined, and its system SHALL
be claims in its signed record. A result SHALL be read as confined only
when its record claims it and its signer has `confined = true`, and as
on a system only when its signer's `systems` include it. sluice SHALL
never infer confinement (79, 29).
(`a-claim-counts-only-when-its-signer-may-make-it@e1caead038ec`)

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

## ADDED Requirements

### Requirement: sluice exec refuses an agent's checks on a host whose signer may not claim its system
On a branch whose records are on its remote, `sluice exec <branch>` SHALL
refuse to run the branch's checks, running and recording nothing, where
the policy at the revision it read trusts the signer this host signs as
and that signer may not claim this host's system. A command after `--`
SHALL never be refused for it
(`a-host-where-agents-run-checks-signs-for-its-own-system@17a997c1608a`).

#### Scenario: A signer that may claim no system
- **WHEN** `main` is on its remote, its policy trusts `lead`, whose `systems = []`, this host signs as `lead`, and an agent runs `sluice exec main` in a worktree holding a change
- **THEN** nothing runs or is recorded, exec exits 2, and it says `refused: this host signs as lead, which main's policy lets claim no system (systems = []), so main's gate would count none of its passes; a host where agents run their checks signs as a signer that names its system ([signing] signer)`
  (`exec_refuses_the_checks_of_a_host_whose_signer_claims_no_system` in
  `crates/sluice/tests/exec.rs`)

#### Scenario: A signer that names another system
- **WHEN** `main`'s policy names `linux-x64` and `macos-arm64`, trusts `box`, whose `systems = ["linux-x64"]`, and this host, a macOS host on aarch64, signs as `box`, and an agent runs `sluice exec main`
- **THEN** nothing runs or is recorded, exec exits 2, and it says `refused: this host signs as box, which main's policy lets claim only linux-x64, not macos-arm64, the system this host is, so main's gate would count none of its passes; name macos-arm64 in [signers.box] systems, or sign as a signer that names it ([signing] signer)`
  (`exec_refuses_the_checks_of_a_host_whose_signer_names_another_system`
  in `crates/sluice/tests/exec.rs`)

#### Scenario: The refusal for scripts
- **WHEN** the agent of the first scenario runs `sluice exec main --json`
- **THEN** its one document is `{"error": {"kind": "refused", "message": …}}`, the message the same words without `refused: `
  (`exec_refuses_the_checks_of_a_host_whose_signer_claims_no_system`)

#### Scenario: A command runs
- **WHEN** the agent of the first scenario runs `sluice exec main -- true`
- **THEN** the command runs, nothing is recorded, and exec exits 0
  (`exec_refuses_the_checks_of_a_host_whose_signer_claims_no_system`)

#### Scenario: A signer that names this host's system
- **WHEN** this host, a macOS host on aarch64, signs as `box`, and `main`'s policy gives `box` `systems = ["linux-x64", "macos-arm64"]`, or no `systems`
- **THEN** `sluice exec main` is not refused for it, and runs the checks
  (`a_session_is_refused_only_where_a_trusted_signer_may_not_claim_the_hosts_system`
  in `crates/sluice-core/src/session.rs`)

#### Scenario: A host the policy names no system for
- **WHEN** `main`'s policy names only `macos-arm64`, this host is a Linux host on x86_64, and it signs as `box`, whose `systems = ["macos-arm64"]`
- **THEN** `sluice exec main` is not refused for it, since `box` may claim a run that names no system, and its passes count for a check that needs none
  (`a_session_is_refused_only_where_a_trusted_signer_may_not_claim_the_hosts_system`)

#### Scenario: What exec never refuses for it
- **WHEN** this host signs as `lead`, whose `systems = []`, and `main`'s trust does not name `lead`, or this host has no `[signing]`, or the branch keeps its records in the host's own files
- **THEN** `sluice exec main` is not refused for it
  (`a_session_is_refused_only_where_a_trusted_signer_may_not_claim_the_hosts_system`)

### Requirement: Every host reads a signed result on the system its record claims
sluice SHALL never infer a signed result's system: every host SHALL read
a signed result on the system its record claims, and on no system where
its record claims none. A run's own reading and its landing's reading
SHALL agree on it.
(`a-replay-counts-only-through-a-trusted-pass-for-its-key@36c75975cce1`)

#### Scenario: A pass that names no system, read on a named system
- **WHEN** a pass of `a:test` signed as `sessions` names no system, and a macOS host whose policy names `macos-arm64` reads it for a replay of `a:test`
- **THEN** it reads the pass on no system, never on `macos-arm64`, and the replay as unproven
  (`a_signed_pass_on_no_system_proves_no_replay_on_a_named_one` in
  `crates/sluice-conformance/tests/peers.rs`)

#### Scenario: The run and its landing read one system
- **WHEN** the only pass of a replayed key is a worktree's, signed as `sessions`, read once at the run's end and once at the landing
- **THEN** both read it on the system its record names, or on none, and so read the replay alike
  (`a_runs_end_and_its_landing_agree_on_a_replay_only_a_session_pass_proves`
  in `crates/sluice-core/src/step.rs`)
