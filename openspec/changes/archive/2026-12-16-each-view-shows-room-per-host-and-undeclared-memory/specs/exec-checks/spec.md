## MODIFIED Requirements

### Requirement: The host line leads with the room

The host line of `sluice status` with no target and `sluice overview`
SHALL read `host: C of A cores and M of N held`, then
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
- **THEN** the host line reads `host: 12 of 12 cores held, memory not
  declared · 12 agents`, and names no `of 3 runs`

## ADDED Requirements

### Requirement: A room that holds no memory says memory is not declared

Where the runs a host holds hold no memory, since no check of them
declares memory, the host line of `sluice status` and `sluice overview`
SHALL read `host: C of A cores held, memory not declared` in place of the
memory held of the allocation, and SHALL never say the memory is free.

#### Scenario: Checks that declare no memory

- **WHEN** the allocation is twelve cores and 48 GiB, and an agent's
  checks costing one core, declaring no memory, are running
- **THEN** the host line reads `host: 1 of 12 cores held, memory not
  declared · 1 agent`, and gives no `of 48G`
  (`a_room_that_holds_no_memory_says_it_is_not_declared` in
  `crates/sluice/tests/cli.rs`)
