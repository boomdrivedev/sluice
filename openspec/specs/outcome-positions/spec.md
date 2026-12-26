# outcome-positions Specification

## Purpose
Numbers the deliveries in one feed of weir's form, so a reader
of sluice's outcomes asks for those past the position it saved and keeps
its own place, and sluice holds a position only for a reader with no
storage of its own (`a-reader-keeps-its-own-position@d51065348f25`).

## Requirements

### Requirement: sluice outcomes gives every delivery past a position

`sluice outcomes --drive <id> --after <number> --json`, run in a
repository, SHALL print one document holding `outcomes`, each delivery
of the repository's branches in the store of drive `<id>`, `local`
where `--drive` is not given, whose number is past `<number>`, in the
store's order; and `position`, the number of the last of that store's
delivery events the read read, or `<number>` where none lies past it. With no
`--after`, it SHALL read from the store's first event.

#### Scenario: A first read and the next

- **WHEN** submission 12 landed on `main` and 13 was blamed on `bolt/x`,
  both with no drive, `sluice outcomes --json` runs with no `--after`,
  then submission 14 is blamed on `main`, then `sluice outcomes --after
  <position> --json` runs with the `position` the first read gave
- **THEN** the first read gives 12 and 13, the second gives 14 alone,
  and each exits 0

#### Scenario: Nothing past the position

- **WHEN** `sluice outcomes --after <position> --json` runs with the
  `position` a read just gave, and nothing was decided since
- **THEN** it prints a document whose `outcomes` is `[]` and whose
  `position` is the one it was given, and exits 0

#### Scenario: A delivery whose submission is finished

- **WHEN** submission 12 landed on `main` and has moved to the finished
  records, and `sluice outcomes --json` runs with no `--after`
- **THEN** it gives 12's landing

#### Scenario: Another repository's outcomes

- **WHEN** submission 12 of repository `o/r` and submission 3 of
  repository `o/s` landed with no drive on one host, and `sluice
  outcomes --json` runs in `o/r`
- **THEN** it gives 12's landing and nothing of `o/s`

#### Scenario: A drive's own store

- **WHEN** submission 12 landed with `--drive d1` and 13 landed with no
  drive, and `sluice outcomes --drive d1 --json` runs
- **THEN** it gives 12's landing alone

### Requirement: Without --json, sluice outcomes prints notices and the position

Without `--json`, `sluice outcomes` SHALL print each delivery past the
position as its one-line notice, in the store's order, then one line
`position:` followed by the number that `--after` takes.

#### Scenario: Two outcomes in text

- **WHEN** submission 12 landed on `main` and then 13 was blamed on
  `bolt/x`, and `sluice outcomes` runs with no `--after`
- **THEN** it prints 12's notice, then 13's, then a line opening
  `position:` followed by a number, and exits 0

### Requirement: Each delivery read past a position is its submission's record

Each element of `outcomes` SHALL be the submission's record as `sluice
wait <id> --json` prints it, with its `notice` and its `delivery`, which
names its `key`, its `reader` and its `number`.

#### Scenario: A blame from a worktree

- **WHEN** submission 13 from worktree branch `unit-a` is blamed on `main`
  for `cli:test`, and `sluice outcomes --json` runs
- **THEN** its element holds `id` 13, `branch` `main`, `state` `failed`,
  `failed` holding `cli:test`, a `notice` naming `#13`, and a `delivery`
  with `key` `13:failed`, `reader` `unit-a` and its `number`

### Requirement: A read past a position moves nothing

`sluice outcomes` SHALL record no hand-over and no confirmation, SHALL
hold no position for its reader, and SHALL move no position sluice holds.
It SHALL give the same deliveries each time it is given the same
position.

#### Scenario: Reading twice

- **WHEN** submission 12 from `unit-a` landed and is owed to `unit-a`, and
  `sluice outcomes --json` runs twice
- **THEN** both give 12, 12's `delivery` holds no hand-over and stays
  `owed`, and `sluice inbox` in `unit-a`'s worktree then hands 12 over

### Requirement: A branch that cannot be read keeps its place

