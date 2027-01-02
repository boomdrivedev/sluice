# preview-release Specification

## Purpose
Ends a preview when its caller says the person is done with it, lists
the host's previews so a caller can find what it forgot, and ends on
sluice's own only the previews nobody can use.

## Requirements

### Requirement: Release at the caller's asking

`sluice release <preview>` SHALL end everything started in the preview;
then run the release command of the previewed revision's policy in the
checkout under the host's executor, with the preview's environment, names
and ports; remove the checkout; and let its ports and names go (101, 34).
Releasing a preview that does not exist SHALL exit 0 saying there is
nothing to release.

#### Scenario: The next landing replaces a preview

- **WHEN** a caller asks for R2's preview and then releases R1's
- **THEN** R1's release command removes its containers and routes, its
  checkout is gone, and its ports and names are free for another
  checkout (S31)

#### Scenario: Release twice

- **WHEN** a caller releases a preview that was already released
- **THEN** sluice says there is nothing to release and exits 0

### Requirement: What a preview started ends before its release command

Whoever started a preview and however long ago, and whichever way it is
let go, sluice SHALL itself, outside the sandbox, end what the preview's
command left running before anything else of its release: it SHALL ask each
process to end, give it a bounded time, then kill it. One found only after
that time SHALL be asked first too
(`a-release-ends-everything-started-in-its-place@982f76710ebc`).

#### Scenario: A server in a session of its own

- **WHEN** a preview's command ends well and leaves a server in a session
  of its own, and the preview is released
- **THEN** the server ran until the release and has ended after it
  (`a_previews_release_ends_a_server_in_a_session_of_its_own` in
  `crates/sluice/tests/end_to_end/processes.rs`)

#### Scenario: A release command that signals the server

- **WHEN** the release command of such a preview runs
  `kill "$(cat server.pid)" || true` in a sandbox of its own
- **THEN** the server had ended before the command ran, and the release
  passes
  (`a_previews_server_is_ended_before_a_release_command_that_may_not_signal_it`)

#### Scenario: A process that starts late

- **WHEN** a process of the preview starts once the bounded time is over
- **THEN** it is asked to end, and killed only where it still runs at the
  next look (`what_starts_late_is_asked_before_it_is_killed` in
  `crates/sluice/src/runs/left.rs`)

#### Scenario: A release with no release command

- **WHEN** a preview is freed with `--accept-failure`
- **THEN** what its command left running ends, and no release command runs
  (`what_a_preview_left_ends_before_its_release_command` in
  `crates/sluice/src/runs.rs`)

### Requirement: What a preview started is told by its mark and its groups

sluice SHALL take as a preview's only a process that inherited the
preview's `SLUICE_PREVIEW`, or that runs in a process group written down
beside the preview's run while its command ran, with the number and start
of its processes and the machine's boot. It SHALL choose none by a name or
a pattern
(`an-agent-ends-only-the-processes-it-started@0512a79835ee`).

#### Scenario: Each way finds its own

- **WHEN** one process carries the mark, two run in a group written down,
  and two others, one with another preview's mark, do neither
- **THEN** the first three are ended and the others go on
  (`what_carries_the_mark_or_runs_in_a_kept_group_is_ended` in
  `crates/sluice/src/runs/left.rs`)

### Requirement: sluice's host process is no preview's and no run's

Whatever process of a preview or of a run starts sluice's host process,
neither the host process nor a supervisor that it starts SHALL carry that
`SLUICE_PREVIEW` or `SLUICE_RUN_ID`. A release SHALL signal no host process
of sluice's, and nothing that descends from one, whatever it carries. A
run's own command carries its own mark whoever started the host process.

#### Scenario: A preview's server wakes the host process

- **WHEN** a command with `SLUICE_PREVIEW` and `SLUICE_RUN_ID` set starts
  the host process, which starts a check, or starts `sluice daemon` itself
- **THEN** neither the host process nor the check's supervisor has either
  (`a_host_process_that_a_preview_starts_carries_no_mark_of_it` in
  `crates/sluice/tests/end_to_end/resident.rs`)

#### Scenario: The host process starts under the preview's command

- **WHEN** the group of a host process was written down beside the
  preview's run as it started, and the preview is released
- **THEN** nothing of it is signalled
  (`a_kept_group_that_is_sluices_host_process_goes_on` in
  `crates/sluice/src/runs/left.rs`)

#### Scenario: A daemon started on purpose

- **WHEN** a preview's command starts `sluice daemon` in a process group
  that was written down, and the preview is released
- **THEN** the daemon and its checks go on, and what shares the group ends
  (`a_host_process_in_anothers_group_goes_on_with_its_checks` in
  `crates/sluice/src/runs/left.rs`)

#### Scenario: An option before the command

- **WHEN** the host process was started as `sluice --otel daemon`
- **THEN** it is told as one all the same
  (`the_host_process_is_told_behind_its_options` in
  `crates/sluice/src/host_process/environment.rs`)

