## MODIFIED Requirements

### Requirement: A metric carries only its repository, branch and outcome

Each metric sluice sends SHALL carry `sluice.repository` and
`sluice.branch`, `sluice.outcome` where it has one, and no other
attribute, so none names a run's trace, span, revision or place, a
submission, a submitter or a task (record 0014 as amended 2026-11-18;
rule core.66). The host's allocation SHALL carry none: it is the
host's, which its resource's `host.name` names.

#### Scenario: A round's metrics carry nothing of a run

- **WHEN** a submission is tested, passes and lands; one is blamed; one
  is replayed; one conflicts; and a landing is refused
- **THEN** every metric each reports names `sluice.repository` and
  `sluice.branch`, and carries no field but those and `sluice.outcome`
  (`a_landing_reports_its_round_verdict_and_landing`,
  `a_failure_reports_its_culprit`, `a_replay_is_counted`,
  `a_conflict_is_counted` and `a_refused_landing_is_counted` in
  `crates/sluice/tests/telemetry.rs`)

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
  4 GiB, then none, and a wait of 20 s was drained
- **THEN** the first sending reports `sluice.host.running` 2,
  `sluice.host.cores.held` 8 and `sluice.host.memory.held` 4 GiB in
  bytes for `main`, and `sluice.run.waited_for_room` 20; the second the
  runs, cores and memory held 0 for `main`; and the third nothing for
  it, each with the repository and the branch, and none of them the
  allocation (`the_host_s_room_is_measured_by_branch` in
  `crates/sluice/src/host_process/mod.rs`)

## ADDED Requirements

### Requirement: The host's allocation is sent once for the host

Each time it measures the room, sluice's host process SHALL send
`sluice.host.cores.allocation` and `sluice.host.memory.allocation`, the
gate's allocation of cores and memory, once, with no repository and no
branch, whether or not a run holds room, and neither on a branch's row,
so a reader sums the cores and memory held over branches against one
allocation. It SHALL send no `sluice.host.bound`.

#### Scenario: The allocation once for the host

- **WHEN** the room counts a run for `main` and a run for `bolt/x` of an
  allocation of twelve cores and 48 GiB
- **THEN** the sending reports `sluice.host.cores.allocation` 12 and
  `sluice.host.memory.allocation` 48 GiB in bytes once each, with no
  repository and no branch, neither on `main`'s row nor on `bolt/x`'s,
  and no `sluice.host.bound`
  (`the_host_s_allocation_is_sent_once_for_the_host` in
  `crates/sluice/src/host_process/mod.rs`)

#### Scenario: An idle host's allocation

- **WHEN** the room counts no run, and counted none at its last sending
- **THEN** the sending reports the allocation once, and no branch's row
  (`an_idle_host_s_allocation_is_sent` in
  `crates/sluice/src/host_process/mod.rs`)

## REMOVED Requirements

### Requirement: The host's allocation is sent beside its room

**Reason**: It sent the allocation on each branch's row, so a reader that
sums a metric over its rows counted one host's allocation once for each
branch. boomdrive-design's ruling on batch 263, under
`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`,
has the allocation reported once for each host.

**Migration**: See "The host's allocation is sent once for the host". A
reader takes the allocation by the resource's `host.name`, not by
repository or branch.
