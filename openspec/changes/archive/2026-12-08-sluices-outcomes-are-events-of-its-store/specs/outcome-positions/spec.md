## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: sluice holds one position in each store for a reader with no storage of its own

For a worktree's branch and a pull request's `pull/<n>`, readers with no
storage of their own, sluice SHALL hold one position in each store: the
number of the last delivery the reader confirmed there, moved forward
only, whatever that delivery's branch. Each delivery naming the reader
past its position in its store, or every one where none is held, SHALL
be owed to it. sluice SHALL keep no list of what a reader still owes.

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

- **WHEN** worktree branch `unit-b` has confirmed nothing, and was blamed
  for submission 20 on `main`
- **THEN** `sluice inbox` in that worktree hands over 20's blame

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

## REMOVED Requirements

### Requirement: Each branch's deliveries are one numbered feed

**Reason**: Superseded by `sluices-outcomes-are-events-of-its-store@585ed9de9fae`:
a delivery is numbered by its store's order, and no branch keeps a
feed.

**Migration**: A reader that saved a position of branches and numbers
reads again from the store's first event with no `--after`, and saves
the one number that read gives.

### Requirement: A position that does not read is refused

**Reason**: A position is one number of a store's order, not a list of
branches; "A position that is not a number is refused" holds its
refusal.

**Migration**: Give `--after` the number a read's `position` gave.

### Requirement: sluice holds a position only for a reader with no storage of its own

**Reason**: A reader's position is one place in each store, not one on
each branch (`a-reader-keeps-its-own-position@17a93cd4be84`); "sluice
holds one position in each store for a reader with no storage of its
own" holds it.

**Migration**: None.