#### Scenario: A host process of an earlier sluice

- **WHEN** a host process that carries a preview's mark runs a check that
  carries it too, and the preview is released
- **THEN** neither is signalled, and what else carries the mark ends
  (`a_host_process_that_carries_the_mark_goes_on_with_its_checks` in
  `crates/sluice/src/runs/left.rs`)

### Requirement: A release names each process it ends

Before a release asks a process that a preview left to end, sluice SHALL
say the process's number and its program, once for each process.

#### Scenario: Two processes are left

- **WHEN** a preview left two processes, one of which ignores `SIGTERM`
- **THEN** one line names both, and none names either again
  (`what_is_ended_is_said` in `crates/sluice/src/runs/left.rs`)

### Requirement: A group that is another's now is left and said

Where a group has a number that was written down, and no process written
down with it still runs in it, sluice SHALL signal nothing of it and SHALL
name the preview and the number.

#### Scenario: The number was given out again

- **WHEN** the number names a group whose first process started later, or
  the machine started again since
- **THEN** nothing of that group is signalled, and it is said
  (`a_kept_group_that_is_another_now_is_left_and_said` in
  `crates/sluice/src/runs/left.rs`)

### Requirement: A record that names no group holds no release up

Where a file beside a preview's run names no process group, sluice SHALL
say so, end nothing by it, and go on with the release.

#### Scenario: A power cut left the file empty

- **WHEN** one of the files is empty and another names a group that runs
- **THEN** the group ends, and the empty file is said
  (`a_file_that_names_no_group_holds_nothing_up` in
  `crates/sluice/src/runs/left.rs`)

### Requirement: A process that cannot be ended keeps its preview

Where a process of a preview still runs once it was killed, or sluice may
not signal it, `sluice release` SHALL keep the preview, run no release
command, and name each process left by its number and its program, and
which of the two it was. Where the operator accepts the failure, or the
checkout is gone, sluice SHALL name them and free the preview.

#### Scenario: A process outlives its kill

- **WHEN** a process of the preview goes on after `SIGKILL`
- **THEN** the release fails naming it, and the release command did not run
  (`what_a_preview_left_ends_before_its_release_command` in
  `crates/sluice/src/runs.rs`)

#### Scenario: Its failed release is accepted

- **WHEN** sluice may not signal a process of the preview, and the operator
  runs `sluice release <preview> --accept-failure`
- **THEN** the preview is freed, and the process is named
  (`a_preview_is_freed_though_a_process_of_it_stays` in
  `crates/sluice/src/runs.rs`)

### Requirement: A preview started with no mark is released by its command

A preview that an earlier sluice started has no mark, and sluice SHALL end
only its command's group. Where its release command fails, the refusal
SHALL name each process that carries the preview's `SLUICE_PLACE` and
still runs, by its number and its program, and tell its reader to end only
what they started.

#### Scenario: The release command may not signal the server

- **WHEN** the release command of such a preview fails while its server
  runs
- **THEN** sluice signals nothing, and the refusal names the server
  (`a_refused_release_names_what_an_unmarked_preview_left` in
  `crates/sluice/src/runs.rs`)

### Requirement: sluice never ends a usable preview on its own

No round, `sluice run`, `sluice step`, submission or landing SHALL release a preview whose checkout exists and whose command did not fail, however long it has been held. An ask's preview SHALL be released only at its caller's `sluice release`, at a stop that its drive's store holds, or at its lease's end.

#### Scenario: The branch moves on

- **WHEN** a preview of R1 is up and the branch lands R2 and R3
- **THEN** R1's preview is still up and still lists R1

#### Scenario: A caller's preview has no lease

- **WHEN** a caller's `sluice preview main <R1>` is up, and three hours pass with the host's passes running
- **THEN** R1's preview is still up and lists no lease

### Requirement: Previews nobody can use are released

sluice SHALL release a preview whose command exited non-zero or exceeded
its time limit, keeping the command's output in the preview's state.
This SHALL happen when the outcome is read: by `sluice preview`,
`sluice previews`, the next round of `sluice step`, or the release that
the next pass of `sluice host` begins apart from its rounds (101).

#### Scenario: A command fails

- **WHEN** a preview command exits 1
- **THEN** the preview is reported `failed` with the command's output and
  its release command has run, its ports and names freed (S33)

### Requirement: A preview whose checkout is gone is freed

A preview whose checkout no longer exists SHALL have its stored release
command run once, in its scratch directory with its ports, and SHALL
then be freed, its runs ended and its ports and names let go, whatever
that command did, and never tried again (123). This SHALL happen when
the outcome is read: by `sluice preview`, `sluice previews`, the next
round of `sluice step`, or the release that the next pass of `sluice
host` begins apart from its rounds (101).

#### Scenario: A checkout removed by hand

- **WHEN** a preview's checkout is removed with `git worktree remove`
- **THEN** the next `sluice previews` runs its stored release command
  once in its scratch directory, frees its ports and names, and no later
  read runs its release again, even when that command failed

