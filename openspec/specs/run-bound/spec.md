# run-bound Specification

## Purpose
Holds a host to the one bound its keeper sets on checks running at once,
shared by every sluice on the host whatever repository or branch it
serves, and gives each run its share of the host's cores (71, 83, S60).

## Requirements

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

### Requirement: A run holds its room from the count that chose it to its start

A round SHALL hold the room for each run it decides to start before it
writes that decision, and keep it through its landings, releases and
outcomes until the run starts, so no other run takes it between (71;
rule core.49). A start that fails, a refused write of the decision and a
round that stops SHALL give the room back at once. No run SHALL be
marked starting with no room held, save under a pool's job's claim, and
one so marked, a stopped round's, SHALL be opened again by the next
round.

#### Scenario: An agent's check asks between the count and the start (S75)

- **WHEN** the bound is one, a round decides to start a combination's run
  and then lands an earlier submission before starting it, and `sluice
  exec main` asks for room during that landing
- **THEN** the combination's run starts, its checkout is made, and the
  agent's check waits until that run ends

#### Scenario: A start that fails

- **WHEN** a round holds room for a combination's run and making its
  checkout fails
- **THEN** the room is free again at once, and a waiting agent's check
  starts at its next ask

#### Scenario: Two rounds race for one free run

- **WHEN** the bound is 3, two runs are running, and rounds in two
  repositories each decide at once to start one run
- **THEN** exactly one of the two runs starts, and the other combination
  waits and is started by a later round once the host has room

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

### Requirement: Stated cores sluice cannot honour are refused

sluice SHALL refuse to start, naming `[runs] cores` and why, when the
host's settings state fewer than one core, more cores than the host
has, or any cores on a host that already limits sluice by its affinity
or quota, whose limit is what sluice may use (71). The refusal SHALL
name the host's count of cores, and in the last case the cores the host
gives sluice.

#### Scenario: More cores than the host has

- **WHEN** a Mac has eighteen cores and its host's settings set
  `cores = 24`
- **THEN** sluice refuses, saying `[runs] cores = 24` is more than the
  host's eighteen cores

#### Scenario: No cores

- **WHEN** the host's settings set `cores = 0`
- **THEN** sluice refuses, saying `[runs] cores` must be at least 1

#### Scenario: Stated cores on a host that already limits sluice

- **WHEN** sluice runs under a quota of six cores on a host of sixteen
  and the host's settings set `cores = 4`
- **THEN** sluice refuses, saying the host already gives sluice six of
  its sixteen cores and that `cores` is for a host that gives none

### Requirement: A start refused at the bound starts no further run that round

A start the check seam refuses at the bound SHALL start no further run
that round: each run decided behind it SHALL be opened again, its room
given back, with no place made (71; rule core.49).

#### Scenario: A start refused at the bound

- **WHEN** the bound is two, a round decides two combinations' runs, and
  the check seam refuses the first start at the bound
- **THEN** neither run starts, the second is open again with no place
  made, and the next round starts both

### Requirement: A pool's job holds the room for the run its claim holds

A run a round marks starting under the claim it gives a pool's job SHALL
hold no room of that round's host. The job's own round SHALL hold the
run's room as it starts it, and SHALL open the run again where its host
has none (88, S19; rule core.49).

#### Scenario: A pool's job starts the run its claim holds (S19)

- **WHEN** a lead marks a run starting under the claim it gives a pool's
  job, and the job's round runs
- **THEN** the job's round holds the run's room and starts it, and the
  run is not opened again as a stopped round's

### Requirement: A combination's run starts first, taking turns with sessions' runs

Where a combination's run and a run a session or a preview asks for wait
for room at once, the combination's SHALL start first. Once a
combination's run has started in room a waiting session's or preview's
run could have taken, the next such room SHALL go to that waiting run,
and the turn SHALL then be the combinations' again. A run that goes last
SHALL take no turn from either
(`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@42f2dbfed30a`).

#### Scenario: Turns on a bound of two (S75)

- **WHEN** the allocation holds two runs of the even share (`max = 2`)
  with none reserved and no cost declared, two agents' checks hold both,
  a third agent's check waits, and a combination falls due on `main`
- **THEN** when the first agent's run ends the combination's run starts
  and the third agent's check still waits, and when the second agent's
  run ends the third agent's check starts, though `main`'s next
  combination waits

### Requirement: The reserve is a floor for combinations' runs

