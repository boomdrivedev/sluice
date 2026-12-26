# place-scratch Specification

## Purpose
Where a checkout's scratch directory, its `SLUICE_TMP`, is kept, how the
checkout's record names it, and how it is removed, so a check's path
under it fits the tightest limit a check meets whatever the checkout is
called or where its worktree is (35, 34, 123; record 0063; rule core.30).

## Requirements

### Requirement: A checkout's scratch is at a short path whatever its name

A checkout sluice makes or adopts SHALL be given a scratch directory
under a short directory of the host user's own, apart from every
repository. Its path SHALL be the same length for every checkout of
every repository on the host, and SHALL hold nothing of the checkout's
name, its worktree's location or the repository's location (35 as
amended at agentplot/blueprints f15896b; record 0063 as amended; rule
core.30).

#### Scenario: A worktree at a long path

- **WHEN** a worktree whose path is longer than 255 bytes runs
  `sluice exec` with a command that prints `$SLUICE_TMP`
- **THEN** the path printed is the user's directory, then `/` and 10
  hex digits twice, and holds no part of the worktree's path or the
  repository's (`exec_runs_from_a_worktree_at_a_long_path` in
  `crates/sluice/tests/in_process/exec.rs`, under the directory
  `SLUICE_USER_SCRATCH` names for the tests)

#### Scenario: Two worktrees, and one worktree twice

- **WHEN** two worktrees of one repository each run `sluice exec` twice
- **THEN** each worktree is given the same scratch path on both runs, and
  the two worktrees' paths differ (`a_worktree_keeps_one_short_scratch`
  in `crates/sluice/tests/profiles/places.rs`)

### Requirement: A checkout's scratch is named by its repository and its own name

A checkout's scratch directory SHALL be the resolved path of `/tmp`,
then `sluice-<uid>`, then 10 hex digits of a digest of the repository's
git directory's path, then 10 hex digits of a digest of the checkout's
name (35 as amended at agentplot/blueprints f15896b; record 0063 as
amended; rule core.30).

#### Scenario: Two repositories

- **WHEN** two repositories on the host each make a checkout of the same
  name
- **THEN** the two scratch paths are the same length and differ in the
  repository's 10 hex digits alone
  (`two_repositories_keep_their_scratch_apart` in
  `crates/sluice/tests/profiles/places.rs`)

### Requirement: The checkout's record names its scratch

A checkout's record SHALL name its scratch path, written before the
directory is made, and a run in the checkout, its release, and a release
run for a checkout whose working copy is gone SHALL use the path the
record names.

#### Scenario: A candidate's checkout

- **WHEN** a candidate's checkout is made and then released
- **THEN** its record named its scratch path while it was held, its
  checks were given that path as `SLUICE_TMP`, and the release removed
  that directory and the record (`a_place_names_its_scratch_on_its_record`
  in `crates/sluice/tests/profiles/places.rs`)

#### Scenario: A worktree whose working copy is gone

- **WHEN** a worktree with a stored release command is removed and the
  next `sluice exec` in another worktree releases its checkout
- **THEN** the stored release ran in the scratch directory the checkout's
  record named, and that directory is gone afterwards
  (`crates/sluice/tests/in_process/exec.rs`, the gone worktree's scenario)

### Requirement: Scratch no record names is removed with the abandoned checkouts

When a round or `sluice exec` releases the checkouts abandoned on its
host, it SHALL remove every directory under the repository's own
directory in the user's scratch directory that no checkout's record
names. It SHALL leave every directory a record names, and every
directory a record that exists and cannot be read may name. It SHALL
remove nothing under the repository's `sluice/.tmp/` (35 as amended,
123; rule core.30;
`an-upgrade-of-flume-or-sluice-starts-with-no-state@3df6bbb4825a`).

#### Scenario: A stray directory and a held checkout's

- **WHEN** the repository's directory in the user's scratch directory
  holds a directory no record names and the scratch of a worktree's
  checkout that is held, and the repository's `sluice/.tmp/` holds a
  directory, and `sluice exec` runs in another worktree
- **THEN** the stray directory is gone, and the held checkout's scratch
  and the directory under `sluice/.tmp/` are as they were
  (`scratch_no_record_names_is_removed` in
  `crates/sluice/src/profiles/places/checkout_tests.rs`)

