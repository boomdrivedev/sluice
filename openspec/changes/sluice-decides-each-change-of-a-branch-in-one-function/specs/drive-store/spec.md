## RENAMED Requirements

- FROM: `### Requirement: Version 6 holds a shared branch's records, a host's sign of life and its signed runs`
- TO: `### Requirement: Version 6 holds three events that sluice reads and never writes`

## ADDED Requirements

### Requirement: A branch's events are in the store of the drive that registers its repository

Each decision of a branch SHALL be in the store of the drive whose
`host.toml` registers the branch's repository, else in the store of the
drive `local`. A submission's own drive SHALL choose the store of its
delivery alone, and never the store of its branch's decisions
(`a-branchs-records-are-in-the-store-of-the-drive-that-registers-its-repository@242be8dbd01a`).

#### Scenario: A repository that a drive registers

- **WHEN** the drive `d1` registers `acme/shop`, and submissions 4 and 5
  of `main` name the drive `d1` and no drive
- **THEN** `sluice_d1` holds every decision about both, and
  `sluice_local` holds none of them

#### Scenario: A repository that no drive registers

- **WHEN** no `host.toml` registers `acme/shop`, and a submission to
  `main` lands
- **THEN** `sluice_local` holds each decision about it

### Requirement: A repository whose drive is not known goes to no store

Where no `host.toml` that reads registers a repository, and an account's
`host.toml` does not read or names a drive whose repositories the cloud
has not sent yet, sluice SHALL refuse each read of the repository's
branches and each submission to them. The refusal SHALL name the file,
and why it does not read or the drive whose repositories are not sent.
Nothing of the repository SHALL go to the store of the drive `local`
meanwhile.

#### Scenario: The drive's repositories are not sent yet

- **WHEN** a host's one `host.toml` names the drive `d1` and holds no
  list of its repositories, and a head is submitted to `main` of
  `acme/shop`
- **THEN** the submission is refused with that file and `d1` in its
  words, and `sluice_local` is not made
  (`a_repository_whose_drive_is_not_known_goes_to_no_store` in
  `crates/sluice-store/tests/store/moves.rs`)

#### Scenario: The file then registers the repository

- **WHEN** the file then registers `acme/shop` to `d1`, and the head is
  submitted again
- **THEN** it lands, and `sluice_d1` holds its decisions

### Requirement: Version 8 holds a branch's decisions

Version 8 of the pinned set's `stores/sluice/` SHALL hold `v8.Decided`,
a decision of a branch or a fact that a host states, with its changes in
closed forms, and `v8.SubmitterKept`, which the store of the host alone
holds: where a submission was made on that host. Each SHALL be closed,
and sluice host SHALL write each decision of a branch in version 8
alone.

#### Scenario: A submission that lands

- **WHEN** a submission is made, tested and landed on `main`
- **THEN** each of its decisions in the drive's store is a `v8.Decided`,
  and the store holds no new event of versions 1 and 6

#### Scenario: Where a submission was made

- **WHEN** an agent submits from a worktree in a session
- **THEN** `sluice_host` holds a `v8.SubmitterKept` with the worktree
  and the session, and the drive's store holds neither

### Requirement: No read or write takes the store of the host for a drive's

`sluice host` SHALL list no drive `host` among the drives whose stores
it keeps or serves: each read of what is owed, and each drive a
`host.toml` names, SHALL leave out the store of the host. A write of any
drive's event to the drive `host` SHALL fail with words that name the
store of the host.

#### Scenario: The stores kept for what is owed

- **WHEN** `host/stores/` holds `sluice_host`, `sluice_local` and
  `sluice_d1`, and `sluice host` reads what is owed
- **THEN** it reads the drives `d1` and `local`, and no drive `host`

#### Scenario: A host.toml that names a drive host

- **WHEN** an account's `host.toml` names the drives `d1` and `host`,
  and `sluice host` starts
- **THEN** it serves the store of `d1`, serves no drive `host`, and the
  store of the host has no backend

## MODIFIED Requirements

### Requirement: A submission with no drive goes to the drive local

The outcome of a submission with no drive SHALL go to the drive `local`,
the host's own, whose store is `sluice_local`. Each drive's store SHALL
be named `sluice_<drive>` and kept in the host process's folder, at
`$XDG_STATE_HOME/sluice/host/stores/sluice_<drive>/`. The store of
`local` SHALL have no backend: nothing of it leaves the host.

#### Scenario: Two repositories, one store

- **WHEN** a submission with no drive lands in the repository `o/a` and
  another in `o/b`
- **THEN** the store in `host/stores/sluice_local/` holds the delivery
  of both, each naming its own repository

#### Scenario: A drive's own folder

- **WHEN** a submission that names the drive `d1` lands, and another
  with no drive lands
- **THEN** `host/stores/sluice_d1/` holds the delivery of the first, and
  `host/stores/sluice_local/` holds the delivery of the second

