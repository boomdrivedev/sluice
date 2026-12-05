## ADDED Requirements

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
