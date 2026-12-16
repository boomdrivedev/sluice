# Spec Delta

## MODIFIED Requirements

### Requirement: The overview gives the host's room

`sluice overview --json` SHALL give a top-level `room`, `{bound, queue,
sessions, reserve}`: the host's `[runs] max`, the submissions' runs
running on the host, every repository's, the session runs on the host,
and the even shares kept from session runs (session-runs-1 clause 91;
71). `sluice exec` SHALL start a session run only where its cost fits
the room's `cores` and `memory` left, less the reserve, so the two read
the same numbers.

#### Scenario: Room

- **WHEN** the allocation is twelve cores with `max = 3` and none
  reserved, no cost is declared, `main` has 2 combinations under test and
  one agent's checks are running
- **THEN** `room` is `{bound: 3, queue: 2, sessions: 1, reserve: 0}`
  beside its `cores` and `memory`

#### Scenario: Another repository's check

- **WHEN** an agent in another repository on the host is running its
  checks
- **THEN** `room.sessions` counts it and no entry of `sessions[]` has its
  `run`

#### Scenario: Another repository's submission

- **WHEN** another repository on the host has one combination's run
  running
- **THEN** `room.queue` counts it, and no branch of this repository shows
  it under test

#### Scenario: An agent waits on another repository's queue

- **WHEN** the allocation holds two runs of the even share (`max = 2`)
  with none reserved and no cost declared, and two other repositories
  each have one combination's run running
- **THEN** `sluice exec` prints `waiting: the host is full` and starts
  once one of them ends

### Requirement: The counts say when checks hold the queue back

The counts line of `sluice`, `sluice status <branch>` and `sluice
overview` SHALL add `· 1 slot to an agent's checks`, or `· N slots to
agents' checks`, to a branch when the host has no room for a run of the
even share, at least one session run holds room, and that branch has a
submission queued while fewer of its candidates are under test than its
window; and SHALL add nothing otherwise.

#### Scenario: Held back

- **WHEN** the allocation holds three runs of the even share, `main`
  tests 2 combinations of a window of 3 with a third submission queued,
  and one agent's checks of the even share are running
- **THEN** `main`'s line reads `testing 2 at once (up to 3) · 1 slot to
  an agent's checks`

#### Scenario: Not held back

- **WHEN** an agent's checks are running and the host has room for a run
  of the even share
- **THEN** the line says nothing of checks

## ADDED Requirements

### Requirement: The overview's room gives the host's cores and memory

`room` SHALL also give `cores`, `{allocation, queue, sessions, reserve,
share}`, and `memory`, `{allocation, queue, sessions}` in bytes: the
gate's allocation, what the submissions' runs and the session runs on
the host hold, the cores kept from session runs, and the even share.
`sluice status` with no target SHALL print the cores and memory held of
the allocation on its host line.

#### Scenario: A release build and an agent's checks

- **WHEN** the allocation is twelve cores and 48 GiB with `max = 3` and
  none reserved, a combination's run costing eight cores and 12 GiB is
  under test, and an agent's checks costing one core are running
- **THEN** `room.cores` is `{allocation: 12, queue: 8, sessions: 1,
  reserve: 0, share: 4}`, `room.memory` gives 48 GiB, 12 GiB and 0 in
  bytes, and the host line reads that 9 of 12 cores and 12G of 48G are
  held