### Requirement: sluice host is the one process that opens the store

Only `sluice host` SHALL open a drive's store on a host. While a store
is open, its folder's lock SHALL refuse a second opening. `sluice host`
SHALL hold each store open for as long as it runs, and SHALL open it
again where `host.toml` gives its drive another backend. Before it ends,
and before it hands over to a newer sluice, it SHALL shut each store, so
that the process after it finds every event that it committed.

#### Scenario: A hand-over keeps every event

- **WHEN** a submission is written, a newer sluice's command has the
  host process hand over, and the submission then lands
- **THEN** the store holds the event of the submission and the event of
  its landing

#### Scenario: A second host process opens no store

- **WHEN** `sluice host` runs and holds the drive's store, and a second
  `sluice host` starts on the same state folder
- **THEN** the second ends at once, and the first still commits each
  event of the next landing

### Requirement: The store holds only what its events name

An event of sluice's store SHALL hold only the fields that its schema
names. It SHALL hold no path on the host, no session, no trace context,
no task's output and no file of the repository.

#### Scenario: A submission from a worktree

- **WHEN** an agent submits from a worktree at
  `/home/a/work/o-r.feature`, in a session that the driver names
- **THEN** the event of the submission holds neither the worktree's path
  nor the session

#### Scenario: A preview whose command fails

- **WHEN** a preview's command prints `boom` and exits 1, in its
  checkout on the host
- **THEN** no event of the preview holds its checkout's path, its ports'
  variables or `boom`

### Requirement: A submission's drive is the one its submit names

`sluice submit --drive <id>` SHALL record `<id>` as the drive of each
submission that it makes, from a worktree, by name or as one act of
several worktrees, and the submission's record SHALL keep it. sluice
SHALL take a submission's drive from no other source. A submit with no
`--drive` SHALL make submissions with no drive.

#### Scenario: A submit that names a drive

- **WHEN** an agent runs `sluice submit main --drive
  7c9e6679-7425-40de-944b-e07fc1f90ae7 --no-wait` from a worktree
- **THEN** the submission's record names the drive
  `7c9e6679-7425-40de-944b-e07fc1f90ae7`

#### Scenario: A submit that names no drive

- **WHEN** an agent runs `sluice submit main --no-wait` from a worktree
- **THEN** the submission's record names no drive

#### Scenario: Several worktrees as one act

- **WHEN** an agent runs `sluice submit main --drive d1 --worktree ../a
  --worktree ../b --no-wait`
- **THEN** each of the two submissions' records names the drive `d1`

### Requirement: A drive's store syncs while an account's host.toml names its drive and lists the store

A drive's store SHALL sync with its object in the cloud while a
`host.toml` in flume's accounts folder,
`$XDG_CONFIG_HOME/flume/accounts/<account>/host.toml`, names the drive
and lists `sluice` among the drive's `stores`. The drive `local` SHALL
never sync. `sluice host` SHALL take a change of `host.toml` once the
file changes and at the drive's next commit, with no restart.

#### Scenario: A landing reaches the cloud

- **WHEN** a host whose `host.toml` names the drive `d1` and lists
  `sluice` among its stores lands a submission of a repository that `d1`
  registers, with the cloud's Worker in its local stage
- **THEN** a second host attached to `d1` reads the submission, its
  combination, its result and its landing from its own copy of
  `sluice_d1`, and neither host's store folder holds a sync token

#### Scenario: The host attaches while sluice host runs

- **WHEN** `sluice_d1` is open with no backend, an account's `host.toml`
  that names `d1` and lists `sluice` among its stores is then written,
  and a write commits to `sluice_d1`
- **THEN** `sluice_d1` syncs with its object in the cloud from that
  commit on

#### Scenario: The host attaches with nothing to commit

- **WHEN** `sluice_d1` is open with no backend, and an account's
  `host.toml` that names `d1` and lists `sluice` among its stores is
  then written, with no write after it
- **THEN** within two seconds `sluice_d1` holds the cloud's object as
  its backend

### Requirement: A store that no host.toml lists stays on the host alone

A drive's store SHALL have no backend while no `host.toml` names the
drive, and while the `host.toml` that names it does not list `sluice`
among the drive's `stores` or gives the drive no `stores`. Such a store
SHALL open, and take each commit, on the host alone.

#### Scenario: A drive that no host.toml names

- **WHEN** a submission that names `d1` lands on a host with no
  `host.toml`
- **THEN** `sluice_d1` holds its delivery and has no backend, and
  nothing of it leaves the host

#### Scenario: A drive whose host.toml does not list the store

- **WHEN** an account's `host.toml` names one drive whose `stores` lists
  `sluice`, one whose `stores` lists `flume` alone, one whose `stores`
  is empty and one with no `stores`
- **THEN** sluice serves the store of each, the first with the cloud's
  object as its backend and the other three with none, and each takes
  its commits (`a_host_toml_is_read_with_its_drives_stores_and_without`
  in `crates/sluice-store/src/drive.rs`)

