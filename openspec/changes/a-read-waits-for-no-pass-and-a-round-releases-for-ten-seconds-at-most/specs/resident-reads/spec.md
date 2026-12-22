# Spec Delta

## ADDED Requirements

### Requirement: A read holds each change before its ask and waits for no pass

`sluice host` SHALL answer a status, an overview, the home view, a forecast, an inbox and an outcomes read with every change that it made or was told of before the ask. The read SHALL wait for no round or pass of the queue, no settle and no call to a remote. (`a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`)

#### Scenario: Four reads during a long pass

- **WHEN** a submission under test is withdrawn, the pass that follows is held for 25 seconds by one checkout's release command, and `sluice status main`, `sluice overview`, `sluice submit main --check` and `sluice inbox` run during it
- **THEN** each answers before the release command ends, with no warning of when the repository was last read, and the status and the overview show the submission withdrawn
  (`reads_during_a_held_pass_hold_the_change_before_them` in `crates/sluice/tests/end_to_end/resident.rs`)

#### Scenario: A change after the ask

- **WHEN** a read waits for the state that one change wrote, and a command tells `sluice host` of another change
- **THEN** the read is answered once the first change's state is read, and waits for nothing of the second
  (`a_read_waits_for_no_change_after_its_ask` in `crates/sluice/src/host_process/tasks.rs`)

### Requirement: Each change has its own read of the state it wrote

`sluice host` SHALL read the state of a repository at once after each change that it made or was told of, beside the pass in flight. That read SHALL ask no remote and no forge. Changes that come during it SHALL make one more after it, however many they are. A read's ask SHALL start none. (`a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`, `one-read-in-flight@46e5af6765be`)

#### Scenario: A change during a pass

- **WHEN** a pass of a repository is in flight and does not end, and a command tells `sluice host` of a change
- **THEN** the state is read once while the pass is in flight, and a status that comes after the change is answered as current
  (`a_changes_state_is_read_beside_the_pass_in_flight` in `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: Five changes during a state read

- **WHEN** the read of one change's state is in flight, and five commands tell of changes before it ends
- **THEN** one more state read follows it, and no third
  (`changes_during_a_state_read_make_one_more` in `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: A branch with pull requests

- **WHEN** a change is told of in a repository whose `main` takes pull requests and is on a remote
- **THEN** the state read after it starts no fetch, no listing of the remote and no push, and calls the forge for nothing
  (`a_changes_state_read_asks_no_remote_and_no_forge` in `crates/sluice/src/host_process/index.rs`)

### Requirement: A change waits for the pass in flight while a read does not

A change SHALL wait for the pass in flight and for the changes asked before it. Until its answer, its client SHALL get a line every ten seconds that says where the change stands. A read that comes meanwhile SHALL wait for neither the pass nor that change. (`sluice-host-sends-a-line-every-ten-seconds-while-it-makes-a-change@82eea48f0777`)

#### Scenario: A submit and a status during a long pass

- **WHEN** a pass is held for 25 seconds, a submit asks while it is held, and a status asks after the submit
- **THEN** the submit's client gets a line that says it waits for the pass in flight, the status is answered before the submit is, and the submit is answered once the pass ends
  (`a_change_waits_with_lines_while_a_read_beside_it_is_answered` in `crates/sluice/tests/end_to_end/resident.rs`)

## MODIFIED Requirements

### Requirement: A read past its bound is answered from the last state

Where `sluice host` has not read a change's state within the read's bound, or that read failed, it SHALL answer from the state that it last kept. It SHALL say on standard error when it last read the repository. Where no `sluice host` answers, the read command SHALL start none, SHALL say that no sluice host runs, and SHALL exit 3. (`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A host process held in a slow reading

- **WHEN** the remote of `main` does not answer, so the reading of the repository does not end, and `sluice status main` runs
- **THEN** it is answered at once with `main`'s queue as `sluice host` holds it, and exits 0

#### Scenario: The host's own files are not read in time

- **WHEN** a command told of a change, and the read of its state does not end within the read's bound
- **THEN** a status prints `main`'s queue as `sluice host` last kept it, says when that was, and exits 0
  (`a_read_past_its_bound_answers_from_the_held_state` in `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: A state read that fails

- **WHEN** the read of a change's state fails
- **THEN** a status that waits for it is answered then, not at its bound, as not current, and the host's log names the repository and the failure
  (`a_failed_state_read_ends_the_reads_wait` in `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: No host process answers

- **WHEN** a process holds the socket of `sluice host`, answers `hello`, and closes the connection when `sluice status main` asks `status`
- **THEN** the status says that sluice's host process did not answer, reads no record, and exits 3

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

- **WHEN** a command told `sluice host` of a change, and a one-shot read asks before the read of the state that the change wrote ends
- **THEN** the read waits for that state read, within its bound, and is answered from it, and no reading begins for the read
  (`a_kept_reading_waits_for_a_changes_state_read` in `crates/sluice/src/host_process/tasks.rs`)
