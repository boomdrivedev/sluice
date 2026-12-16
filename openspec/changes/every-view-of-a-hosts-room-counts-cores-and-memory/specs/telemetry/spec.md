## RENAMED Requirements

- FROM: `### Requirement: A submission's times and a run's wait are sent in seconds`
- TO: `### Requirement: Times are sent in seconds and memory in bytes`

## MODIFIED Requirements

### Requirement: The host's room is measured

While its telemetry sends metrics, sluice's host process SHALL send
every three seconds, for each repository and branch with a run holding
room then or at its last sending, `sluice.host.running`, its runs, and
`sluice.host.cores.held` and `sluice.host.memory.held`, the cores and
memory they hold, each reading 0 once after its last run; and for each
run whose part it held, `sluice.run.waited_for_room`, the seconds from
the ask first refused to the hold, 0 where none was (71, 150, 154).

#### Scenario: A run's wait is timed by branch

- **WHEN** a combination of `main` is refused at 0 s and held at 20 s,
  one of `bolt/x` of the same repository is held at its first ask, and
  a session's run waits from 5 s and is held at 12 s
- **THEN** the room gives 20 s for `main`, 0 s for `bolt/x` and 7 s for
  the session's branch, once each
  (`a_run_s_wait_for_room_is_measured_by_branch` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: The room is sent by branch

- **WHEN** the room counts two runs for `main` holding eight cores and
  4 GiB of an allocation of twelve cores and 48 GiB, then none, and a
  wait of 20 s was drained
- **THEN** the first sending reports `sluice.host.running` 2,
  `sluice.host.cores.held` 8, `sluice.host.memory.held` 4 GiB in bytes,
  `sluice.host.cores.allocation` 12 and `sluice.host.memory.allocation`
  48 GiB in bytes for `main`, and `sluice.run.waited_for_room` 20; the
  second the runs, cores and memory held 0 for `main` beside the
  allocation; and the third nothing for it, each with the repository and
  the branch (`the_host_s_room_is_measured_by_branch` in
  `crates/sluice/src/host_process/mod.rs`)

### Requirement: Times are sent in seconds and memory in bytes

`sluice.submission.waited`, `sluice.submission.tested` and
`sluice.run.waited_for_room` SHALL be declared in seconds, the unit
`s`; `sluice.host.memory.held` and `sluice.host.memory.allocation` in
bytes, the unit `By`; and `sluice.submissions.ended`,
`sluice.host.running`, `sluice.host.cores.held` and
`sluice.host.cores.allocation` SHALL declare no unit (rule core.66).

#### Scenario: Each is declared as it measures

- **WHEN** sluice's meter is sent each of the nine as the core and the
  host process emit them
- **THEN** the three times are exported with the unit `s`, the two
  memories with `By`, and the others with none
  (`times_are_sent_in_seconds_and_memory_in_bytes` in
  `crates/sluice/src/telemetry.rs`)

## ADDED Requirements

### Requirement: A run's cores and memory are held for its branch

A run's part of the host's room SHALL be held for the branch it is for,
at the cores and memory it holds: a combination's for its branch, a
session's or a preview's for the branch its run is held to. The host's
registry of running checks SHALL name it beside the repository; an ask
or an entry that names none SHALL count toward the room under no branch.

#### Scenario: Runs are counted by branch

- **WHEN** a room holds two parts for `main` and one for `bolt/x` of one
  repository, each at four cores and 2 GiB, and its registry holds an
  entry naming no branch
- **THEN** it counts two runs, eight cores and 4 GiB for `main`, one run,
  four cores and 2 GiB for `bolt/x`, and all four runs against its
  allocation
  (`the_host_s_running_checks_are_counted_by_branch` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: The host's allocation is sent beside its room

With each branch's room it sends, sluice's host process SHALL send
`sluice.host.cores.allocation` and `sluice.host.memory.allocation`, the
gate's allocation of cores and memory, the same on each branch's row, so
a reader sets the cores and memory held, summed over branches, against
it. It SHALL send no `sluice.host.bound`.

#### Scenario: The allocation on each branch's row

- **WHEN** the room counts a run for `main` and a run for `bolt/x` of an
  allocation of twelve cores and 48 GiB
- **THEN** the sending reports `sluice.host.cores.allocation` 12 and
  `sluice.host.memory.allocation` 48 GiB in bytes for each of `main` and
  `bolt/x`, and no `sluice.host.bound`
  (`the_host_s_allocation_is_sent_on_each_branch_s_row` in
  `crates/sluice/src/host_process/mod.rs`)

## REMOVED Requirements

### Requirement: A run's room is held for its branch

**Reason**: It held a run's part of the bound in runs, and its scenario
"A hold names its branch" read an older sluice's hold with no branch. The
host process takes no hold, and refuses one an older sluice sends
(`a_hold_is_no_request` in `crates/sluice/src/host_process/protocol.rs`),
so sluice reads none.

**Migration**: None. See "A run's cores and memory are held for its
branch".
