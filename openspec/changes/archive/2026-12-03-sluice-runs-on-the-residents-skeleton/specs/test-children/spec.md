## ADDED Requirements

### Requirement: No process of a test runs after the test ends

At a test's end, the test's kit SHALL run the stop command of each `sluice host` that the test started. It SHALL then end each process group that the test's children still hold. It SHALL do so whether the test passed, failed or panicked. So no child of a test continues to run, and no guard reads the host's processes. (`a-leaked-child-fails-its-test@9a82a5147ba6`, `nothing-detached@f807c7f5fcea`)

#### Scenario: A test that leaves a run

- **WHEN** a test submits work, a combination's checks start, and the test ends while the checks run
- **THEN** the kit runs the stop command of the test's `sluice host`, and no process of the checks or of the host runs after the test ends

#### Scenario: A test that panics

- **WHEN** a test starts `sluice host`, its checks start, and the test panics
- **THEN** the test fails with its own panic, and no process of the checks or of the host runs after the test ends

### Requirement: A test gives the kit the stop command of each sluice host it starts

A test that starts `sluice host`, by itself or through a command, SHALL give its kit the command that stops that host. The host SHALL run in the kit's state folder. (`a-leaked-child-fails-its-test@9a82a5147ba6`)

#### Scenario: A host in a session of its own

- **WHEN** a test's command starts `sluice host` in a session of its own, and the test ends with that host running
- **THEN** the kit runs the host's stop command, and the host has ended

#### Scenario: Two tests at one time

- **WHEN** two tests run at one time, and the first ends while the second's `sluice host` runs
- **THEN** the first test's kit does not stop the second test's host

## MODIFIED Requirements

### Requirement: The Rust test tasks report a leaked process

The test tasks of each Rust crate of sluice SHALL run each test in a process of its own. Their runner SHALL report a test that leaves a process that holds its output. The runner SHALL NOT fail a test for that alone: the test's kit ends what the test started. (`a-leaked-child-fails-its-test@9a82a5147ba6`)

#### Scenario: A leaked sleep

- **WHEN** a test starts `sleep 60` with its output inherited, and returns
- **THEN** the crate's test task names that test as one that leaked

## REMOVED Requirements

### Requirement: A test fails when it leaves a process that runs

**Reason**: The kit ends each process that a test starts, so no child of a test continues to run. The person ruled out a guard that reads the host's processes after a test.

**Migration**: A test starts each process through the kit's children, and gives the kit the stop command of each `sluice host` it starts. See "No process of a test runs after the test ends".

### Requirement: The guard ends each process that it finds

**Reason**: No guard remains. The kit kills each group that the test's children still hold at the test's end.

**Migration**: See "No process of a test runs after the test ends".

### Requirement: The guard finds a detached process of a test

**Reason**: A test no longer finds its processes by their environment or their working folder. It gives the kit the stop command of each host that runs in a session of its own.

**Migration**: See "A test gives the kit the stop command of each sluice host it starts".

### Requirement: A test that a signal stops stops its host processes

**Reason**: The guard's handler of `SIGINT`, `SIGTERM` and `SIGHUP` goes with the guard. The leak script that the crate's test tasks run under still stops the host of a test process that a signal ended.

**Migration**: See "The crate's test tasks run under the leak script".
