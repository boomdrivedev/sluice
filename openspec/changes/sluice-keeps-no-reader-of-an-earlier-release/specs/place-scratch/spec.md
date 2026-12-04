## MODIFIED Requirements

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

## REMOVED Requirements

### Requirement: A checkout from an older sluice is released where it was made

**Reason**: A record that names no scratch is one an earlier release
wrote, and no host keeps one since every host's reset.
`an-upgrade-of-flume-or-sluice-starts-with-no-state@3df6bbb4825a` has
sluice read no earlier release's state.

**Migration**: None. A record that names no scratch does not read, and
is kept as any record that cannot be read is. See "Scratch no record
names is removed with the abandoned checkouts".

### Requirement: A checkout whose record names a scratch in the repository is released there

**Reason**: A scratch under the repository's `sluice/.tmp/` is one an
earlier release made, and no host keeps one since every host's reset.
`an-upgrade-of-flume-or-sluice-starts-with-no-state@3df6bbb4825a` has
sluice read, move and remove no earlier release's state.

**Migration**: None. sluice gives no run a scratch under `sluice/.tmp/`,
moves none from there, and sweeps nothing there.
