# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: The bound is the host's, across every repository`
- TO: `### Requirement: The gate's allocation is the host's, across every repository`

## MODIFIED Requirements

### Requirement: The gate's allocation is the host's, across every repository

The host's room SHALL be the gate's allocation of cores and memory less
the costs of every check running on the host: every repository's
submissions' runs, agents' runs (`sluice exec`) and previews' runs. A
run SHALL start only while the costs the host holds, with its own, fit
the allocation in cores and in memory, whatever repository, branch or
window it serves (71;
`the-hosts-bound-is-one-count-that-sluice-host-keeps@ac1430f89f7b`).

#### Scenario: Three repositories share a bound of three (S60)

- **WHEN** three repositories on one host each have submissions queued,
  the host gives sluice eighteen cores, its settings set `max = 3`, no
  policy declares a cost, and four combinations, at least one in each
  repository, are ready to test at once
- **THEN** three runs start, six cores each, and the fourth starts only
  once one of the three has ended, whichever repository it belongs to

#### Scenario: Another repository's agent run holds the bound

- **WHEN** the allocation is eight cores with `max = 2` and no cost
  declared, an agent in repository B is running `sluice exec`,
  repository A's own run is under test, and A has another combination
  ready
- **THEN** A starts no further run until one of the two ends

#### Scenario: Twelve static checks at once

- **WHEN** the allocation is twelve cores with `max = 3`, every
  repository's policy gives `"#check-static" = { cores = 1 }`, and
  twelve agents each run `sluice exec` of `#check-static` alone
- **THEN** all twelve runs go at once, one core each, and a thirteenth
  waits

#### Scenario: Memory is full before the cores

- **WHEN** the allocation is twelve cores and 16 GiB, a release build
  costing four cores and 12 GiB runs, and a second one is ready
- **THEN** the second waits until the first ends, though eight cores are
  free

### Requirement: The host's count is kept in the host process

sluice's host process SHALL keep the host's count, the cost each run
started holds, each room held and each run waiting, and no other process
of this sluice SHALL decide whether a run may start (71, 135). A running
check SHALL also be recorded in the host's state with its cost, never in
a branch's records, so the next host process counts the runs that
outlived the last. A record whose run ended, or whose room was given
back unstarted, SHALL count for nothing (core.11, core.18).

#### Scenario: A killed run frees its part of the bound

- **WHEN** a submission's run's supervisor is killed with its record left
  in the host's state
- **THEN** the host process counts it no longer and may start a run in
  its stead

#### Scenario: A finished run waiting for its result to be read

- **WHEN** a submission's run has ended and its round has not yet read its
  result
- **THEN** its cost no longer counts against the allocation

#### Scenario: A run that outlived the host process

- **WHEN** the allocation holds one run of the even share (`max = 1`), a
  combination's run is under test, and the host process is killed and
  then started again by a command
- **THEN** the new host process counts the run's cost, and starts no
  other until it ends

#### Scenario: A release build that outlived the host process

- **WHEN** the allocation is twelve cores, a run costing eight cores is
  under test, and the host process is killed and started again
- **THEN** the new host process counts eight cores held, and a run
  costing six waits until the release build ends

#### Scenario: A record that names no cost

- **WHEN** the host's state holds a running check's record that names no
  cost, as an older sluice wrote it, on an allocation of twelve cores
  with `max = 3`
- **THEN** the host process counts it at the even share, four cores

### Requirement: Nothing but the count decides

sluice SHALL read no load average, CPU use or other measure of what the
host is doing, and no check's measured figures, to decide whether a run
starts or how many cores it is given: the allocation and the costs are
set in advance, and what the host runs beside sluice is its keeper's to
leave room for (71;
`each-run-gets-the-cores-of-its-cost@8dc90c05b3bb`).

#### Scenario: A busy host under its bound

- **WHEN** the host is busy with work outside sluice and the costs the
  host holds leave room for a ready combination's run
- **THEN** the run starts, given the same cores as on an idle host

### Requirement: A combination's run starts first, taking turns with sessions' runs

Where a combination's run and a run a session or a preview asks for wait
for room at once, the combination's SHALL start first. Once a
combination's run has started in room a waiting session's or preview's
run could have taken, the next such room SHALL go to that waiting run,
and the turn SHALL then be the combinations' again (150, S75). The room
the host's config keeps for combinations, `[runs] reserved` even shares
of cores, SHALL never be a session's or a preview's.

