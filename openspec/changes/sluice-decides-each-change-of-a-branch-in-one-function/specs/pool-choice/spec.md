## Purpose

Chooses which host or pool takes each run, so that a team's own hosts
are used first and a pool costs only what they cannot take.

## ADDED Requirements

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
host SHALL write the run's state, and the job SHALL write none.

#### Scenario: A job is started

- **WHEN** the lead starts a job for a run
- **THEN** the run is claimed for the pool from that start, and the lead
  writes each state after it

### Requirement: How the lead counts room

The lead SHALL count its own room, and each live host's from its last
sign of life. A host that declined the run SHALL count for nothing. A
pool of hosts SHALL claim for itself, and the lead SHALL start nothing
for it. Where such a pool can grow, it SHALL count as a host with room
for its own usual start time.

#### Scenario: A host declined

- **WHEN** `studio` has room and declined the run
- **THEN** the lead counts `studio` for nothing for that run

#### Scenario: A pool that can grow

- **WHEN** a pool of hosts can grow, and none of its machines has room
- **THEN** the lead waits that pool's usual start time before it starts
  a job elsewhere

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
