# outcome-deliveries Specification

## Purpose
Records each decided outcome of a submission from a worktree or a pull
request as one weir delivery in the store, keyed `<id>:<outcome>` and
owed to the submission's work until that reader
confirms it, in a store that passes weir's pack and lets go of nothing
but a done delivery (51; weir 100 to 113; rule core.52).

## Requirements

### Requirement: A pull request's outcome is owed to the request

A submission intake took in from a pull request SHALL have its
delivery's reader be the request as sluice names it, `pull/<n>`, under
its repository, `<repository>:pull/<n>` (51, 124, C.5).

#### Scenario: A request is blamed

- **WHEN** submission 20 of `o/r`, intake's of pull request 41, is
  blamed on `main` for `cli:test`
- **THEN** its delivery is under `o/r:main:20:failed` with readers
  `["o/r:pull/41"]`, and `sluice status 20 --json` gives its `delivery`
  with `key` `20:failed` and `reader` `pull/41`

### Requirement: A submission by name and a withdrawal record no delivery

The round SHALL record no delivery for a submission by name, whatever
its outcome, and none for a withdrawal (124; rule core.50).

#### Scenario: A blame by name

- **WHEN** submission 32 of `o/r`, `bolt/x` by name, is blamed on
  `main`
- **THEN** no store holds a delivery under `o/r:main:32:failed`, and
  `sluice status 32 --json` gives no `delivery`

#### Scenario: A resubmission withdraws the earlier

- **WHEN** worktree branch `unit-a` submits again, which withdraws its
  queued submission 14
- **THEN** no store holds a delivery of 14

### Requirement: A resubmission confirms the outcome it withdraws

When a submit from a worktree withdraws that worktree's earlier
submission that was blamed or in conflict, `sluice host` SHALL commit,
once the submit's write stands, that reader's confirmation of that
submission's delivery, since the reader acted on it by submitting again
(5, 67), and SHALL say it on its log naming `resubmission` as who
confirmed. A commit that fails SHALL be said on its log, and SHALL leave
the outcome owed.

#### Scenario: A blame resubmitted

- **WHEN** submission 14 from `unit-a` was blamed and is owed, and
  `unit-a` submits again, which withdraws 14
- **THEN** 14's `delivery` is `done` with its `confirmed` time, and the
  host's log names `14:failed`, `unit-a` and `resubmission`

### Requirement: The host sets an outcome's span

The span an outcome is owed before it expires SHALL be the host's
`[deliveries] expire_after`, a duration such as `"168h"` or `"90m"`,
and 168 hours where it is unset, fixed by the host whose round records
the delivery. A value that is not such a duration, or is under one
second, SHALL be refused naming `[deliveries] expire_after` (weir 104).

#### Scenario: A day's span

- **WHEN** the host's settings hold `[deliveries]` with `expire_after =
  "24h"`, and submission 12 lands
- **THEN** its delivery's `expires_at` is 24 hours after its
  `recorded_at`

#### Scenario: A span that does not read

- **WHEN** the host's settings hold `expire_after = "a week"`
- **THEN** sluice refuses its settings, naming `[deliveries]
  expire_after`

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

### Requirement: A store's deliveries are taken one act at a time

`sluice host` SHALL take the deliveries of each store one act at a
time: a read of the store's delivery events, weir's call on them and
the commit of what it gives, for a round's record and push, a command's
hand-over, a confirmation, and a read that hands over what it read.

#### Scenario: Two confirmations at once

- **WHEN** `unit-a` is owed `12:landed` and, after it, `15:landed`, and
  `sluice confirm 15:landed` and `sluice confirm 12:landed` run in that
  worktree at the same time
- **THEN** `sluice inbox` there then hands over neither 12 nor 15

### Requirement: A store's deliveries pass weir's pack

The deliveries of a drive's store SHALL pass every delivery case of
weir's pack, run through a fresh store for each case: the store that
`sluice host` opens, and the fakes' store that the conformance suite
runs on (weir 112, 113; S25).

#### Scenario: The pack's cases through a drive's store

- **WHEN** `weir_pack::conform_deliveries` runs the embedded pack's
  delivery cases through the deliveries of a fresh drive's store
- **THEN** every case passes

#### Scenario: The pack's cases through the fakes' store

- **WHEN** `weir_pack::conform_deliveries` runs the embedded pack's
  delivery cases through the deliveries of a fresh store of the fakes
- **THEN** every case passes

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
