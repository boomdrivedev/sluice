# resident-workers Specification

## Purpose
Each worker of sluice is a child of `sluice host`, in a process group of its own, and ends when its owner ends. A hand-over passes the runs on, and a stop ends them.

## Requirements

### Requirement: Each worker is a child of sluice host in a process group of its own

Each process that `sluice host` starts to do its work SHALL be a worker. A worker SHALL be a child of `sluice host` and SHALL start in a process group of its own. A combination's checks SHALL be a worker. A release command, a git command, an equip step and a credential command that it starts SHALL each be a worker too. `sluice host` SHALL record each worker's process group in the host's state before the worker does its work. (`workers-end-with-their-owner@292e869158d6`)

#### Scenario: A combination's checks

- **WHEN** `sluice host` runs a combination's checks
- **THEN** the checks' parent chain reaches `sluice host`, their process group is not the group of `sluice host`, and the host's state names that group

### Requirement: A worker ends when sluice host ends

When `sluice host` ends for a reason other than a hand-over, it SHALL end each worker's process group, the stop's grace given first.

Before: a run continued after the host process that started it ended. Now: a run ends with the host process that owns it, unless a hand-over passes it on. (`sluices-runs-end-with-its-host-process@e814b716f3b1`, `workers-end-with-their-owner@292e869158d6`, `nothing-detached@f807c7f5fcea`)

#### Scenario: Stopped while a combination is under test

- **WHEN** `sluice host` runs a combination's checks and receives `SIGTERM`
- **THEN** when it has exited no process of the checks runs

### Requirement: A run that ended with its owner has no outcome

A run that ended because its owner ended SHALL have no outcome. It SHALL blame no one, and its combination SHALL be open again for the next host process. It SHALL count toward the runs in a row as a run whose claim lapsed does. (`sluices-runs-end-with-its-host-process@e814b716f3b1`)

#### Scenario: The run after a stop

- **WHEN** `sluice host` was stopped while a combination's checks ran, and the next host process starts
- **THEN** the run has no outcome, no submission is blamed, and the next host process tests the combination again

### Requirement: The next host process ends what a killed host process left

A `sluice host` that starts SHALL read the process groups that the host's state names. It SHALL end each group that still runs and that no live host process owns, before it claims a run or starts a worker. Each run of those groups SHALL have no outcome. (`workers-end-with-their-owner@292e869158d6`, `nothing-detached@f807c7f5fcea`)

#### Scenario: Killed with SIGKILL

- **WHEN** `sluice host` runs a combination's checks and receives `SIGKILL`, and a command then starts the next `sluice host`
- **THEN** the next host process ended the checks' group before it started a worker, and the run has no outcome

### Requirement: A hand-over passes the runs to the next host process in place

A host process that hands over SHALL start the next host process in its own place, with the same pid. Each worker SHALL continue to run as a child of that pid, and the next host process SHALL own it.

Before: a host process that was no daemon started a detached successor and ended, and its runs continued with no owner. Now: each host process starts its successor in place. (`sluices-runs-end-with-its-host-process@e814b716f3b1`, `workers-end-with-their-owner@292e869158d6`)

#### Scenario: An upgrade while a combination is under test

- **WHEN** a host process of one version runs a combination's checks, and a command of a newer version asks it to hand over
- **THEN** a host process of the newer version answers with the same pid, and the checks continue as its children
- **AND** their result lands the combination with no check run again

#### Scenario: A stop after a hand-over

- **WHEN** a host process took a run in a hand-over, and it then receives `SIGTERM`
- **THEN** the run's process group has ended when the host process exits

### Requirement: A hand-over leaves no run that is still starting

A host process that hands over SHALL first wait until no run's supervisor is still starting, inside the one time that it gives its rounds, requests and execs to finish. It SHALL end a supervisor that has not taken its run by then. That run SHALL give its room back and have no result. (`the-hosts-bound-is-one-count-that-sluice-host-keeps@4502b07d8c28`)

#### Scenario: A supervisor takes its run in time

- **WHEN** a command asks a host process to hand over while the supervisor of a combination's run is starting, and the supervisor takes the run in time
- **THEN** the run continues, and the next host process counts it

#### Scenario: A supervisor does not take its run in time

- **WHEN** the supervisor of a combination's run has not taken the run at the end of the hand-over's time
- **THEN** the supervisor is ended, the run's room is free, and the next host process starts the combination's checks again

### Requirement: A hand-over passes a session's exec on

A host process that hands over while it runs a `sluice exec` SHALL pass it to the next host process from where it had got. Its command SHALL continue, its client SHALL read the rest of the command's output and its exit on the connection it opened, and its run SHALL count toward the next host process's bound. The client SHALL not run the exec again, and the hand-over SHALL wait for no run to end. (`sluices-runs-end-with-its-host-process@8c04415934c9`)

#### Scenario: An upgrade while a session's command runs

- **WHEN** a host process runs `sluice exec main -- <command>` for a session's worktree, and a command of a newer version asks it to hand over while the command runs
- **THEN** a host process of the newer version answers with the same pid, the command continues as its child, and the room counts its run
- **AND** the session's `sluice exec` prints the command's output from before and after the hand-over, exits with the command's exit code, and says nothing of the host process ending (`a_hand_over_passes_a_running_exec_on` in `crates/sluice/tests/end_to_end/resident.rs`)