#### Scenario: Turns on a bound of two (S75)

- **WHEN** the allocation holds two runs of the even share (`max = 2`)
  with none reserved and no cost declared, two agents' checks hold both,
  a third agent's check waits, and a combination falls due on `main`
- **THEN** when the first agent's run ends the combination's run starts
  and the third agent's check still waits, and when the second agent's
  run ends the third agent's check starts, though `main`'s next
  combination waits

#### Scenario: The reserve

- **WHEN** the allocation is eight cores with `max = 2` and `reserved =
  1`, no cost declared, one agent's check runs, and no combination waits
- **THEN** a second agent's check waits, and the four free cores are
  left for a combination

### Requirement: A check waiting for room says why

A `sluice exec` or `sluice preview` waiting for room SHALL say once why
it waits: `waiting: the host is full`, or `waiting: a combination's run
starts first` while the room is owed to a waiting combination.

#### Scenario: A full host

- **WHEN** the costs the host holds leave no room for an agent's run of
  `sluice exec main`
- **THEN** it prints `waiting: the host is full` once, and starts once
  room frees

#### Scenario: A free run owed to a combination

- **WHEN** the allocation holds two runs of the even share, one is free,
  a combination waits for it and the turn is the combinations', and an
  agent runs `sluice exec main`
- **THEN** it prints `waiting: a combination's run starts first`

### Requirement: What sluice may use is what the host gives it

Where the host limits sluice by its affinity or its cgroup quota, the
cores sluice may use SHALL be that limit. Where the host gives sluice no
such limit and the host's settings state none, they SHALL be all the
host's cores (71). A run whose checks declare no cost SHALL take the
even share, the cores sluice may use divided by the bound
(`each-run-gets-the-cores-of-its-cost@8dc90c05b3bb`).

#### Scenario: A Linux host whose quota gives sluice six of its sixteen cores

- **WHEN** sluice runs under a quota of six cores on a host of sixteen,
  the host's settings set `max = 2` and no `cores`, and no check of a
  run declares a cost
- **THEN** the run is given three cores

#### Scenario: A Mac with nothing stated

- **WHEN** a Mac has eighteen cores, its host's settings set `max = 3`
  and no `cores`, and no check of a run declares a cost
- **THEN** the run is given six cores

### Requirement: The keeper states the cores sluice may use where the host gives no limit

Where the host gives sluice no affinity or quota, `[runs] cores` in the
host's settings SHALL be the cores sluice may use: the even share, which
a run whose checks declare no cost takes, is `cores` divided by the
bound, and with no `max` the bound is a quarter of `cores`, never less
than one (71; `each-run-gets-the-cores-of-its-cost@8dc90c05b3bb`).

#### Scenario: A Mac keeps six cores for its agents

- **WHEN** a Mac has eighteen cores, its host's settings set `max = 3`
  and `cores = 12`, and no check of any run declares a cost
- **THEN** three runs may go at once and each is given four cores:
  `SLUICE_JOBS=4`, and under the moon runner `--concurrency 4`

#### Scenario: Stated cores and no bound

- **WHEN** a Mac has eighteen cores, its host's settings set `cores = 8`
  and no `max`, and no check of a run declares a cost
- **THEN** the bound is two and the run is given four cores

## REMOVED Requirements

### Requirement: Each run is given the cores sluice may use divided by the bound

**Reason**: A run's cores are now its cost, the largest declared cost of
its checks or the even share, not an even share of a count of runs
(`each-run-gets-the-cores-of-its-cost@8dc90c05b3bb` supersedes
`each-run-gets-the-cores-sluice-may-use-divided-by-the-bound`).

**Migration**: A run whose checks declare no cost is given the even
share, the allocation's cores divided by `[runs] max`, as before.
Declare a check's cost in the policy's `[costs]` to give its runs more
or fewer cores.

## ADDED Requirements

### Requirement: Each run is given the cores of its cost

Each run SHALL be given the cores of its cost, never fewer than one,
and its runner SHALL hand them to the tools it runs: the moon runner as
`--concurrency`, every runner as `SLUICE_JOBS` (71, 83;
`each-run-gets-the-cores-of-its-cost@8dc90c05b3bb`).

