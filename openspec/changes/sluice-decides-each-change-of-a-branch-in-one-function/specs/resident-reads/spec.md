## ADDED Requirements

### Requirement: A read past its bound is answered from the state last kept

Where `sluice host` has not read a change's state within the read's
bound, or that read failed, it SHALL answer from the state that it last
kept. It SHALL say on standard error when it last read the repository.
Where no `sluice host` answers, the read command SHALL start none, SHALL
say that no sluice host runs, and SHALL exit 3.
(`reads-go-through-the-resident@69134e5825d7`)

#### Scenario: A host process held in a slow reading

- **WHEN** the remote of `main` does not answer, so the reading of the
  repository does not end, and `sluice status main` runs
- **THEN** it is answered at once with `main`'s queue as `sluice host`
  holds it, and exits 0

#### Scenario: The state is not read in time

- **WHEN** a command told of a change, and the read of its state does
  not end within the read's bound
- **THEN** a status prints `main`'s queue as `sluice host` last kept it,
  says when that was, and exits 0
  (`a_read_past_its_bound_answers_from_the_held_state` in
  `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: A state read that fails

- **WHEN** the read of a change's state fails
- **THEN** a status that waits for it is answered then, not at its
  bound, as not current, and the host's log names the repository and the
  failure (`a_failed_state_read_ends_the_reads_wait` in
  `crates/sluice/src/host_process/tasks.rs`)

#### Scenario: No host process answers

- **WHEN** a process holds the socket of `sluice host`, answers `hello`,
  and closes the connection when `sluice status main` asks `status`
- **THEN** the status says that sluice's host process did not answer,
  reads no record, and exits 3

### Requirement: Each setup command is an ask of sluice host

`sluice forge check`, `sluice init actions` and `sluice pool check`
SHALL send their folder, their arguments, and `GH_TOKEN` and
`GITHUB_TOKEN` from their environment where set, to `sluice host`.
`sluice host` SHALL run the command and send its output and its exit.
(`residents-do-the-network-and-git-work@a2d68cf95ffe`,
`one-github-client-per-host@786dccccffe1`)

#### Scenario: forge check through sluice host

- **WHEN** `sluice host` serves a repository whose host settings name
  the app by a credential command, and `sluice forge check main` runs in
  a worktree
- **THEN** the command prints the findings that it printed before this
  change, with the same exit

#### Scenario: init actions writes its files through sluice host

- **WHEN** `sluice init actions` runs in a working copy whose `origin`
  names `trunk` as its default branch
- **THEN** the workflows are written in the working copy with
  `refs/heads/trunk` as the signer's ref, and the command exits 0

## MODIFIED Requirements

### Requirement: A read gives one version of a branch's records whole

A read of a branch's records SHALL give one version of the records
whole, also while a round writes them. It SHALL NOT fail because a
decision was recorded during the read, and SHALL NOT mix two versions
(131, core.41).

#### Scenario: A status while a round lands

- **WHEN** a round lands a submission on `main` and moves it to the
  finished records while `sluice status main --json --all` reads them
- **THEN** the status gives `main`'s submissions at one version, the
  landed one once, and exits 0

## REMOVED Requirements

### Requirement: A read past its bound is answered from the last state

**Reason**: "A read past its bound is answered from the state last kept"
states it for a branch's records as they are, without the scenarios that
they made untrue.

**Migration**: Read "A read past its bound is answered from the state
last kept" in this spec.

### Requirement: A setup command is an ask of sluice host

**Reason**: "Each setup command is an ask of sluice host" states it for
a branch's records as they are, without the scenarios that they made
untrue.

**Migration**: Read "Each setup command is an ask of sluice host" in
this spec.