#### Scenario: A checkout being made as the sweep runs

- **WHEN** a checkout's record is written and its scratch made after the
  removal has begun
- **THEN** the checkout's scratch is not removed
  (`a_scratch_made_after_the_listing_is_kept` in
  `crates/sluice/src/profiles/places.rs`)

#### Scenario: A checkout's record that cannot be read

- **WHEN** a checkout's record exists and cannot be read, and the
  repository's directory in the user's scratch directory holds that
  checkout's scratch and a directory no record names
- **THEN** the stray directory is removed, the unreadable checkout's
  scratch is kept, the record is reported by its path with the reader's
  words, and the cleanup succeeds (35 as amended at agentplot/blueprints
  9f35001; rule core.30 as amended at sluice 4c29e618;
  `an_unreadable_record_keeps_its_scratch` in
  `crates/sluice/src/profiles/places/checkout_tests.rs`)

#### Scenario: A record that names no scratch

- **WHEN** a checkout's record names no scratch, and the repository's
  directory in the user's scratch directory holds that checkout's
  scratch and a directory no record names
- **THEN** the record is reported as one that cannot be read, the stray
  directory is removed and the checkout's scratch is kept
  (`a_record_that_names_no_scratch_does_not_read` in
  `crates/sluice/src/profiles/places/checkout_tests.rs`)

### Requirement: The removal of scratch no record names reaches only the repository's own

When a round or `sluice exec` removes the scratch no record names, it
SHALL leave every other repository's scratch, and SHALL never list the
user's scratch directory itself (35 as amended, 123; rule core.30).

#### Scenario: Another repository's scratch

- **WHEN** two repositories' directories in the user's scratch directory
  each hold a directory no record of the repository names, and the
  first repository's sweep runs
- **THEN** the first repository's stray directory is gone and the second
  repository's directory is as it was
  (`another_repositorys_scratch_is_left` in
  `crates/sluice/tests/profiles/places.rs`)

### Requirement: A user's scratch directory that is not the user's own is not swept

Where the user's scratch directory is not the user's own, the removal of
scratch no record names SHALL remove nothing under it and say so (35 as
amended, 123; rule core.30).

#### Scenario: A user's scratch directory that is not the user's own

- **WHEN** the user's scratch directory may be entered by others and
  holds the repository's directory with a directory no record names
- **THEN** the sweep removes nothing under the user's scratch directory,
  and warns naming it (`a_users_directory_not_its_own_is_not_swept` in
  `crates/sluice/src/profiles/places/checkout_tests.rs`)

### Requirement: The host user's scratch directory is made the user's own

sluice SHALL make `/tmp/sluice-<uid>`, at its resolved path, and the
repository's directory under it, readable, writable and searchable by
the user alone, whenever it makes a checkout's scratch under them and
they are absent (35 as amended; record 0063 as amended; rule core.30).

#### Scenario: Made by the first checkout

- **WHEN** neither the user's directory nor the repository's exists and
  a worktree's checkout is made for its first run
- **THEN** both exist afterwards, owned by the user, with no permission
  for anyone else, and the checkout's scratch is under them
  (`the_users_scratch_directory_is_made_its_own` in
  `crates/sluice/tests/profiles/places.rs`)

#### Scenario: Emptied by the system

- **WHEN** between two runs of a worktree its scratch, the repository's
  directory and the user's directory are removed
- **THEN** the second run is given the same scratch path, and the user's
  and the repository's directories are made again the user's own
  (`a_scratch_the_system_emptied_is_made_again` in
  `crates/sluice/tests/profiles/places.rs`)

### Requirement: A scratch directory that is not the user's own is refused

Where `/tmp/sluice-<uid>` exists and is a link, is not a directory,
belongs to another user or may be entered by others, sluice SHALL make
no scratch under it, SHALL say its path and what is wrong, and SHALL
change and remove nothing of it (35 as amended; record 0063 as amended;
rule core.30).

#### Scenario: A directory that is not the user's own

- **WHEN** the user's directory is a link to another directory, or a
  directory others may enter, and a checkout is made
