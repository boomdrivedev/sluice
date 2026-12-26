## ADDED Requirements

### Requirement: Results under two grants are weighed apart

The gate SHALL weigh a key's results for a flake only among results
under the run's grant, and SHALL prove a replay only by a counted pass
under the run's grant, on a branch with signers and a remote as on a
branch with no signers or no remote (19, 108, 138; rules core.9,
core.34).

#### Scenario: A fail under a narrower profile

- **WHEN** a test's key holds a fail under one grant, and a run under
  another grant passes it, on a branch with `flaky = "fail"`
- **THEN** the run reads the test passed, and names no flake
  (`a_key_is_flaky_only_under_the_same_grant` in
  `crates/sluice-core/src/verdict.rs`)

#### Scenario: A fail under the same grant

- **WHEN** a test's key holds a fail under a grant, and a run under the
  same grant passes it, on a branch with `flaky = "fail"`
- **THEN** the run reads the test failed as flaky, as before
  (`a_key_is_flaky_only_under_the_same_grant`)

#### Scenario: A branch with signers and a remote

- **WHEN** a signer the branch counts signed a fail of a key under one
  grant, and a run under another grant passes it
- **THEN** the run reads the test passed
  (`a_key_is_flaky_only_under_the_same_grant`)

#### Scenario: A replay under another grant

- **WHEN** a run replays a test whose only counted pass is under another
  grant
- **THEN** the replay is unproven, and the test runs again with no
  replay (`a_replay_is_proven_only_by_a_pass_under_its_grant`)

#### Scenario: Through the queue

- **WHEN** a submission is blamed for a fail of `a:test` under one
  grant, and the same work is submitted again from a host whose runs are
  under another grant, where it passes
- **THEN** it lands, and no flake is named
  (`a_fail_under_another_grant_is_never_weighed_against_a_pass` in
  `crates/sluice-conformance/tests/conformance/verdicts.rs`)

## MODIFIED Requirements

### Requirement: A result with no grant is weighed only with others with none

A result recorded with no grant SHALL be read as run under a grant
unknown: weighed with others recorded with none, and never with a result
or a run that carries one. Such a line SHALL read back with no grant and
be written again without one (138).

#### Scenario: An old fail

- **WHEN** a key holds a fail recorded with no grant, and a run that
  records a grant passes it
- **THEN** the run reads the test passed
  (`a_key_is_flaky_only_under_the_same_grant`)

#### Scenario: Two old lines

- **WHEN** a key holds a pass and a fail, both recorded with no grant,
  and a run recorded with no grant reads them
- **THEN** they read as the branch's `flaky` says, as before
  (`a_key_is_flaky_only_under_the_same_grant`)

#### Scenario: An old line read back

- **WHEN** the branch holds a result whose executor names no grant
- **THEN** it reads with none and is written again without one
  (`a_result_line_with_no_grant_reads_back` in
  `crates/sluice-core/src/records.rs`)

### Requirement: A signed run's limits and grant are read from its statement

A signed run's statement SHALL carry the limits its executor held it to
and its grant, and a signed result's SHALL be read from that statement
alone, needing no allowance of its signer's. One statement SHALL hold
one executor's limits and grant. A statement with neither SHALL read
with none (19, 138; rule core.22).

#### Scenario: Two grants in one combination

- **WHEN** a host signs results of one combination run under two grants,
  held to `network = "localhost"` and the container engine
- **THEN** they are signed as two statements, and each result reads back
  with those limits and the grant it was run under
  (`a_signed_runs_grant_is_read_from_its_statement` in
  `crates/sluice/src/signing/runs.rs`)

#### Scenario: An older statement

- **WHEN** a branch's records hold a result whose statement is signed
  with no limits and no grant
- **THEN** its results read with none
  (`a_statement_with_no_grant_reads_with_none` in
  `crates/sluice/src/signing/statement.rs`)

### Requirement: A signed result is weighed only under the run's limits

On a branch with signers and a remote, a key's results SHALL be weighed
for a flake, and a replay proven, only among signed results held to the
run's limits, as on a branch with no signers or no remote (19, 83;
record 0072).

#### Scenario: Another network

- **WHEN** a counted signer's fail of a key was held to no network, and
  a run held to `network = "localhost"` passes it, on a branch with
  `flaky = "fail"`
- **THEN** the run reads the test passed
  (`a_signed_key_is_weighed_only_under_the_runs_limits` in
  `crates/sluice-core/src/verdict.rs`)

### Requirement: A replay another grant's pass does not prove says so

Where a counted result of a replayed key is held to the run's limits but
for its grant, and none is under the run's grant, the `unproven` line
SHALL give the replay's why as `no result of its key was run under this
run's grant`, after the limits' why, on every branch (108, 138).

#### Scenario: Another grant

- **WHEN** a replay's key holds a trusted pass held to the run's limits
  under another grant, on a branch with no signers or no remote, and a
  counted signer's pass so held under another grant, on one which has
  signers and a remote
- **THEN** each replay's why is `no result of its key was run under this
  run's grant` (`an_unproven_replay_names_another_grant` in
  `crates/sluice-core/src/verdict.rs`)

#### Scenario: Other limits on a signed branch

- **WHEN** a replay's key holds only a counted signer's pass held to
  other limits, on a branch with signers and a remote
- **THEN** its why is `no result of its key was held to this run's
  limits` (`an_unproven_replay_names_another_grant`)

## REMOVED Requirements

### Requirement: Results under two grants are never weighed together

**Reason**: "Results under two grants are weighed apart" states it for a
branch's records as they are, without the scenarios that they made
untrue.

**Migration**: Read "Results under two grants are weighed apart" in this
spec.
