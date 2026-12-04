# Spec Delta

## MODIFIED Requirements

### Requirement: A read past its bound is answered from the last state

Where `sluice host` has no current reading within the read's bound, it SHALL answer from the state that it last kept. It SHALL say on standard error when it last read the repository. Where no `sluice host` answers, the read command SHALL start none, SHALL say that no sluice host runs, and SHALL exit 3.

Before: the command read the records itself. Now: `sluice host` answers, or the command exits 3. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A host process held in a slow reading

- **WHEN** the remote of `main` does not answer, so the reading of the repository does not end, and `sluice status main` runs
- **THEN** after the read's bound it prints `main`'s queue as `sluice host` last kept it, says when that was, and exits 0

#### Scenario: No host process answers

- **WHEN** a process holds the socket of `sluice host`, answers `hello`, and closes the connection when `sluice status main` asks `status`
- **THEN** the status says that sluice's host process did not answer, reads no record, and exits 3

## ADDED Requirements

### Requirement: sluice host changes nothing for a read

For a read, `sluice host` SHALL install and put back no hook, SHALL note no repository in its index, SHALL make no task of a repository, SHALL make no reading due, SHALL take no pass and SHALL call for no ask of a remote. It SHALL write no record and no ref for a read, but the hand-over that `sluice inbox` records. A command that changes something SHALL keep what it does. (`a-read-of-sluice-changes-nothing`, `the-round-pushes-an-outcome-at-most-once@a0cf3c266a25`)

#### Scenario: A read beside a hook of another sluice

- **WHEN** `sluice host` runs, the repository's hooks folder holds sluice's hook naming a sluice at another path, and `sluice status main`, `sluice overview --json` and `sluice submit main --check` run
- **THEN** the hook names the other sluice as before, the repository's refs are as they were, and the host's index holds what it held
  (`a_read_beside_a_host_changes_nothing` in `crates/sluice/tests/end_to_end/commands.rs`)

#### Scenario: A read takes no hook's part

- **WHEN** `sluice host` answers a status, an overview, the home view, a forecast, an inbox, `sluice submit --status` or a subscription's watch folder
- **THEN** it writes no hook for it, while a submit, a wait and a step install the hook and every other change puts it back
  (`what_each_request_does_with_the_hook` in `crates/sluice/src/host_process/protection.rs`)

#### Scenario: A read makes no reading of its own

- **WHEN** `sluice host` holds a repository whose last reading began after the last command's change, and a one-shot read asks for it
- **THEN** the read is answered from that reading at once, and no reading begins for it
- **AND** where the host holds no task of the repository, the read makes none
  (`a_kept_reading_makes_no_reading_and_no_task` in `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: A read after a change

- **WHEN** a command told `sluice host` of a change, and a one-shot read asks before the reading that the change started ends
- **THEN** the read waits for that reading, within its bound, and is answered from it
  (`a_kept_reading_waits_for_a_changes_reading` in `crates/sluice/src/host_process/tasks.rs`)
