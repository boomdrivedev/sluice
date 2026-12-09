## MODIFIED Requirements

### Requirement: A decided outcome is recorded once as a delivery

When a round decides a submission landed, blamed or in conflict,
`sluice host` SHALL record one `v4.Delivery` in the store of the
submission's drive by `weir-delivery`'s `record`: its key
`<repository>:<branch>:<id>:<outcome>`, the outcome `landed`, `failed`
or `conflict`; one reader, `<repository>:<worktree branch>`; the notice
as its message; recorded at the round's time, expiring after the host's
span. A round run again SHALL record nothing more under that key.

#### Scenario: A landing from a worktree

- **WHEN** submission 12 of repository `o/r`, submitted with no drive
  from worktree branch `unit-a`, lands on `main` as `abc1234` on a host
  with no `[deliveries]` setting
- **THEN** the store `sluice_local` holds one `v4.Delivery` with key
  `o/r:main:12:landed`, readers `["o/r:unit-a"]`, message `[sluice] #12
  landed on main as abc1234.`, and `expires_at` 168 hours after its
  `recorded_at`

#### Scenario: A round stopped after its write runs again

- **WHEN** the step that decided submission 13 blamed stops after
  writing `main`'s records, and `sluice step main` runs again
- **THEN** the store holds one `v4.Delivery` under `o/r:main:13:failed`

#### Scenario: A submission that names a drive

- **WHEN** submission 15 of `o/r`, submitted with `--drive d1` from
  `unit-a`, lands on `main`
- **THEN** the store `sluice_d1` holds its `v4.Delivery` under
  `o/r:main:15:landed`, and `sluice_local` holds none

#### Scenario: A landing through the real sluice host

- **WHEN** submission 12 from a worktree, submitted with no drive, lands
  on `main` through the real `sluice host`, and the host process stops
  and starts again
- **THEN** `sluice_local` holds one `v4.Delivery` under
  `<repository>:main:12:landed`, and `sluice status 12 --json` gives
  its `delivery` with the same `number` before the restart and after it

### Requirement: A delivery stays in its store whatever its submission's state

A delivery SHALL stay in its store once recorded: while its submission
is live, after the submission moves to the finished records, and after
its reader's position passes it. `sluice inbox`, `sluice outcomes` and a
status SHALL read it there.

#### Scenario: A landing nobody confirms

- **WHEN** submission 12 from `unit-a` landed on `main`, was handed over
  by `notice`, is confirmed by nobody, and a later round moves 12 to the
  finished records
- **THEN** `sluice inbox` in `unit-a`'s worktree hands 12's landing over

#### Scenario: A blame stays owed

- **WHEN** submission 13 from `unit-a` is blamed and not resubmitted,
  and later rounds run on `main`
- **THEN** `sluice inbox` in `unit-a`'s worktree hands 13's blame over

#### Scenario: A landing read, handed over and confirmed through the real sluice host

- **WHEN** submission 12 from worktree branch `unit-a`, submitted with
  no drive, lands on `main` through the real `sluice host`; `sluice
  outcomes --json` runs in the repository; `sluice inbox --json` and
  `sluice confirm 12:landed` run in `unit-a`'s worktree; and `sluice
  outcomes --json` runs again
- **THEN** each `sluice outcomes --json` gives 12's landing with its
  `delivery`'s key `12:landed`, the first with a `position` at its
  delivery's `number`; `sluice outcomes --after <position> --json`
  gives no outcome; the inbox hands 12's landing over; the confirm exits 0;
  `sluice inbox --json` there then gives no outcome; `sluice status 12
  --json` gives its `delivery` with `state` `done`; and `sluice_local`
  holds, under `<repository>:main:12:landed`, one `v4.Delivery`, a
  `v4.Handover` by `inbox` and one `v4.Confirmation` by
  `<repository>:unit-a`

#### Scenario: A drive's deliveries after the host starts again

- **WHEN** submission 15 from a worktree, submitted with `--drive d1`,
  which no `host.toml` names, lands on `main` through the real `sluice
  host`, the host process stops and starts again, and `sluice inbox
  --json` runs in that worktree
- **THEN** it hands over 15's landing, with its `delivery`'s key
  `15:landed`

## REMOVED Requirements

### Requirement: A delivery is recorded only where sluice speaks version 4

**Reason**: boomdrive-cloud's pin on main marks version 4 of sluice's
store spoken, so the versions that sluice gives as spoken name 4 in
every build, and no host is left that does not speak it
(`a-tools-store-schema-is-spoken-once-the-clouds-pin-on-main-marks-it@37ee35a78192`,
`each-tool-offers-only-schema-versions-the-cloud-speaks@91d76824b72e`).

**Migration**: Nothing to migrate. A host that ran a release speaking
versions 1 to 3 kept each decided outcome's outbox item in its branch's
records, as "An outcome's outbox item stays until its delivery stands"
has it, so the branch's next round under a release that speaks 4
records that delivery. A store's other events stay as they were.
