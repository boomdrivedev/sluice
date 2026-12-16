## MODIFIED Requirements

### Requirement: The counts say when checks hold the queue back

The counts line of `sluice`, `sluice status <branch>` and `sluice
overview` SHALL add `· held back by 1 agent's checks`, or `· held back
by N agents' checks`, to a branch when the host has no room for a run of
the even share, at least one session run holds room, and that branch has
a submission queued while fewer of its candidates are under test than
its window; and SHALL add nothing otherwise.

#### Scenario: Held back

- **WHEN** the allocation holds three runs of the even share, `main`
  tests 2 combinations of a window of 3 with a third submission queued,
  and one agent's checks of the even share are running
- **THEN** `main`'s line reads `testing 2 at once (up to 3) · held back
  by 1 agent's checks`

#### Scenario: Not held back

- **WHEN** an agent's checks are running and the host has room for a run
  of the even share
- **THEN** the line says nothing of checks

#### Scenario: A build and a check leave less than the even share

- **WHEN** the allocation is twelve cores with an even share of four, a
  combination's run costing eight cores is under test, an agent's checks
  costing one core are running, and `main` has a submission queued with
  room in its window
- **THEN** `main`'s line ends `· held back by 1 agent's checks`, though
  only two runs hold room

### Requirement: The overview's room gives the host's cores and memory

`room` SHALL also give `cores`, `{allocation, queue, sessions, reserve,
share}`, and `memory`, `{allocation, queue, sessions}` in bytes: the
gate's allocation, what the submissions' runs and the session runs on
the host hold, the cores kept from session runs, and the even share.
`sluice status` with no target SHALL print the cores and memory held of
the allocation at the head of its host line.

#### Scenario: A release build and an agent's checks

- **WHEN** the allocation is twelve cores and 48 GiB with `max = 3` and
  none reserved, a combination's run costing eight cores and 12 GiB is
  under test, and an agent's checks costing one core are running
- **THEN** `room.cores` is `{allocation: 12, queue: 8, sessions: 1,
  reserve: 0, share: 4}`, `room.memory` gives 48 GiB, 12 GiB and 0 in
  bytes, and the host line begins `host: 9 of 12 cores and 12G of 48G
  held`

## ADDED Requirements

### Requirement: The overview names each branch that checks hold back

`sluice overview --json` SHALL give each branch whose counts line says
agents' checks hold its queue back `held_by_checks`, the number of
agents' checks that line names, and SHALL give no other branch the key,
so a reader of the document says a queue is held back exactly when the
counts line does.

#### Scenario: A branch held back

- **WHEN** the host has no room for a run of the even share, one agent's
  checks are running, and `main` has a submission queued with room in its
  window
- **THEN** `main`'s entry of `branches[]` gives `held_by_checks: 1`

#### Scenario: A branch with room

- **WHEN** an agent's checks are running and the host has room for a run
  of the even share
- **THEN** no entry of `branches[]` gives `held_by_checks`

### Requirement: The host line leads with the room

The host line of `sluice status` with no target, `sluice overview` and
the home view SHALL read `host: C of A cores and M of N held`, then
`Q queue`, `S agent(s)`, `waiting: ...` while runs wait for room, and
`an agent's next` where the next contested run is an agent's, leaving out
a part that is zero, while any run holds room or waits. It SHALL give no
count of runs against `[runs] max`. Memory SHALL read in G, M or K to
one decimal place, a whole number without it.

#### Scenario: A combination, an agent and a wait

- **WHEN** the allocation is twelve cores and 48 GiB, a combination's run
  holds eight cores and 12 GiB, an agent's checks hold one core, and one
  combination waits for room
- **THEN** the host line reads `host: 9 of 12 cores and 12G of 48G held ·
  1 queue · 1 agent · waiting: 1 combination`

#### Scenario: More runs than max

- **WHEN** the allocation is twelve cores and 48 GiB with `max = 3`, and
  twelve agents' checks costing one core each are running
- **THEN** the host line reads `host: 12 of 12 cores and 0B of 48G held ·
  12 agents`, and names no `of 3 runs`
