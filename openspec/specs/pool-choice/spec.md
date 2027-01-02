# pool-choice Specification

## Purpose

Chooses which host or pool takes each run, so that a team's own hosts
are used first and a pool costs only what they cannot take.

## Requirements

### Requirement: A host with room comes before a pool

A run SHALL go to a host with room whose result the gate trusts, which
claims it before it starts, and else to a pool. A pool's job SHALL run
it only once no live host that may take it has had room for the pool's
usual start time. So a pool SHALL cost only what the team's own hosts
cannot take.

#### Scenario: A full host becomes free

- **WHEN** the one host that may take the run is full, and has room
  again before the pool's usual start time has passed
- **THEN** the host claims the run, and no job starts

#### Scenario: It stays full

- **WHEN** the host stays full for longer than the pool's usual start
  time
- **THEN** the pool's job starts

### Requirement: Which run a host may take

A host SHALL take a run only where the run's system is its own or one
that it lists, each check of the run may run there, and the gate trusts
its result. So with signers any host of the drive with a trusted key
SHALL be able to take it, and with none the leading host alone.

#### Scenario: No signers, two hosts

- **WHEN** two hosts share a drive, and `main` names no signers
- **THEN** the host that leads `main` takes its runs, and the other
  takes none

### Requirement: The start of a pool's job is its claim

For a pool's job, the start of the job SHALL be the claim. The leading
host SHALL write the run's state, and the job SHALL write none. The lead
SHALL name the pool's runner for the run's system, and no machine
(`a-pools-job-start-is-its-claim-and-a-lost-job-lapses`).

#### Scenario: A job is started

- **WHEN** the lead starts a job for a run
- **THEN** the run is claimed for the pool from that start, and the lead
  writes each state after it

### Requirement: How the lead counts room

The lead SHALL count its own room, and each live host's from its last
sign of life. A host that declined the run SHALL count for nothing, and
SHALL not keep the run from a pool. A pool of hosts SHALL claim for
itself, and the lead SHALL start nothing for it.

#### Scenario: A host declined

- **WHEN** `studio` has room and declined the run, and no other host may
  take it
- **THEN** the lead counts `studio` for nothing for that run, and the
  pool's job starts

### Requirement: Which pool the lead takes

The lead SHALL try the pools that start jobs in the policy's order. It
SHALL take the first that has a runner of the run's system, a trusted
signer and leave to run its checks. It SHALL not wait where the pool has
no recorded start, or where the run's checks may run only in pools that
start a job.

#### Scenario: The second pool

- **WHEN** the first pool has no runner for the run's system, and the
  second has one
- **THEN** the second pool takes the run

#### Scenario: A check for a pool alone

- **WHEN** `cli:dist` may run only in `forge`
- **THEN** the job starts at once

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
