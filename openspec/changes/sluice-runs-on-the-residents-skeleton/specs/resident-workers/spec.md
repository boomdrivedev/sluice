## ADDED Requirements

### Requirement: A worker that sluice host drops ends with its whole group

Where `sluice host` drops a worker that runs, it SHALL end the worker's whole process group at once, each process that the worker started in its group among them. Where the task that owns a worker drops with no stop, the worker's whole group SHALL end too. (`workers-end-with-their-owner@292e869158d6`, `nothing-detached@f807c7f5fcea`)

Before: a dropped worker ended its leader alone, and the rest of its group ran on. Now: its whole group ends.

#### Scenario: A dropped worker with a process of its own

- **WHEN** `sluice host` drops a worker `sh` that runs, and `sh` started `sleep` in its group
- **THEN** `sh` and `sleep` both end, and the host's state no longer names the group

### Requirement: What is left of a worker's group ends with its leader

Where a worker's leader ends by itself, each process that is left in the worker's group SHALL be killed at once, before the worker's exit is read. The host's state SHALL then no longer name the group. This holds for a combination's checks and their watch too. (`workers-end-with-their-owner@292e869158d6`, `nothing-detached@f807c7f5fcea`)

Before: what was left of a group had the worker's grace to end. Now: it is killed at once.

#### Scenario: A release command that leaves a process

- **WHEN** a checkout's release command starts `sleep 600` in the background and exits 0
- **THEN** the release ends with exit 0, `sleep` is killed, and the host's state no longer names the group

#### Scenario: A check that leaves a process

- **WHEN** a combination's check starts `sleep 600` in the background and exits 0
- **THEN** the result passes, and no `sleep` of the check runs once the result is written
