# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: sluice's store has one schema in sluice's repository`
- TO: `### Requirement: sluice's store is built from the published set that the shell pins`

## MODIFIED Requirements

### Requirement: sluice's store is built from the published set that the shell pins

The schema of sluice's store SHALL be `stores/sluice/` of the commit of boomdrivedev/schemas that `devenv.yaml` pins, whose folder the devenv shell SHALL name in `SLUICE_PUBLISHED_SCHEMAS`. Its version 1 SHALL hold five events, each naming the one permission it needs: `v1.Submitted` (`sluice.submit`), `v1.Combined` (`sluice.test`), `v1.Judged` (`sluice.judge`), `v1.Blamed` (`sluice.judge`) and `v1.Landed` (`sluice.land`). Each SHALL be closed.

#### Scenario: weir reads sluice's schema

- **WHEN** `weir schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice" --rust <folder>` runs in the devenv shell, with weir at the revision that sluice's crates take
- **THEN** it exits 0, and the Rust it writes holds the events `v1.Submitted`, `v1.Combined`, `v1.Judged`, `v1.Blamed` and `v1.Landed`

#### Scenario: Each event's examples read as its schema gives them

- **WHEN** a test reads each example that an event's file gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

#### Scenario: Outside the devenv shell

- **WHEN** a test reads the schema with `SLUICE_PUBLISHED_SCHEMAS` unset, or empty
- **THEN** it fails, naming `SLUICE_PUBLISHED_SCHEMAS` and the devenv shell

### Requirement: The committed Rust is what weir writes from the schema

The Rust of sluice's events SHALL be committed in the repository as `weir schema gen` writes it from the pinned set, and no one SHALL edit it by hand. A test SHALL fail where the committed Rust differs from what weir's generator writes, naming each file that differs.

#### Scenario: The schema and the Rust alike

- **WHEN** the test of the generated Rust runs over the pinned set and the committed Rust
- **THEN** it passes

#### Scenario: An event added to the schema alone

- **WHEN** a new event's file is added to version 1 of a copy of the pinned set, the committed Rust is left as it was, and the check runs over the copy
- **THEN** it fails, naming `v1.rs`

### Requirement: Version 2 of the store's schema holds a preview's events

Version 2 of the pinned set's `stores/sluice/` SHALL hold three events, each naming the permission `sluice.preview`: `v2.PreviewStarted`, `v2.PreviewUp` and `v2.PreviewEnded`. Each SHALL be closed.

#### Scenario: weir reads both versions

- **WHEN** `weir schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice" --rust <folder>` runs in the devenv shell, with weir at the revision that sluice's crates take
- **THEN** it exits 0, the Rust it writes holds the five events of version 1 as before, and it holds `v2.PreviewStarted`, `v2.PreviewUp` and `v2.PreviewEnded`

#### Scenario: Each preview event's examples read as its schema gives them

- **WHEN** a test reads each example that a preview event's file gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

### Requirement: Version 3 of the store's schema holds a preview's ask, its stop and its decline

Version 3 of the pinned set's `stores/sluice/` SHALL hold `v3.PreviewAsked` and `v3.PreviewStopAsked`, each naming the permission `boomdrive.preview.ask`, and `v3.PreviewDeclined`, naming `sluice.preview`, each closed and with the fields that the cloud gives it.

#### Scenario: weir reads the three versions

- **WHEN** `weir schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice" --rust <folder>` runs in the devenv shell, with weir at the revision that sluice's crates take
- **THEN** it exits 0, the Rust it writes holds the events of versions 1 and 2 as before, and it holds `v3.PreviewAsked`, `v3.PreviewStopAsked` and `v3.PreviewDeclined`

#### Scenario: Each ask event's examples read as its schema gives them

- **WHEN** a test reads each example that a file of version 3 gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

#### Scenario: An ask's fields

- **WHEN** the files of version 3 are read
- **THEN** `v3.PreviewAsked` requires `preview`, `repository`, `branch`, `revision`, `host`, `member`, `asked_at` and `expires_at`; `v3.PreviewStopAsked` requires `preview`, `repository`, `member` and `asked_at`; and `v3.PreviewDeclined` requires `preview`, `repository`, `lacks` and `declined_at`

### Requirement: Version 4 of the store's schema holds a delivery's four events

Version 4 of the pinned set's `stores/sluice/` SHALL hold
`v4.Delivery`, `v4.Handover`, `v4.Confirmation` and `v4.Known`, each naming the permission
`sluice.deliver`, each closed and holding the fields that
`weir-delivery` gives the event, its `format` first, and no number.

#### Scenario: weir reads the four versions

- **WHEN** `weir schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice" --rust <folder>` runs in the devenv shell, with weir at the revision that sluice's crates take
- **THEN** it exits 0, the Rust it writes holds the events of versions
  1, 2 and 3 as before, and it holds `v4.Delivery`, `v4.Handover`,
  `v4.Confirmation` and `v4.Known`

#### Scenario: Each delivery event's examples read as its schema gives them

- **WHEN** a test reads each example that a file of version 4 gives
  through the event's generated Rust type, and through
  `weir-delivery`'s JSON spelling, and writes it back
- **THEN** each example comes back as the same JSON value both ways

#### Scenario: A delivery event's fields

- **WHEN** the files of version 4 are read
- **THEN** `v4.Delivery` requires `format`, `key`, `readers`, `message`,
  `recorded_at` and `expires_at`; `v4.Handover` requires `format`,
  `key`, `reader`, `by` and `at`; `v4.Confirmation` requires `format`,
  `key`, `reader` and `at`; `v4.Known` requires `format`, `reader` and
  `known_at`; and none holds `number`

