# host-drain Specification

## Purpose

How an operator closes a host to new checks before a restart, waits until
each check that runs has ended, and opens the host again, with no check cut
and no work refused.

## Requirements

### Requirement: A drained host starts no check

After `sluice drain` closes a host, sluice SHALL start no check there: no combination's run, no `sluice exec`, no preview's command and no check asked for at a landed revision, of any repository. A run that held its room before the drain counts as running. (`a-drained-host-starts-no-run-and-cuts-none@f8d464d8bf22`)

#### Scenario: A submission on a drained host

- **WHEN** a host with free room is drained, and a worktree submits to `main`
- **THEN** the submission is queued, and none of its checks starts until the host is opened

#### Scenario: A run about to start

- **WHEN** a combination's run holds its room and has not started, and the host is drained
- **THEN** the run starts, `sluice drain` names it, and it goes to its end

#### Scenario: Another repository

- **WHEN** `sluice drain` runs in one repository, and an agent runs `sluice exec main` in another on the same host
- **THEN** the agent's check waits

### Requirement: A drain cuts no check and has no time limit

A drain SHALL end no check, and SHALL set no limit on the wait for one. A check that ran when the host was drained SHALL give its result as on any host.

#### Scenario: A combination under test

- **WHEN** a host is drained while a combination's checks run, and the checks then pass
- **THEN** the result is recorded, the submission lands, and `sluice drain` returns only after the checks ended

### Requirement: sluice drain names each check it waits for

`sluice drain` SHALL print each check that still runs on the host: its repository, its branch, its checkout or worktree, whether it is a combination's, an agent's, a preview's or a check asked for at a landed revision, and how long it has run. It SHALL print the checks left each time one ends. When none is left it SHALL say so and exit 0.

#### Scenario: Two checks

- **WHEN** a combination's checks and an agent's `sluice exec` run, and `sluice drain` runs
- **THEN** it names both; once the agent's check ends it names the combination's alone; once that ends it says that no check is left, and exits 0

#### Scenario: Nothing runs

- **WHEN** no check runs on the host, and `sluice drain` runs
- **THEN** it says at once that no check is left, exits 0, and the host is drained

#### Scenario: An older sluice's check

- **WHEN** a check runs whose record names no branch
- **THEN** `sluice drain` names it by its repository and its checkout, and waits for it

### Requirement: A drain names the previews that stay up

`sluice drain` SHALL name each preview that is up on the host, apart from the checks, and SHALL not wait for it. A preview whose command still runs SHALL count as a check.

#### Scenario: A preview that is up

- **WHEN** a preview is up, no check runs, and `sluice drain` runs
- **THEN** it says that no check is left, names the preview as staying up, and exits 0

### Requirement: Who waits may stop waiting

Ctrl-C on `sluice drain` SHALL stop its waiting alone and exit 130, saying that the host stays drained and that `sluice undrain` opens it. With `--no-wait`, `sluice drain` SHALL close the host, print what runs, and exit 0 at once. A second `sluice drain` SHALL wait for the same checks.

#### Scenario: Ctrl-C

- **WHEN** `sluice drain` waits for a check and is stopped with Ctrl-C
- **THEN** it exits 130, the check runs on, and the host starts no other check

#### Scenario: No wait

- **WHEN** a check runs, and `sluice drain --no-wait` runs
- **THEN** it names the check and exits 0 while the check runs, and the host is drained

### Requirement: sluice undrain opens the host

`sluice undrain` SHALL open a drained host, and the work that waits SHALL start at once, as room allows. On a host that is not drained it SHALL say so and exit 0. A `sluice drain` that waits when the host is opened SHALL say that the host takes checks again, and exit 1.

#### Scenario: Opened while an agent waits

- **WHEN** a host with free room is drained, a `sluice exec main` waits, and `sluice undrain` runs
- **THEN** the check starts, with no new ask from the agent

#### Scenario: Opened while a drain waits

- **WHEN** `sluice drain` waits for a check, and `sluice undrain` runs in another shell
- **THEN** `sluice drain` says that the host takes checks again and exits 1, and the check runs on

