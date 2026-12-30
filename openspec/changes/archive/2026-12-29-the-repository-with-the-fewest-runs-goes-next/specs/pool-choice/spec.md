# Spec Delta

## ADDED Requirements

### Requirement: No pool's job starts for a take that a host can run

sluice SHALL start no pool's job for a run that holds only takes that it
made and that nobody waits for, while a live host can take that run,
however long the run waits for room. Where no live host can take it, a pool
SHALL take it as any run
(`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).

#### Scenario: A full host

- **WHEN** the one host that may run a take of `main` into `bolt/x` stays
  full for two hours, the pool's usual start is 90 seconds, and nothing
  else is in `bolt/x`'s queue
- **THEN** no job of the pool starts, and the host claims the run once it
  has room
  (`no_pools_job_starts_for_a_take_nobody_waits_for` in
  `crates/sluice-conformance/tests/conformance/peers.rs`)

#### Scenario: Work joins the branch

- **WHEN** the same holds, and work is submitted to `bolt/x`
- **THEN** the take's run goes to the pool once it has waited the pool's
  usual start time
  (`a_take_somebody_waits_for_goes_to_the_pool` in
  `crates/sluice-conformance/tests/conformance/peers.rs`)

#### Scenario: No host of its system

- **WHEN** no live host is of the system of a take's run, and the pool has
  a runner of it
- **THEN** the pool's job starts at once
  (`no_pools_job_starts_for_a_take_nobody_waits_for` in
  `crates/sluice-conformance/tests/conformance/peers.rs`)
