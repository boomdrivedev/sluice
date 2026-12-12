# Spec Delta

## MODIFIED Requirements

### Requirement: A test the policy marks cold is given no cache

A branch's policy SHALL be able to mark tests cold with `[tests] cold`,
a list of tests named as the gate's `require` names them. A run that
holds a test so marked SHALL be given none of the host's caches: no
declared directory or socket opened, no declared variable set (35).

#### Scenario: A cold test under moon

- **WHEN** `[tests] cold = ["#bench"]` and a combination's run holds a
  moon task tagged `bench`
- **THEN** the run's command gets none of the declared variables, and
  under the sandbox cannot write the declared `dir`
  (`a_cold_test_gets_no_cache` in `crates/sluice/tests/profiles/moon.rs`)

#### Scenario: A run with no cold test

- **WHEN** `[tests] cold` names tests none of which the run holds
- **THEN** the run is given every declared cache (`a_cold_test_gets_no_cache`)

#### Scenario: A cold command

- **WHEN** the runner is `"command"` and `[tests] cold` lists its
  command
- **THEN** the command gets none of the declared variables
  (`a_cold_command_gets_no_cache` in `crates/sluice/tests/checks.rs`)