#### Scenario: Six cores each (S60)

- **WHEN** sluice may use eighteen cores, `max = 3`, and no check of a
  run declares a cost
- **THEN** the run is given six cores: `SLUICE_JOBS=6`, and under the
  moon runner, `moon exec` is given `--concurrency 6`

#### Scenario: A release build

- **WHEN** a run's largest declared cost is eight cores
- **THEN** the run is given eight cores: `SLUICE_JOBS=8` and
  `--concurrency 8`

#### Scenario: A max above the cores

- **WHEN** sluice may use sixteen cores, `max = 32`, and no check of a
  run declares a cost
- **THEN** the run is given one core

### Requirement: A cost larger than the allocation takes the whole allocation

A run whose cost is more cores, or more memory, than the part of the
host's allocation its kind may take SHALL count as all of that part's
cores, or all of its memory, so it starts once the host holds none of
that part, and SHALL be given that part's cores. A combination's run may
take the whole allocation; a session's or a preview's run the
allocation less the reserve, which is never a session's or a
preview's.

#### Scenario: A release build on a small host

- **WHEN** a host's allocation is eight cores and 16 GiB, and a run's
  cost is twelve cores and 12 GiB
- **THEN** the run counts as eight cores and 12 GiB, starts once no
  other run on the host holds a core, and is given eight cores

#### Scenario: An agent's check larger than the room beside the reserve

- **WHEN** a host's allocation is eight cores with `max = 2` and
  `reserved = 1`, and an agent runs `sluice exec` of checks costing six
  cores, or twelve
- **THEN** the run counts as four cores, starts once no other run on the
  host holds a core, and is given four cores, and a combination's run
  may start in the reserve beside it

### Requirement: No run passes the one room is owed to

Where the run that the turn, the share between repositories and the
order of waiting put first does not fit the room left, no run behind it
SHALL start in that room. It SHALL start once runs that end leave room
for its cost, and no run under test SHALL be stopped to make room.

#### Scenario: A release build waits first

- **WHEN** the allocation is twelve cores, runs holding six cores are
  under test, `main`'s combination costing eight cores waits first, and
  an agent's check costing one core asks for room
- **THEN** the agent's check waits, and once runs holding two more cores
  end, the combination's run starts before it

### Requirement: The memory sluice may use is what the host gives it, else what the keeper states

Where the host limits sluice's memory by its cgroup's limit, the memory
sluice may use SHALL be that limit. Where the host gives no such limit,
it SHALL be `[runs] memory` in the host's settings, a size such as
`"48G"`, and where they state none, all the host's memory.

#### Scenario: A Mac keeps memory for its agents

- **WHEN** a Mac has 64 GiB and its host's settings set `memory = "48G"`
- **THEN** the gate's allocation holds 48 GiB

#### Scenario: Nothing stated

- **WHEN** a Mac has 64 GiB and its host's settings state no `memory`
- **THEN** the gate's allocation holds 64 GiB

#### Scenario: A Linux host whose cgroup limits sluice

- **WHEN** sluice runs under a cgroup memory limit of 32 GiB on a host of
  128 GiB, and its host's settings state no `memory`
- **THEN** the gate's allocation holds 32 GiB

### Requirement: Stated memory sluice cannot honour is refused

sluice SHALL refuse to start, naming `[runs] memory` and why, when the
host's settings state memory that is not a size such as `"48G"`, none,
more than the host has, or any on a host that already limits sluice's
memory. The refusal SHALL name the host's memory, and in the last case
the limit the host gives sluice.

#### Scenario: More memory than the host has

- **WHEN** a Mac has 64 GiB and its host's settings set `memory = "96G"`
- **THEN** sluice refuses, saying `[runs] memory = "96G"` is more than
  the host's 64G

#### Scenario: Not a size

- **WHEN** the host's settings set `memory = "lots"`
- **THEN** sluice refuses, saying `[runs] memory` is not a size such as
  `"48G"`

#### Scenario: Stated memory on a host that already limits sluice

- **WHEN** sluice runs under a cgroup memory limit of 32 GiB and the
  host's settings set `memory = "16G"`
- **THEN** sluice refuses, saying the host already gives sluice 32G and
  that `memory` is for a host that gives none
