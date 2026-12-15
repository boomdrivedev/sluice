# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: Version 6 holds the quarantine's events`
- TO: `### Requirement: Version 7 holds the quarantine's events`

## MODIFIED Requirements

### Requirement: Version 7 holds the quarantine's events

The folder `schema/v7/` SHALL hold `stores/sluice/v7/` of
boomdrivedev/schemas byte for byte, as boomdrive-cloud publishes it. Its
`v7.TestFlaky`, `v7.TestQuarantined`, `v7.QuarantinedTestRan` and
`v7.TestReleased` SHALL each name the permission `sluice.judge`, be
closed, and name the repository, the task and the test. sluice host
SHALL write the quarantine's events in version 7 alone. Every earlier
version SHALL keep every file of its folder as it is.

#### Scenario: weir reads the six versions

- **WHEN** `weir schema gen schema --rust <folder>` runs at the root of sluice's repository, with weir at the revision that sluice's crates take
- **THEN** it exits 0, the Rust it writes holds the events of versions 1 to 5 as before, and it holds the four quarantine events of version 7

#### Scenario: Each quarantine event's examples read as its schema gives them

- **WHEN** a test reads each example that a quarantine event's file of `schema/v7/` gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

#### Scenario: The quarantine's fields

- **WHEN** the files of `schema/v7/` are read
- **THEN** `v7.TestFlaky` requires `repository`, `task`, `test`, `branch`, `combination` and `found_at`; `v7.TestQuarantined` requires `repository`, `task`, `test`, `approvals` and `quarantined_at`, and each approval its `artifact`, `approver`, `at` and `signature`; `v7.QuarantinedTestRan` requires `repository`, `task`, `test`, `branch`, `combination`, `result`, `toward_release` and `ran_at`, where `result` is `passed`, `failed`, `flaky` or `absent`; and `v7.TestReleased` requires `repository`, `task`, `test`, `passes` and `released_at`

#### Scenario: A quarantine's event keeps its approvals whole

- **WHEN** sluice host commits the quarantine of `app:test` `app::cli::a_refund_is_refused` on an approval by `member-7f3a`
- **THEN** the store holds a `v7.TestQuarantined` whose `approvals` hold that approval's entry, approver, time and signature, and the test's row names `member-7f3a`

### Requirement: The quarantine's events go to the drive that registers the repository

`sluice host` SHALL commit each quarantine event of a repository to the
store of the drive whose `host.toml` registers the repository, else to
the store of the drive `local`, and SHALL read the repository's list
from that store alone. A commit that fails SHALL be said on the host's
log, naming the store, and the round SHALL go on.

#### Scenario: A repository no drive registers

- **WHEN** no `host.toml` registers `acme/shop`, and a round of `acme/shop` finds a flaky test
- **THEN** the store `sluice_local` holds its `v7.TestFlaky`

### Requirement: The store keeps a row of each test on a list

The store SHALL keep one row for each repository, task and test that a
`v7.TestFlaky` named: its state, `flaky`, `quarantined` or `released`,
when it was found and on which branch, when it was quarantined and by
which approvers, how many runs toward its release in a row it has
passed, and when it was released. A `v7.TestFlaky` of a released test
SHALL make its row `flaky` again, with no passes.

#### Scenario: Found, quarantined and released

- **WHEN** the store holds a `v7.TestFlaky`, a `v7.TestQuarantined` and a `v7.TestReleased` of `app:test` `app::cli::a_refund_is_refused`
- **THEN** its row is `released`, and holds the time of each

#### Scenario: Found again after its release

- **WHEN** the row of a released test has 20 passes, and the store takes a `v7.TestFlaky` of it
- **THEN** its row is `flaky` with 0 passes

### Requirement: The store counts a quarantined test's passes toward its release

A `v7.QuarantinedTestRan` whose `toward_release` is true SHALL add one
to its row's passes where its `result` is `passed`, set them to 0 where
it is `failed` or `flaky`, and leave them where it is `absent`. One
whose `toward_release` is false SHALL leave them as they are.

#### Scenario: A failure toward its release starts the passes again

- **WHEN** a quarantined test's row has 2 passes, and the store takes a `v7.QuarantinedTestRan` of it with `toward_release` true and `result` `failed`
- **THEN** its row has 0 passes and is still `quarantined`

#### Scenario: A run of another branch counts nothing

- **WHEN** a quarantined test's row has 2 passes, and the store takes a `v7.QuarantinedTestRan` of it with `toward_release` false and `result` `failed`
- **THEN** its row still has 2 passes
