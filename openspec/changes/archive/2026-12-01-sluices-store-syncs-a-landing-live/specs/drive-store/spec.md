## ADDED Requirements

### Requirement: A submission's drive is the one its submit names

`sluice submit --drive <id>` SHALL record `<id>` as the drive of each submission that it makes, from a worktree, by name or as one act of several worktrees, and the submission's record SHALL keep it. sluice SHALL take a submission's drive from no other source. A submit with no `--drive` SHALL make submissions with no drive. A submission carried to another home SHALL keep its drive.

#### Scenario: A submit that names a drive

- **WHEN** an agent runs `sluice submit main --drive 7c9e6679-7425-40de-944b-e07fc1f90ae7 --no-wait` from a worktree
- **THEN** the submission's record names the drive `7c9e6679-7425-40de-944b-e07fc1f90ae7`

#### Scenario: A submit that names no drive

- **WHEN** an agent runs `sluice submit main --no-wait` from a worktree
- **THEN** the submission's record names no drive

#### Scenario: Several worktrees as one act

- **WHEN** an agent runs `sluice submit main --drive d1 --worktree ../a --worktree ../b --no-wait`
- **THEN** each of the two submissions' records names the drive `d1`

### Requirement: A drive that is not of a drive's form is refused

`sluice submit` SHALL refuse a `--drive` that is empty or that holds a character other than a letter, a digit, `-` or `_`. It SHALL exit 64 and name the drive given, before it reads the branch or makes a submission. `--drive` given with `--check` or `--status` SHALL be a usage error that exits 64.

#### Scenario: A drive with a slash

- **WHEN** an agent runs `sluice submit main --drive a/b`
- **THEN** it exits 64, its words name `a/b`, and the branch's records hold no new submission

#### Scenario: A drive with a status

- **WHEN** an agent runs `sluice submit main --drive d1 --status`
- **THEN** it exits 64, and nothing is read

### Requirement: Each event goes to the store of each drive its submissions carry

`sluice host` SHALL commit a submission's `v1.Submitted` and `v1.Blamed` events to the store of the submission's drive. It SHALL commit a `v1.Combined`, `v1.Judged` or `v1.Landed` event once to the store of each drive that a submission of its combination or its landing carries. Each store SHALL hold its events in the order of the branch's log.

#### Scenario: One drive

- **WHEN** submissions 4 and 5 each name the drive `d1`, and are tested together in one combination that passes and lands
- **THEN** the store `sluice_d1` holds both `v1.Submitted` events, then one `v1.Combined`, one `v1.Judged` and one `v1.Landed`, and the store `sluice_local` holds none of them

#### Scenario: Two drives in one combination

- **WHEN** submission 4 names the drive `d1` and submission 5 names no drive, and they are tested together in one combination that passes and lands
- **THEN** `sluice_d1` holds the `v1.Submitted` of 4, and `sluice_local` holds the `v1.Submitted` of 5, and each store holds the combination's `v1.Combined`, its `v1.Judged` and its `v1.Landed` once

### Requirement: A drive's store syncs while an account's host.toml names its drive

A drive's store SHALL sync with its object in the cloud while a `host.toml` in flume's accounts folder, `$XDG_CONFIG_HOME/flume/accounts/<account>/host.toml`, names the drive. It SHALL have no backend while no `host.toml` names it. The drive `local` SHALL never sync. `sluice host` SHALL take a change of `host.toml` at the drive's next commit, with no restart.

#### Scenario: A landing reaches the cloud

- **WHEN** a host whose `host.toml` names the drive `d1` lands a submission that names `d1`, with the cloud's Worker in its local stage
- **THEN** a second host attached to `d1` reads the submission's `v1.Submitted`, `v1.Combined`, `v1.Judged` and `v1.Landed` from its own copy of `sluice_d1`, and neither host's store folder holds a sync token

#### Scenario: A drive that no host.toml names

- **WHEN** a submission that names `d1` lands on a host with no `host.toml`
- **THEN** `sluice_d1` holds its events and has no backend, and nothing of it leaves the host

#### Scenario: The host attaches while sluice host runs

- **WHEN** `sluice_d1` is open with no backend, an account's `host.toml` that names `d1` is then written, and a write commits to `sluice_d1`
- **THEN** `sluice_d1` syncs with its object in the cloud from that commit on

### Requirement: A host.toml that does not read holds a drive's store closed

Where no `host.toml` that reads names a drive, and an account's `host.toml` does not read, `sluice host` SHALL open no store of that drive. It SHALL say on its log the file and why, and the write SHALL stand. It SHALL try again at the drive's next commit. The drive `local` SHALL read no `host.toml`.

#### Scenario: A later format

- **WHEN** an account's `host.toml` names the format `weir-attachment/2`, and a submission that names `d1` is queued on `main`
- **THEN** the submission lands, and the host's log names that `host.toml` and the store `sluice_d1`

## RENAMED Requirements

- FROM: `### Requirement: A host that is not attached serves one drive, its own`
- TO: `### Requirement: A submission with no drive goes to the drive local`

## MODIFIED Requirements

### Requirement: sluice host is the one process that opens the store

Only `sluice host` SHALL open a drive's store on a host. While a store is open, its folder's lock SHALL refuse a second opening. `sluice host` SHALL hold each store open for as long as it runs, and SHALL open it again where `host.toml` gives its drive another backend. Before it ends, and before it hands over to a newer sluice, it SHALL shut each store, so that the process after it finds every event that it committed.

#### Scenario: A hand-over keeps every event

- **WHEN** a submission is written, a newer sluice's command has the host process hand over, and the submission then lands
- **THEN** the store holds the submission's `v1.Submitted` event and its `v1.Landed` event

#### Scenario: A second host process opens no store

- **WHEN** `sluice host` runs and holds the drive's store, and a second `sluice host` starts on the same state folder
- **THEN** the second ends at once, and the first still commits each event of the next landing

### Requirement: A submission with no drive goes to the drive local

A submission with no drive SHALL go to the drive `local`, the host's own, whose store is `sluice_local`. Each drive's store SHALL be named `sluice_<drive>` and kept in the host process's folder, at `$XDG_STATE_HOME/sluice/host/stores/sluice_<drive>/`. The store of `local` SHALL have no backend: nothing of it leaves the host.

#### Scenario: Two repositories, one store

- **WHEN** a submission with no drive lands in the repository `o/a` and another in `o/b`
- **THEN** the store in `host/stores/sluice_local/` holds the events of both, each naming its own repository

#### Scenario: A drive's own folder

- **WHEN** a submission that names the drive `d1` lands, and another with no drive lands
- **THEN** `host/stores/sluice_d1/` holds the events of the first, and `host/stores/sluice_local/` holds the events of the second