- **THEN** the checkout is not made, the error names the directory and
  says it is a link or that others may enter it, and the link or the
  directory is as it was, its mode included
  (`a_scratch_directory_not_the_users_own_is_refused` in
  `crates/sluice/tests/profiles/places.rs`; unit tests of `own_dir` in
  `crates/sluice/src/profiles/places.rs`, another user's directory
  among them)

### Requirement: A check under the sandbox writes its scratch and binds sockets in it

Under the sandbox, a check SHALL be able to write anywhere under its
scratch and to bind and connect to a Unix socket anywhere under it, at
the path `SLUICE_TMP` names, which SHALL be the path the checkout's
record names and the sandbox's rules name, resolved (35 as amended,
C.4 sandbox row).

#### Scenario: A tool's session socket in a folder under the scratch

- **WHEN** on macOS a worktree at a path longer than 255 bytes, of a
  branch whose policy names `[executor] kind = "sandbox"`, runs
  `sluice exec` with a check that makes `$SLUICE_TMP/x/sessions/work/`
  and binds a Unix socket at `x-client.sock` in it
- **THEN** the check passes, and the socket's path is under the resolved
  path of `/tmp`, then `/sluice-` and the user's id, and shorter than 104
  bytes
  (`exec_under_the_sandbox_binds_a_socket_in_a_folder_under_its_scratch`
  in `crates/sluice/tests/in_process/exec.rs`, its binary given no
  `SLUICE_USER_SCRATCH`)

### Requirement: A checkout's scratch holding read-only directories is removed

Wherever sluice removes a checkout's scratch directory, at a release, at
an accepted failure, when a checkout or a preview is made again, and in
the removal of scratch no record names, it SHALL first make writable
every directory in the scratch that its owner cannot write, following
no link, and SHALL then remove the scratch (34, 35, 123; rule core.30;
`a-release-ends-everything-started-in-its-place@982f76710ebc`).

#### Scenario: A worktree's release

- **WHEN** a worktree's checkout's scratch holds a directory a check left
  read-only, holding a file, as bun's install cache leaves each package,
  and the agent runs `sluice release` in the worktree
- **THEN** the release succeeds, the scratch is gone and the checkout's
  ports are free
  (`a_scratch_holding_a_read_only_directory_is_removed` in
  `crates/sluice/src/profiles/places/checkout_tests.rs`)

#### Scenario: A failure accepted

- **WHEN** a worktree's checkout's scratch holds a directory a check left
  read-only, and the operator runs `sluice release --accept-failure` in
  the worktree
- **THEN** no release command runs, and the scratch is gone
  (`a_scratch_holding_a_read_only_directory_is_removed` in
  `crates/sluice/src/profiles/places/checkout_tests.rs`)

#### Scenario: A combination's checkout

- **WHEN** a combination's checkout's scratch holds a directory a check
  left read-only, and its checkout is released at its result
- **THEN** the checkout and its scratch are gone
  (`a_scratch_holding_a_read_only_directory_is_removed` in
  `crates/sluice/src/profiles/places/checkout_tests.rs`)

#### Scenario: Scratch no record names

- **WHEN** the repository's directory in the user's scratch directory
  holds a directory no record names, which holds a directory a check
  left read-only, and the abandoned checkouts are released
- **THEN** the directory no record names is gone
  (`scratch_no_record_names_is_removed` in
  `crates/sluice/src/profiles/places/checkout_tests.rs`)

### Requirement: A scratch that cannot be removed is named with the path that refused it

A checkout's scratch that sluice still cannot remove SHALL fail the
removal naming the path that refused it and what refused it, and a
release that fails so SHALL hold its checkout with those words (123;
`a-failed-release-holds-its-place-and-never-its-branch@93765c6b99be`).

#### Scenario: A scratch that cannot be removed

- **WHEN** a worktree's checkout's scratch cannot be removed, and the
  agent runs `sluice release` in the worktree
- **THEN** the command fails with the path that refused the removal and
  why, `sluice status` lists the worktree held with those words, and once
  the path can be removed, `sluice release` removes the scratch
  (`a_scratch_that_cannot_be_removed_is_named` in
  `crates/sluice/src/profiles/places/checkout_tests.rs`)