### Requirement: Version 5 of the store's schema holds a claim and its release

Version 5 of the pinned set's `stores/sluice/` SHALL hold
`v5.WorktreeClaimed` and `v5.WorktreeReleased`, each naming the permission `sluice.claim`, each
closed.

#### Scenario: weir reads the five versions

- **WHEN** `weir schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice" --rust <folder>` runs in the devenv shell, with weir at the revision that sluice's crates take
- **THEN** it exits 0, the Rust it writes holds the events of versions 1 to 4 as before, and it holds `v5.WorktreeClaimed` and `v5.WorktreeReleased`

#### Scenario: Each claim event's examples read as its schema gives them

- **WHEN** a test reads each example that a file of version 5 gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

#### Scenario: A claim's fields

- **WHEN** the files of version 5 are read
- **THEN** `v5.WorktreeClaimed` requires `worktree`, `branch`, `socket` and `claimed_at`, and `v5.WorktreeReleased` requires `worktree`, `socket`, `why` and `released_at`, where `why` is `released` or `removed`

### Requirement: Version 7 holds the quarantine's events

Version 7 of the pinned set's `stores/sluice/` SHALL hold
`v7.TestFlaky`, `v7.TestQuarantined`, `v7.QuarantinedTestRan` and
`v7.TestReleased`, each naming the permission `sluice.judge`, closed,
and naming the repository, the task and the test. sluice host
SHALL write the quarantine's events in version 7 alone.

#### Scenario: weir reads the six versions

- **WHEN** `weir schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice" --rust <folder>` runs in the devenv shell, with weir at the revision that sluice's crates take
- **THEN** it exits 0, the Rust it writes holds the events of versions 1 to 6 as before, and it holds the four quarantine events of version 7

#### Scenario: Each quarantine event's examples read as its schema gives them

- **WHEN** a test reads each example that a quarantine event's file of version 7 gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

#### Scenario: The quarantine's fields

- **WHEN** the files of version 7 are read
- **THEN** `v7.TestFlaky` requires `repository`, `task`, `test`, `branch`, `combination` and `found_at`; `v7.TestQuarantined` requires `repository`, `task`, `test`, `approvals` and `quarantined_at`, and each approval its `artifact`, `approver`, `at` and `signature`; `v7.QuarantinedTestRan` requires `repository`, `task`, `test`, `branch`, `combination`, `result`, `toward_release` and `ran_at`, where `result` is `passed`, `failed`, `flaky` or `absent`; and `v7.TestReleased` requires `repository`, `task`, `test`, `passes` and `released_at`

#### Scenario: A quarantine's event keeps its approvals whole

- **WHEN** sluice host commits the quarantine of `app:test` `app::cli::a_refund_is_refused` on an approval by `member-7f3a`
- **THEN** the store holds a `v7.TestQuarantined` whose `approvals` hold that approval's entry, approver, time and signature, and the test's row names `member-7f3a`

## ADDED Requirements

### Requirement: sluice's repository keeps no schema of its own

sluice's repository SHALL hold no file of a store's schema. `root:fence`, which every branch's gate runs, SHALL fail where a JSON file of the repository holds the key `x-permission`, which each event's file of a store's schema holds, naming the file (`a-tool-builds-each-schema-only-from-its-pinned-set@1efdfff8b3be`).

#### Scenario: The tree as it lands

- **WHEN** `root:fence` runs over sluice's repository
- **THEN** it passes, and the repository holds no folder `schema/`

#### Scenario: A schema folder of sluice's own

- **WHEN** a commit adds `schema/v8/Withdrawn.schema.json`, an event's file that names the permission `sluice.submit`, and `root:fence` runs
- **THEN** it fails, naming that file

### Requirement: sluice host speaks each version of the pinned set

`sluice host` SHALL open each store speaking each version that the pinned set's `stores/sluice/` holds, and sluice SHALL keep no list of versions of its own.

#### Scenario: The spoken versions

- **WHEN** a test reads the versions that `sluice host` speaks beside the version folders of the pinned set's `stores/sluice/`
- **THEN** they are the same, version 6 among them

### Requirement: Version 6 holds a shared branch's records, a host's sign of life and its signed runs

Version 6 of the pinned set's `stores/sluice/` SHALL hold `v6.RecordsWritten`, naming the permission `sluice.record`, `v6.HostAlive`, naming `sluice.alive`, and `v6.RunsSigned`, naming `sluice.sign`, each closed.

#### Scenario: weir reads version 6

- **WHEN** `weir schema gen "$SLUICE_PUBLISHED_SCHEMAS/stores/sluice" --rust <folder>` runs in the devenv shell, with weir at the revision that sluice's crates take
- **THEN** it exits 0, and the Rust it writes holds `v6.RecordsWritten`, `v6.HostAlive` and `v6.RunsSigned`

#### Scenario: Each event's examples of version 6 read as its schema gives them

- **WHEN** a test reads each example that a file of version 6 gives through the event's generated Rust type, and writes it back
- **THEN** each example comes back as the same JSON value

#### Scenario: Version 6's fields

- **WHEN** the files of version 6 are read
- **THEN** `v6.RecordsWritten` requires `repository`, `branch`, `write`, `put`, `append`, `remove` and `written_at`; `v6.HostAlive` requires `repository`, `host`, `held`, `bound` and `at`; and `v6.RunsSigned` requires `repository`, `signer`, `signed_at` and `records`
