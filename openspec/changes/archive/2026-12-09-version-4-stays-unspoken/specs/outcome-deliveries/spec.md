## MODIFIED Requirements

### Requirement: A decided outcome is recorded once as a delivery

When a round decides a submission landed, blamed or in conflict, and
sluice speaks version 4, `sluice host` SHALL record one `v4.Delivery`
in the store of the submission's drive by `weir-delivery`'s `record`:
its key `<repository>:<branch>:<id>:<outcome>`, the outcome `landed`,
`failed` or `conflict`; one reader, `<repository>:<worktree branch>`;
the notice as its message; recorded at the round's time, expiring after
the host's span. A round run again SHALL record nothing more under that
key.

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

## ADDED Requirements

### Requirement: A delivery is recorded only where sluice speaks version 4

`sluice host` SHALL commit each delivery event as it commits each event
of a store, against the versions that sluice gives as spoken, which name
only what boomdrive-cloud's pin on main marks spoken. Where they do not
name 4, the commit SHALL fail naming version 4, the store SHALL hold
nothing of it, and the outcome's outbox item SHALL stay. A wait SHALL
still report the submission's outcome.

#### Scenario: A landing while sluice does not speak version 4

- **WHEN** the versions that sluice gives as spoken do not name 4, and
  submission 12 from worktree branch `unit-a`, submitted with no drive,
  lands on `main`
- **THEN** `sluice wait 12` reports its landing; the host's log names
  `sluice_local`, #12 and version 4; `sluice_local` holds no version 4
  event; `sluice status 12 --json` gives no `delivery`; and `sluice inbox
  --json` in `unit-a`'s worktree gives no outcome

#### Scenario: An add to a store that does not speak version 4

- **WHEN** a store that speaks versions 1 to 3 is given a `v4.Delivery`
  and its `v4.Handover` in one add
- **THEN** the add fails naming the store and version 4, and the store
  holds neither