### Requirement: A host.toml that does not read holds a drive's store closed

Where no `host.toml` that reads names a drive, and an account's
`host.toml` does not read, `sluice host` SHALL open no store of that
drive. It SHALL say on its log the file and why, and SHALL try again at
the drive's next commit. A delivery for that drive SHALL stay owed
meanwhile. The drive `local` SHALL read no `host.toml`.

#### Scenario: A later format

- **WHEN** an account's `host.toml` names the format
  `weir-attachment/2`, and a submission that names `d1` is queued on
  `main`, whose repository no drive registers
- **THEN** the submission lands, its delivery stays owed, and the host's
  log names that `host.toml` and the store `sluice_d1`

### Requirement: sluice host speaks each version of the pinned set

`sluice host` SHALL open each store speaking each version that the
pinned set's `stores/sluice/` holds, and sluice SHALL keep no list of
versions of its own.

#### Scenario: The spoken versions

- **WHEN** a test reads the versions that `sluice host` speaks beside
  the version folders of the pinned set's `stores/sluice/`
- **THEN** they are the same, version 8 among them

### Requirement: Version 6 holds three events that sluice reads and never writes

Version 6 of the pinned set's `stores/sluice/` SHALL hold
`v6.RecordsWritten`, naming the permission `sluice.record`,
`v6.HostAlive`, naming `sluice.alive`, and `v6.RunsSigned`, naming
`sluice.sign`, each closed. sluice SHALL read a store that holds them,
and SHALL write none of them.

#### Scenario: weir reads version 6

- **WHEN** `weir schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice"
  --rust <folder>` runs in the devenv shell, with weir at the revision
  that sluice's crates take
- **THEN** it exits 0, and the Rust it writes holds `v6.RecordsWritten`,
  `v6.HostAlive` and `v6.RunsSigned`

#### Scenario: Each event's examples of version 6 read as its schema gives them

- **WHEN** a test reads each example that a file of version 6 gives
  through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

#### Scenario: Version 6's fields

- **WHEN** the files of version 6 are read
- **THEN** `v6.RecordsWritten` requires `repository`, `branch`, `write`,
  `put`, `append`, `remove` and `written_at`; `v6.HostAlive` requires
  `repository`, `host`, `held`, `bound` and `at`; and `v6.RunsSigned`
  requires `repository`, `signer`, `signed_at` and `records`

## REMOVED Requirements

### Requirement: Each submission written is a submitted event

**Reason**: What a queue decides is one event, `v8.Decided`, with its
changes in closed forms, so sluice writes no event of this name.

**Migration**: `decision-events` says what each decision's event holds.
An event that an earlier version wrote stays in its store, and the page
reads it.

### Requirement: Each combination put under test is a combined event

**Reason**: What a queue decides is one event, `v8.Decided`, with its
changes in closed forms, so sluice writes no event of this name.

**Migration**: `decision-events` says what each decision's event holds.
An event that an earlier version wrote stays in its store, and the page
reads it.

### Requirement: Each result of a combination is a judged event

**Reason**: What a queue decides is one event, `v8.Decided`, with its
changes in closed forms, so sluice writes no event of this name.

**Migration**: `decision-events` says what each decision's event holds.
An event that an earlier version wrote stays in its store, and the page
reads it.

### Requirement: Each blame is a blamed event

**Reason**: What a queue decides is one event, `v8.Decided`, with its
changes in closed forms, so sluice writes no event of this name.

**Migration**: `decision-events` says what each decision's event holds.
An event that an earlier version wrote stays in its store, and the page
reads it.

### Requirement: Each landing is a landed event

**Reason**: What a queue decides is one event, `v8.Decided`, with its
changes in closed forms, so sluice writes no event of this name.

**Migration**: `decision-events` says what each decision's event holds.
An event that an earlier version wrote stays in its store, and the page
reads it.

### Requirement: An event is committed only once its write stands

**Reason**: The event is the record itself, so there is no other write
that it follows.

**Migration**: `decision-events`' "A decision stands only on what still
holds" and "Which events stand at their commit" say when an event
stands.

### Requirement: The branch's records stay the queue's records

**Reason**: The events of the store are a branch's records.

**Migration**: `decision-events`' "The store's events are the one
record" states it, and `owed-deliveries` says how a delivery is tried
again.

### Requirement: Each event goes to the store of each drive its submissions carry

**Reason**: A branch's events are in one store, whatever drives its
submissions name.

**Migration**: "A branch's events are in the store of the drive that
registers its repository" says which, and "A submission's drive is the
one its submit names" says what its drive is for.

### Requirement: No read of the host's drives takes the store of the host for a drive

**Reason**: "No read or write takes the store of the host for a drive's"
states it for a branch's records as they are, without the scenarios that
they made untrue.

**Migration**: Read "No read or write takes the store of the host for a
drive's" in this spec.