When the records of a delivery's branch cannot be read, `sluice
outcomes` SHALL still give each delivery whose branch it could read,
SHALL hold `unread`, each with the branch and the reader's own words,
SHALL give as `position` the number just before the first delivery it
could not read, so a later read gives that delivery again, and SHALL
exit 3.

#### Scenario: One unreadable branch

- **WHEN** submission 12 landed on `main`, then submission 14 was blamed
  on `bolt/x`, the records of `bolt/x` then cannot be read, and `sluice
  outcomes --json` runs with no `--after`
- **THEN** it gives 12, holds `unread` naming `bolt/x`, gives as
  `position` a number at or past 12's and before 14's, and exits 3

### Requirement: sluice outcomes with no sluice host reads nothing

`sluice outcomes` SHALL start no `sluice host`. Where none answers, it
SHALL give nothing, SHALL say that no sluice host runs, and SHALL exit 3.

#### Scenario: No host

- **WHEN** no `sluice host` runs, and `sluice outcomes --json` runs
- **THEN** it says that no sluice host runs, exits 3, and starts none

### Requirement: sluice holds one position in each store for a reader with no storage of its own

For a worktree's branch and a pull request's `pull/<n>`, readers with no
storage of their own, sluice SHALL hold one position in each store for
the deliveries that each host made: the number of the last one that the
reader confirmed, moved forward only, whatever its branch. Each delivery
to the reader past its position for that host, or every one where none
is held, SHALL be owed to it
(`a-reader-keeps-its-own-position@a8917cf2f18c`). sluice SHALL keep no
list of what a reader still owes.

#### Scenario: A later confirmation passes an earlier delivery

- **WHEN** worktree branch `unit-a` is owed submission 12's landing on
  `main` and, after it, submission 15's landing on `main`, and `sluice
  confirm 15:landed` runs in that worktree
- **THEN** `sluice inbox` there hands over neither 12 nor 15

#### Scenario: A confirmation passes an earlier delivery of another branch

- **WHEN** `unit-a` is owed `13:conflict` on `bolt/x` and, after it in
  the same store, `12:landed` on `main`, and `sluice confirm 12:landed`
  runs in that worktree
- **THEN** `sluice inbox` there hands over nothing

#### Scenario: A later delivery of another branch stays owed

- **WHEN** `unit-a` is owed `12:landed` on `main` and, after it in the
  same store, `13:conflict` on `bolt/x`, and `sluice confirm 12:landed`
  runs in that worktree
- **THEN** `sluice inbox` there hands over 13's conflict alone

#### Scenario: Positions are held apart in each store

- **WHEN** `unit-a` is owed `12:landed`, submitted with `--drive d1`,
  and after it `13:conflict`, submitted with no drive, and `sluice
  confirm 13:conflict` runs in that worktree
- **THEN** `sluice inbox` there hands over 12's landing alone

#### Scenario: A reader that never confirmed

- **WHEN** worktree branch `unit-b` has confirmed nothing, and was
  blamed for submission 20 on `main`
- **THEN** `sluice inbox` in that worktree hands over 20's blame

#### Scenario: An earlier delivery of another host

- **WHEN** `unit-a` is owed `12:landed`, which host `box` made, and
  after it `15:landed`, which host `studio` made, and confirms
  `15:landed`
- **THEN** `sluice inbox` in its worktree still hands 12's landing over

### Requirement: A position that is not a number is refused

A `--after` that is not a whole number, or a `--drive` that is not of a
drive's form, SHALL be refused naming the option and what it could not
read, with the error document every command prints, exit 2, and nothing
read.

#### Scenario: A position that is no number

- **WHEN** `sluice outcomes --after 'main:4' --json` runs
- **THEN** it prints the error document naming `--after`, and exits 2

#### Scenario: A position of the old form

- **WHEN** `sluice outcomes --after '[{"branch":"main","number":4}]'
  --json` runs
- **THEN** it prints the error document naming `--after`, and exits 2

### Requirement: A delivery's number is its place in its store's order

A delivery's number SHALL be the number its store gives its event in
the store's settled order. sluice SHALL number no delivery by a feed or
a counter of its own. Each document that gives a `delivery` SHALL give
its `number`, and the number SHALL not change when `sluice host`
starts again.

#### Scenario: Two outcomes of two branches

- **WHEN** submission 12 from `unit-a` lands on `main`, then submission
  14 from `unit-b` is blamed on `bolt/x`, both with no drive, and
  `sluice status 12 --json` and `sluice status 14 --json` run
- **THEN** 14's `delivery.number` is greater than 12's

#### Scenario: A number after a restart

- **WHEN** submission 12 lands, `sluice status 12 --json` runs,
  `sluice host` stops and starts again, and `sluice status 12 --json`
  runs again
- **THEN** both give the same `delivery.number`

### Requirement: A drive with no store here reads as empty

`sluice outcomes --drive <id>` for a drive of which this host keeps no
store SHALL give `outcomes` `[]` and `position` as it was given, and
exit 0. Where the drive's store cannot be opened, it SHALL give nothing,
say the store and why, give `position` as it was given, and exit 3.

#### Scenario: A drive never used here

- **WHEN** no submission on this host named the drive `d9`, and `sluice
  outcomes --drive d9 --after 4 --json` runs
- **THEN** it prints a document whose `outcomes` is `[]` and whose
  `position` is 4, and exits 0

### Requirement: A read past a position gives settled numbers alone

`sluice outcomes` SHALL give a delivery only once its store has settled
its number, so that no delivery comes later under a number that a reader
has passed.

#### Scenario: A delivery the cloud has not ordered yet

- **WHEN** a delivery of `d1`, whose store syncs, is committed on this
  host and the cloud has not ordered it yet, and `sluice outcomes
  --drive d1 --json` runs
- **THEN** the delivery is not in `outcomes`, `position` is before it,
  and a read from that `position` gives it once the cloud ordered it
  (`an_outcome_is_given_after_a_position_once_its_number_is_settled` in
  `crates/sluice-conformance/tests/conformance/deliveries.rs`)