### Requirement: A restart opens the host

A host process that starts after the last one was stopped, was killed or ended with the machine SHALL take checks, whether or not the host was drained.

#### Scenario: The service restarts after a drain

- **WHEN** `sluice daemon` runs a check, `sluice drain` returns once the check has passed, and the service is then stopped and started
- **THEN** the check ran once and its result stands, and a submission made while the host was drained is then tested and lands

#### Scenario: Killed while drained

- **WHEN** a drained host process is killed, and a command starts the next one
- **THEN** the host takes checks

### Requirement: A take-over keeps a drained host drained

A host process that takes over with no stop of sluice SHALL keep a drained host drained: a newer sluice at a hand-over, a start afresh for changed settings, a `sluice daemon` that takes the place of a host process that ends when idle, and the next host process after an idle one ended, unless the machine restarted between them. A hand-over SHALL not wait for a drain.

#### Scenario: A new version while drained

- **WHEN** a host is drained while a check runs, and a newer sluice's `sluice hand-over` runs
- **THEN** the newer sluice answers with the same pid while the check runs on, the host starts no check, and the `sluice drain` that waited still names the check and waits for it

#### Scenario: An idle host process ended

- **WHEN** a drained host process with nothing in play ends for being idle, and `sluice exec main` starts the next one
- **THEN** the check waits, saying that the host is drained

#### Scenario: A hand-over that fails

- **WHEN** a drained host process cannot start afresh, and goes on as it was
- **THEN** the host is still drained

### Requirement: The drained state is in the host's state

Before `sluice drain` says that the host is drained, sluice SHALL have written it to the host's state folder, and before `sluice undrain` answers, removed it. A write that fails SHALL fail the command, exit 3, and leave the host as it was. (`the-host-process-keeps-nothing-the-records-do-not-hold@f3fce0cc01d9`)

#### Scenario: The state folder cannot be written

- **WHEN** the drained state cannot be written, and `sluice drain` runs
- **THEN** it says why and exits 3, and the host takes checks

### Requirement: A drained host shows no free room

In its sign of life a drained host SHALL show that it is drained and has no free room, so another host or a pool of the branch may take the runs it cannot start. sluice on the drained host SHALL still move its queues, and land what has passed. (`a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`)

#### Scenario: A pool takes the run

- **WHEN** a branch has a pool, its one live host is drained, and a combination's run waits as long as a run waits for a host with room
- **THEN** the pool is asked for the run

#### Scenario: The host that runs the queue reads a drained host

- **WHEN** a drained host with nothing running shows its sign of life
- **THEN** the host that runs the branch's queue, of this version or an older one, counts it as having no room

### Requirement: The overview says that the host is drained

`sluice overview --json` SHALL give `room.drained`, when the host was drained, while it is drained, and SHALL leave it out otherwise. `hosts[]` SHALL give `drained` for each host whose sign of life shows it.

#### Scenario: Drained and opened

- **WHEN** a host is drained, and then opened
- **THEN** `sluice overview --json` gives `room.drained` while it is drained, and none after

### Requirement: The drain commands reach the host process as every change does

`sluice drain` and `sluice undrain` SHALL need no repository. Each SHALL start the host process where none answers, and SHALL fail as every command does where the service manager keeps the daemon and none answers. With `--json` each SHALL print one JSON document. Where the host process ends while `sluice drain` waits, the command SHALL say that its checks ended with it, and exit 3. A hand-over ends no host process.

#### Scenario: No host process

- **WHEN** no host process runs, the host's settings have no `[daemon]`, and `sluice drain` runs outside any repository
- **THEN** a host process answers, the host is drained, and the command exits 0

#### Scenario: For a script

- **WHEN** a check runs, and `sluice drain --no-wait --json` runs
- **THEN** it prints one document with `drained`, `waiting_for`, which lists the check, and `previews`

#### Scenario: Stopped on purpose

- **WHEN** `sluice drain` waits for a check, and `sluice host --stop` runs
- **THEN** the check ends with the host process, and `sluice drain` says that the host process ended, never that no check is left, and exits 3