The room the host's config keeps for combinations, `[runs] reserved`
even shares of cores, SHALL be a floor for their runs, never the last
free cores: while combinations' runs hold less than it, the part they
don't hold SHALL never be a session's or a preview's, and once they hold
it or more, the room that frees SHALL go by the turn (150).

#### Scenario: The reserve

- **WHEN** the allocation is eight cores with `max = 2` and `reserved =
  1`, no cost declared, one agent's check runs, and no combination waits
- **THEN** a second agent's check waits, and the four free cores are
  left for a combination

#### Scenario: A combination's run holds the reserve

- **WHEN** the allocation is eight cores with `max = 2` and `reserved =
  1`, no cost declared, a combination's run holds four cores, the
  branch's next combination can't start while its window is full, and
  seven agents' checks wait
- **THEN** once a pass of the repository ends without asking room for a
  combination, the first agent's check starts in the four free cores and
  the other six wait
  (`a_combination_that_cannot_start_keeps_no_room_from_the_sessions` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: The shares beside the reserve take turns

- **WHEN** the allocation is eight cores with `max = 2` and `reserved =
  1`, no cost declared, two combinations' runs hold all eight, a third
  combination waits, and seven agents' checks wait
- **THEN** when the first run ends the waiting combination's run starts,
  and when the second ends the first agent's check starts, though the
  next combination waits
  (`beside_the_reserve_combinations_and_agents_take_turns` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Combinations' runs hold less than the reserve

- **WHEN** the allocation is eight cores with `max = 2` and `reserved =
  1`, a combination's run of `#check-static` costing one core runs, and
  agents' checks costing one core each ask for room
- **THEN** four of them start, a fifth waits, and a combination's run
  costing three cores starts in the three cores left
  (`the_reserve_the_combinations_do_not_hold_is_never_a_sessions` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: Worktrees take turns in the line of sessions' and previews' runs

The runs that sessions and previews ask for SHALL wait in one line on each
host, whatever repository or branch they are for, and the first in the
line SHALL start first. A run SHALL join the end of the line when it first
waits. After a run starts, the other waiting runs of its worktree SHALL go
to the end of the line and keep their order
(`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@42f2dbfed30a`).

#### Scenario: Two agents wait

- **WHEN** the bound is one and held, and an agent's `sluice exec` in
  repository A starts waiting, and then one in repository B
- **THEN** when the run ends, A's check starts and B's goes on waiting

#### Scenario: Six runs of one worktree and one each of two others

- **WHEN** the bound is one and held, and six runs of worktree A wait,
  then one of worktree B, then one of worktree C
- **THEN** as each run ends, the runs start in the order A's first, B's,
  C's, then A's other five in the order they came to wait
  (`worktrees_take_turns_in_the_line` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Two runs end at once

- **WHEN** the allocation holds two runs of the even share, both are free,
  and two runs of worktree A wait before one of worktree B
- **THEN** A's first run and B's run start, and A's second waits, though
  it asks for room before B's
  (`the_line_gives_two_free_runs_to_two_worktrees` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: A worktree that comes to wait after another's turn

- **WHEN** two runs of worktree A wait, A's first starts, and then a run
  of worktree B comes to wait
- **THEN** A's second run starts before B's
  (`the_line_puts_a_later_worktree_behind` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: One worktree waits alone

- **WHEN** three runs of one worktree wait and no other worktree's does
- **THEN** they start one after the other, in the order they came to wait
  (`the_line_keeps_one_worktrees_order` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: A run waits only while it is asked for

A combination's run SHALL count as waiting, by no clock, until it starts,
until a pass of its repository ends without asking room for its branch, or
until its repository's task ends; a step of one branch SHALL end no wait. A
session's or a preview's SHALL count only while the command that asked for
it waits, and SHALL stop counting once that command ends, however it ends
(150; rule core.49;
`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@42f2dbfed30a`).

#### Scenario: An agent's check stopped while it waits

- **WHEN** an agent's `sluice exec` waiting for room is stopped with
  Ctrl-C, and the bound then has a free run
- **THEN** the next agent's check that waits starts in it, and the stopped
  one is counted nowhere

#### Scenario: A queue whose rounds ask no more

- **WHEN** a combination's run waited for room and a pass of its repository
  ends without asking for it
- **THEN** an agent's check that asks for room starts in the next free
  run
  (`a_combinations_wait_ends_with_the_pass_that_does_not_ask` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: A long pass loses the room kept for it, never its place

A combination's wait SHALL keep the moment it began through every pass that
asks again. A pass or a step of a repository that has run for five minutes
SHALL keep no room from another repository, a session or a preview, and the
waits of its branches SHALL keep their moments
(`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@42f2dbfed30a`).

#### Scenario: A pass that has run for five minutes

- **WHEN** a part is free and owed to repository A, whose pass has run for
  five minutes, and repository B's combination waits behind it
- **THEN** B's combination's run starts in the part, and A's, whose wait
  keeps its moment, comes first again at its next ask
  (`a_pass_of_five_minutes_keeps_no_part` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: A check waiting for room says why

A `sluice exec` or `sluice preview` waiting for room SHALL say once why
it waits: `waiting: the host is full`, `waiting: a combination's run
starts first` while the room is owed to a waiting combination, or
`waiting: the host is drained; sluice undrain opens it` while the host is
drained.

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

#### Scenario: A drained host

- **WHEN** a host with free room is drained, and an agent runs `sluice
  exec main`
- **THEN** it prints `waiting: the host is drained; sluice undrain opens
  it` once, and starts once the host is opened

### Requirement: A freed part goes to the repository with the fewest runs under test

A part of the bound that frees SHALL go to a repository with a
combination's run ready that has the fewest runs under test on the host,
its runs holding a part of any kind, and among equals to the one whose
ready run has waited longest. A run that goes last SHALL come after these.
Within a branch its own order of runs SHALL stand. No run under test SHALL
be stopped to make room
(`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).

#### Scenario: One waiting beside a busy repository

- **WHEN** the bound is three, repository A has three runs under test
  and four combinations ready, and repository B has one combination ready
  and none under test
- **THEN** when one of A's runs ends, B's combination's run starts in its
  part, and A's next waits
  (`a_freed_part_goes_to_the_repository_with_the_fewest_under_test` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Equals, the longest waiting first

- **WHEN** the bound is two and held, repositories A and B each have one
  run under test, and B's combination came to wait before A's
- **THEN** the next part that frees starts B's combination's run
  (`among_equals_the_longest_waiting_goes_first` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: A repository whose pass takes longer than the others'

- **WHEN** the bound is held, repositories A and B each have as many runs
  under test, A's passes ask for its combination at 0 s and at 40 s, B's
  at 20 s, 35 s and 50 s, and a part frees at 45 s
- **THEN** A's combination's run starts in it, and B's waits
  (`a_repository_whose_pass_is_long_keeps_its_place_in_the_line` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Nothing is stopped

- **WHEN** repository A holds every run of the bound and repository B's
  combination comes to wait
- **THEN** each of A's runs goes on to its end, and B's starts in the
  first part that frees
  (`nothing_under_test_is_stopped_for_the_share` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: Among a repository's branches the longest waiting goes first

A part that goes to a repository SHALL go to the branch of it whose ready
run has waited longest, whichever branch its pass asks for first, and to a
run that goes last only after those that do not
(`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).

#### Scenario: Two branches of one repository

- **WHEN** `bolt/a` and `main` of one repository each have a combination
  waiting, `main`'s for longer, a part frees, and the repository's pass
  asks for `bolt/a` first
- **THEN** `main`'s combination's run starts in it, and `bolt/a`'s waits
  (`among_a_repositorys_branches_the_longest_waiting_goes_first` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: The repository a freed part is owed to takes it at once

When a part of the bound frees, the host process SHALL have the
repository it is owed to pass at once, so the part goes to that
repository rather than to whichever asks first (71; record 0123).

#### Scenario: A busy repository asks first

- **WHEN** repository A's run ends while A's task is mid-pass and asks
  for a part at once, and repository B, with none under test, has a
  combination waiting
- **THEN** A is refused, B's task passes, and B's combination's run takes
  the part
  (`a_freed_part_wakes_the_repository_it_is_owed_to` in
  `crates/sluice/src/host_process/tasks.rs`)

### Requirement: A pool's runs are outside the bound

A run launched on a pool SHALL hold no part of the host's bound and
SHALL count in no repository's runs under test, so a repository on a
pool neither takes a part nor waits for one (record 0119; record 0123).

#### Scenario: A repository on a pool

- **WHEN** the bound is one and held by repository A's run, and
  repository B's policy launches its combination's run on a pool
- **THEN** B's run is launched with no part held, and A's next
  combination still waits only for A's run to end
  (`a_pools_launch_holds_no_part` in
  `crates/sluice-conformance/tests/conformance/peers.rs`)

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

### Requirement: A run's nix builds take its cores

Every runner SHALL hand a run's cores to the nix builds the run asks the
nix daemon for, one build at a time with all the run's cores: nix as
`NIX_CONFIG` holding `cores` and `max-jobs = 1`, which the daemon takes
from a client it trusts or not, and devenv, which sets both over
`NIX_CONFIG`, as `DEVENV_CORES`, at most 255, and `DEVENV_MAX_JOBS=1`
(`each-run-gets-the-cores-of-its-cost`).

#### Scenario: Four cores, and eight for a release build

- **WHEN** a run is given four cores, or eight for a release build
- **THEN** its environment holds `NIX_CONFIG` of `cores = 4` and
  `max-jobs = 1`, `DEVENV_CORES=4` and `DEVENV_MAX_JOBS=1`, or the same
  with eight (`a_run_is_given_the_cores_of_its_cost` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: More cores than devenv reads

- **WHEN** a run is given 300 cores
- **THEN** `NIX_CONFIG` holds `cores = 300` and `DEVENV_CORES` is 255
  (`devenv_is_given_no_more_cores_than_it_reads`)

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
- **THEN** the run counts as four cores, starts once no other session's
  or preview's run holds a core and combinations' runs hold no more than
  the reserve, and is given four cores, and a combination's run may
  start in the reserve beside it

### Requirement: No run passes the one room is owed to

Where the run that the turn, the share between repositories and the line
of sessions' and previews' runs put first does not fit the room left, no
run behind it SHALL start in that room. It SHALL start once runs that end
leave room for its cost, and no run under test SHALL be stopped to make
room.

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

### Requirement: A run counts for the worktree whose folder it is asked from

A run that `sluice exec` asks for in any folder of a worktree SHALL count
in the host's line as a run of that worktree. Each preview SHALL count as
a worktree of its own.

#### Scenario: Two folders of one worktree

- **WHEN** the bound is one and held, a `sluice exec` in folder `app` of
  worktree A waits, then one in folder `lib` of A, then one in worktree B
- **THEN** the run asked from `app` starts first, B's second and the run
  asked from `lib` third
  (`execs_of_two_folders_of_a_worktree_count_as_one` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: Two previews of one repository

- **WHEN** the bound is one and held, two runs of worktree A wait, then
  the commands of two previews of A's repository
- **THEN** A's first run starts, then each preview's, then A's second
  (`the_line_gives_each_preview_a_turn` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: A run whose start is refused keeps its place in the line

Where the host gives a session's or a preview's run its room and then
refuses its start at the bound, the run SHALL wait again in the place it
had in the line, before each run that stood behind it. Once its command
ends, the run SHALL stand in the line no longer.

#### Scenario: A start refused at the bound

- **WHEN** a run of worktree A stands first in the line, another of A and
  one of worktree B stand behind it, and the host refuses the start of
  A's first run
- **THEN** A's first run starts next, before B's, and A's other run after
  B's
  (`a_refused_start_keeps_its_place_in_the_line` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Its command stopped after the refusal

- **WHEN** the host refuses the start of a run, and its `sluice exec` is
  stopped with Ctrl-C before it asks again
- **THEN** the next run in the line starts, and the stopped one is counted
  nowhere
  (`a_refused_start_whose_command_ends_leaves_the_line` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: The turns of worktrees change no combination's order

The turns that worktrees take SHALL change neither when a combination's
run starts beside sessions' runs nor the order of a branch's combinations
(`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).

#### Scenario: Combinations wait beside two worktrees

- **WHEN** the bound is one and held, a repository always has a
  combination waiting, and two runs of worktree A wait before one of
  worktree B
- **THEN** as each run ends, a combination's run starts, then A's first, a
  combination's, then B's, a combination's, then A's second
  (`combinations_take_turns_with_the_line_as_before` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: A take that nobody waits for goes last

A run that holds only takes that sluice made, on a branch whose queue
holds nothing else, SHALL go last on the whole host. It SHALL start only in
room that no other combination, session or preview that waits, of any
repository, could start in. Among such runs the repository with the fewest
runs under test SHALL come first, then the longest wait
(`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).

#### Scenario: A landing on main waits beside older branches' takes

- **WHEN** the bound is one and held, takes of `main` into `bolt/a` and
  `bolt/b` wait, and then `main`'s combination of another repository, with
  more runs under test, comes to wait
- **THEN** the part that frees starts `main`'s combination
  (`a_take_nobody_waits_for_goes_last` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: An agent's check waits

- **WHEN** such a take waits first, then an agent's `sluice exec`, and a
  part frees that either could start in
- **THEN** the agent's check starts, and the take waits
  (`a_waiting_check_starts_before_a_take_that_goes_last` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Two branches of one repository wait before a take

- **WHEN** two parts are free, two branches of repository A each have a
  submission's combination waiting, and a take of repository B asks first
- **THEN** both of A's start, and the take waits
  (`a_take_leaves_room_for_each_branch_that_waits` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Only sessions wait and the reserve is free

- **WHEN** the reserve is free, agents' checks hold the rest and more of
  them wait, and such a take asks for room
- **THEN** the take starts in the reserve, and the next room that the
  agents may take is theirs as before
  (`a_take_that_goes_last_starts_in_the_reserve` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Room to spare

- **WHEN** nothing else waits and the host has room
- **THEN** the take starts at once
  (`a_take_starts_at_once_with_room_to_spare` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: Work that waits on the branch gives its take a turn

Where a submission that is no take of sluice's own is in the branch's
queue, a run that holds the take SHALL take its turn as any combination's
does, against sessions' runs too. It SHALL keep the moment at which it came
to wait. A take that a person or an agent asked for SHALL be such a
submission.

#### Scenario: A submission joins the branch

- **WHEN** a take of `main` into `bolt/x` waits last, and work is then
  submitted to `bolt/x`
- **THEN** at the next round of `bolt/x` the take's run waits for its
  ordinary turn, from the moment at which it first waited
  (`a_take_keeps_its_moment_as_it_gets_its_turn` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: A caller's take

- **WHEN** `sluice submit bolt/x --head main` runs, and nothing else is in
  `bolt/x`'s queue
- **THEN** its run takes its turn as any combination's does
  (`only_a_take_that_sluice_made_goes_last` in
  `crates/sluice-core/src/takes.rs`)

### Requirement: A take past its hour gets each second part

Once a take that goes last has waited for over an hour, each second part
that frees SHALL go to such a take, whoever has the next turn, and the
part between SHALL go to another run that waits. Among such takes the one
that waited longest SHALL come first. The turn between combinations and
sessions SHALL stay as it was.

#### Scenario: A busy host

- **WHEN** the bound is one, a take has waited for over an hour, and
  combinations and agents' checks wait all the time
- **THEN** the parts go to a combination, the take, an agent's check and a
  combination, in that order
  (`a_take_past_its_hour_gets_each_second_part` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Two takes past their hour

- **WHEN** two takes have waited for over an hour, the one into `bolt/b`
  for longer, and other runs wait
- **THEN** `bolt/b`'s take gets its part first, another run the next one,
  and then the other take
  (`of_two_takes_past_their_hour_the_longest_waiting_goes_first` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: The hour counts from the first landing that the branch lacks

The hour of a take SHALL count from the first landing on the base after
the last take of that branch that ran. A newer landing SHALL never start
it again. A take that ran and failed SHALL, for the takes after it. sluice
SHALL read it from the branches' records, so a restart of sluice's host
process SHALL not change it.

#### Scenario: Landings one after the other

- **WHEN** a take of `main` ran on `bolt/x`, and `main` then lands at
  12:00, 12:30 and 12:50, each replacing the take that waits
- **THEN** the take that waits is past its hour at 13:00
  (`a_newer_landing_never_starts_the_hour_again` in
  `crates/sluice-core/src/takes.rs`)

#### Scenario: A take that fails

- **WHEN** a take of the landing at 12:00 runs at 12:40 and is blamed, and
  `main` lands again at 12:45
- **THEN** the hour of the new take counts from 12:45
  (`a_take_that_ran_and_failed_starts_the_hour_again` in
  `crates/sluice-core/src/takes.rs`)

### Requirement: The order is measured over a recorded day

The tests SHALL replay a recorded day's runs of six repositories through
the order with takes as ordinary combinations and through the order with
takes last, and SHALL print the waiting times of each for `main`, other
submissions and takes.

#### Scenario: The recorded day

- **WHEN** the day is replayed with one run at once and with two
- **THEN** `main`'s mean and longest wait with takes last are no longer
  than with takes as ordinary combinations, and each run starts
  (`a_recorded_day_waits_less_for_main_with_takes_last` in
  `crates/sluice/src/host_process/room.rs`)
