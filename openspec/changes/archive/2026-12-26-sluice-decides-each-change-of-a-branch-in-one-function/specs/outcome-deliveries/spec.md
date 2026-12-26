## RENAMED Requirements

- FROM: `### Requirement: An outcome's outbox item stays until its delivery stands`
- TO: `### Requirement: An outcome is owed until its delivery stands`

## ADDED Requirements

### Requirement: Each decided outcome is one delivery

Once the decision that a submission landed, was blamed or conflicts
stands, `sluice host` SHALL record one `v4.Delivery` in the store of the
submission's drive by `weir-delivery`'s `record`: its key
`<repository>:<branch>:<id>:<outcome>`, the outcome `landed`, `failed`
or `conflict`; one reader, `<repository>:<worktree branch>`; the notice
as its message; recorded at the round's time, expiring after the host's
span. A round run again SHALL record nothing more under that key.

#### Scenario: Two spellings of one repository

- **WHEN** one clone of `o/r` recorded the landing of submission 12, and
  another clone, whose origin is spelled `O/R`, leads next
- **THEN** the store holds one `v4.Delivery` for it, and the inbox of
  either clone shows it

#### Scenario: A landing from a worktree

- **WHEN** submission 12 of repository `o/r`, submitted with no drive
  from worktree branch `unit-a`, lands on `main` as `abc1234` on a host
  with no `[deliveries]` setting
- **THEN** the store `sluice_local` holds one `v4.Delivery` with key
  `o/r:main:12:landed`, readers `["o/r:unit-a"]`, message `[sluice] #12
  landed on main as abc1234.`, and `expires_at` 168 hours after its
  `recorded_at`

#### Scenario: A stop after the decision

- **WHEN** `sluice host` stops after the decision that submission 13 is
  blamed stands and before its delivery does, and `sluice step main`
  then runs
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
  `<repository>:main:12:landed`, and `sluice status 12 --json` gives its
  `delivery` with the same `number` before the restart and after it

### Requirement: A branch's records hold no delivery

sluice SHALL write no delivery, hand-over, confirmation, known name,
position or feed number in a branch's records or its log, and SHALL read
none from them.

#### Scenario: A branch's records after a confirmed landing

- **WHEN** submission 12 from `unit-a` lands on `main`, `sluice confirm
  12:landed` runs in that worktree, and a later round moves 12 to the
  finished records
- **THEN** `main`'s records hold no delivery, `main`'s log holds no
  `handed` and no `confirmed` line, and `sluice status 12 --json` gives
  its `delivery` with `state` `done`

## MODIFIED Requirements

### Requirement: An outcome is owed until its delivery stands

An outcome SHALL be owed from the decision that made it until its
delivery stands in the store of the submission's drive. sluice SHALL
read what is owed from the branch's records and the store, and keep no
list of it. A commit of the delivery that fails SHALL be said on the
host's log, naming the store and the submission, and tried again each
minute. However many are owed, none SHALL be dropped
(`an-outcomes-outbox-item-stays-until-its-delivery-stands@39964fa5efea`).

#### Scenario: A store that cannot be written, then can

- **WHEN** the folder of `sluice_local` cannot be written, submission 12
  from `unit-a` lands on `main`, whose records are in another drive's
  store, and the folder is then made writable
- **THEN** the host's log names `sluice_local` and #12, the store then
  holds one `v4.Delivery` under `o/r:main:12:landed`, and `sluice inbox`
  in `unit-a`'s worktree hands 12's landing over

## REMOVED Requirements

### Requirement: A decided outcome is recorded once as a delivery

**Reason**: "Each decided outcome is one delivery" states it for a
branch's records as they are, without the scenarios that they made
untrue.

**Migration**: Read "Each decided outcome is one delivery" in this spec.

### Requirement: No delivery is kept in a branch's records

**Reason**: "A branch's records hold no delivery" states it for a
branch's records as they are, without the scenarios that they made
untrue.

**Migration**: Read "A branch's records hold no delivery" in this spec.