### Requirement: The host's previews are listed

`sluice previews` SHALL list every preview on the host for the repository with its name, branch, revision, addresses, state, the time it was made and, for an ask's preview, its lease's end; `--json` SHALL print one document on stdout. A failed preview, its checkout and ports already let go, SHALL stay listed with its output until its caller releases it.

#### Scenario: Reconciling after a crash

- **WHEN** a caller restarts and runs `sluice previews --json`
- **THEN** it sees R0's and R2's previews and can release R0's, whose card
  is gone (S32)

#### Scenario: An ask's preview lists its lease

- **WHEN** an ask's preview of `R2` with the lease's end `2026-12-08T12:00:00Z` is up, beside a caller's preview of `R1`
- **THEN** `sluice previews --json` gives R2's preview the `lease` `2026-12-08T12:00:00Z` and R1's none, and `sluice previews` prints R2's lease's end beside its state

### Requirement: A preview's containers end with it, however it is let go

Whichever way a preview is let go, sluice SHALL remove every container
the host's container engine holds for it. The four ways are `sluice
release`, a release because its command failed, a free because its
checkout is gone, and `sluice release --accept-failure`. Each container
SHALL be removed after the release command, where one runs, and before
the checkout is removed and the ports and names are let go (34;
previews-1 clause 101; rule core.10).

#### Scenario: The release command leaves a container

- **WHEN** a preview is up, the engine holds a container that mounts a
  file of its checkout, and its caller runs `sluice release <preview>`
  with a release command that does not remove it
- **THEN** the release command runs and the container is removed, and
  only then are the checkout removed and the port and names freed

#### Scenario: A checkout removed by hand

- **WHEN** a preview's checkout is removed with `git worktree remove`
  while the engine holds a container that mounts a file of it, and the
  release command is a script in the checkout
- **THEN** the next `sluice previews` runs the stored release command
  once in the preview's scratch directory, where it fails, removes the
  container all the same, and frees the preview

#### Scenario: A release failure accepted

- **WHEN** a preview is held because its release command fails, the
  engine holds a container that publishes one of its ports, and the
  operator runs `sluice release <preview> --accept-failure`
- **THEN** the container is removed, no release command runs, and the
  preview is freed

#### Scenario: A failed command

- **WHEN** a preview's command starts a container labelled `sluice.place`
  with its `SLUICE_PLACE` and then exits 1
- **THEN** the preview is reported `failed` with its output, its release
  command has run, and the container is removed

### Requirement: A container is a preview's by its mount, its port or its label

A container SHALL be the preview's when the engine reports that it does
one of these: mounts a path inside the preview's checkout or its scratch
directory, publishes one of the preview's ports on the host, or carries
the label `sluice.place` with the preview's `SLUICE_PLACE` as its value.
sluice SHALL leave every other container as it is.

#### Scenario: Another checkout's container is left

- **WHEN** a preview is released while the engine holds one container
  that mounts a file of its checkout, one that publishes its `web` port,
  one labelled `sluice.place` with its `SLUICE_PLACE`, and one of another
  checkout that does none of these
- **THEN** the first three are removed and the fourth is left as it is

### Requirement: Every engine that answers is asked

sluice SHALL ask every engine that answers where a run's engine is
looked for. It SHALL stop a running container and remove it with its
anonymous volumes. A container already gone SHALL count as removed.
Where no engine answers, there is nothing to remove, and the preview
SHALL be let go as before.

#### Scenario: A host with no container engine

- **WHEN** no engine answers at any place sluice looks for one and a
  caller releases a preview
- **THEN** the preview is released as before and `sluice release` exits 0

### Requirement: A container sluice could not remove keeps its preview

When an engine answers but a container of the preview's cannot be listed
or removed, sluice SHALL keep the preview: its checkout, its ports and
names, and its record. What failed SHALL name each container left and
the engine's words.

#### Scenario: The engine refuses a removal

- **WHEN** a preview is up, the engine holds a container that publishes
  one of its ports and answers its removal with a server error, and its
  caller runs `sluice release <preview>`
- **THEN** `sluice release` exits 1 naming the container and the
  engine's words, `sluice previews` still lists the preview with its
  release failure, and its port stays held

### Requirement: A preview kept by its container is tried again

A release by `sluice release` or after a failed command that a container
kept SHALL be tried again as a failing release command is, and held once
its branch's tries are spent (123). A free because the checkout is gone,
or by `--accept-failure`, SHALL fail with what failed. The next `sluice
previews`, `sluice preview` or round on the host SHALL try a gone
preview's containers again. Its stored release command SHALL never run a
second time.

#### Scenario: The engine removes it on a later try

- **WHEN** a preview's checkout is gone, the engine refuses to remove its
  container on the first `sluice previews` and removes it on the second
- **THEN** the first listing keeps the preview, naming what failed, the
  second frees it, and the stored release command ran once in all
