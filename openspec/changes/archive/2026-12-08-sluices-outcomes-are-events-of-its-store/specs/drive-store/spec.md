## MODIFIED Requirements

### Requirement: The branch's records stay the queue's records

The branch's records SHALL stay what every reader of sluice reads of the
queue, and what decides each round. A commit to the drive's store that
fails SHALL leave the write of the records standing, and `sluice host`
SHALL say the failure in its log, naming the store and the branch. The
round SHALL go on. A delivery is the one event whose commit is tried
again: its outcome's outbox item stays until it stands.

#### Scenario: A store that cannot be written

- **WHEN** the folder of the drive's store cannot be written, and a
  submission is queued on `main`
- **THEN** the submission lands, `sluice status` reads it landed, and
  the host's log names the store and `main`

## ADDED Requirements

### Requirement: Version 4 of the store's schema holds a delivery's four events

The folder `schema/v4/` SHALL hold `v4.Delivery`, `v4.Handover`,
`v4.Confirmation` and `v4.Known`, each naming the permission
`sluice.deliver`, each closed and holding the fields that
`weir-delivery` gives the event, its `format` first, and no number.
Versions 1, 2 and 3 SHALL keep every file of `schema/v1/`, `schema/v2/`
and `schema/v3/` as it is.

#### Scenario: weir reads the four versions

- **WHEN** `weir schema gen schema --rust <folder>` runs at the root of
  sluice's repository, with weir at the revision that sluice's crates
  take
- **THEN** it exits 0, the Rust it writes holds the events of versions
  1, 2 and 3 as before, and it holds `v4.Delivery`, `v4.Handover`,
  `v4.Confirmation` and `v4.Known`

#### Scenario: Each delivery event's examples read as its schema gives them

- **WHEN** a test reads each example that a file of `schema/v4/` gives
  through the event's generated Rust type, and through
  `weir-delivery`'s JSON spelling, and writes it back
- **THEN** each example comes back as the same JSON value both ways

#### Scenario: A delivery event's fields

- **WHEN** the files of `schema/v4/` are read
- **THEN** `v4.Delivery` requires `format`, `key`, `readers`, `message`,
  `recorded_at` and `expires_at`; `v4.Handover` requires `format`,
  `key`, `reader`, `by` and `at`; `v4.Confirmation` requires `format`,
  `key`, `reader` and `at`; `v4.Known` requires `format`, `reader` and
  `known_at`; and none holds `number`

### Requirement: sluice host reads the deliveries of each store it keeps

`sluice host` SHALL read the delivery events of the store of each drive
whose folder `host/stores/` holds, opening a store that is not open, for
each read of what is owed: an inbox, a confirmation, a status, a wait
and `sluice outcomes`. It SHALL read them in the store's order, each
with its number there.

#### Scenario: A drive's deliveries after a restart

- **WHEN** submission 12 from `unit-a`, submitted with `--drive d1`,
  which no `host.toml` names, lands, `sluice host` stops and starts
  again, and `sluice inbox` runs in `unit-a`'s worktree
- **THEN** it hands over 12's landing
