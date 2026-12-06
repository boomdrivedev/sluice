# outcome-positions Specification

## Purpose
Numbers each branch's deliveries in one feed of weir's form, so a reader
of sluice's outcomes asks for those past the position it saved and keeps
its own place, and sluice holds a position only for a reader with no
storage of its own (`a-reader-keeps-its-own-position@d51065348f25`).

## Requirements

### Requirement: Each branch's deliveries are one numbered feed

Each branch's deliveries SHALL be one feed of weir's form: a delivery
SHALL take the next number in its branch's feed when the round records
it, from 1, and a number SHALL be neither taken twice nor skipped,
whatever leaves the live records. Each document that gives a `delivery`
SHALL give its `number`.

#### Scenario: Two outcomes on one branch

- **WHEN** submission 12 from `unit-a` lands on `main`, then submission
  13 from `unit-b` is blamed on `main`, and `sluice status 12 --json` and
  `sluice status 13 --json` run
- **THEN** 13's `delivery.number` is one more than 12's

#### Scenario: Feeds are numbered apart

- **WHEN** the first outcome decided on `bolt/x` is submission 14's
  conflict, after outcomes on `main`
- **THEN** 14's `delivery.number` is 1

### Requirement: sluice outcomes gives every delivery past a position

`sluice outcomes --after <position> --json`, run in a repository, SHALL
print one document holding `outcomes`, each delivery of each branch whose
number is past the position's number for that branch, in branch then
number order, and `position`, a list holding each branch with the number
of the last delivery of its feed that the read read. A branch the
position does not name SHALL be read from its feed's first delivery.

#### Scenario: A first read and the next

- **WHEN** submission 12 landed on `main` and 13 was blamed on `bolt/x`,
  `sluice outcomes --json` runs with no `--after`, then submission 14 is
  blamed on `main`, then `sluice outcomes --after '<position>' --json`
  runs with the `position` the first read gave
- **THEN** the first read gives 13 and 12, the second gives 14 alone, and
  each exits 0

#### Scenario: Nothing past the position

- **WHEN** `sluice outcomes --after '<position>' --json` runs with the
  `position` a read just gave, and nothing was decided since
- **THEN** it prints a document whose `outcomes` is `[]` and whose
  `position` is the one it was given, and exits 0

#### Scenario: A delivery whose submission is finished

- **WHEN** submission 12 landed on `main` and has moved to the finished
  records, and `sluice outcomes --json` runs with no `--after`
- **THEN** it gives 12's landing

### Requirement: Without --json, sluice outcomes prints notices and the position

Without `--json`, `sluice outcomes` SHALL print each delivery past the
position as its one-line notice, in branch then number order, then one
line `position:` followed by the position as the JSON text `--after`
takes.

#### Scenario: Two outcomes in text

- **WHEN** submission 12 landed on `main` and 13 was blamed on `bolt/x`,
  and `sluice outcomes` runs with no `--after`
- **THEN** it prints 13's notice, then 12's, then a line opening
  `position:`, and exits 0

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

### Requirement: A position that does not read is refused

A `--after` that is not a list of branches, each with a delivery number,
SHALL be refused naming `--after` and what it could not read, with the
error document every command prints, exit 2, and nothing read.

#### Scenario: A position that is no list

- **WHEN** `sluice outcomes --after 'main:4' --json` runs
- **THEN** it prints the error document naming `--after`, and exits 2

### Requirement: A branch that cannot be read keeps its place

When a branch's records cannot be read, `sluice outcomes` SHALL still
give the deliveries of every branch it could read, SHALL hold `unread`,
each with the branch and the reader's own words, SHALL give in
`position` the number it was given for that branch, and SHALL exit 3.

#### Scenario: One unreadable branch

- **WHEN** submission 12 landed on `main`, the records of `bolt/x` cannot
  be read, and `sluice outcomes --after '<position>' --json` runs with a
  position naming `bolt/x` at 4
- **THEN** it gives 12, holds `unread` naming `bolt/x`, gives `bolt/x` at
  4 in its `position`, and exits 3

### Requirement: sluice outcomes with no sluice host reads nothing

`sluice outcomes` SHALL start no `sluice host`. Where none answers, it
SHALL give nothing, SHALL say that no sluice host runs, and SHALL exit 3.

#### Scenario: No host

- **WHEN** no `sluice host` runs, and `sluice outcomes --json` runs
- **THEN** it says that no sluice host runs, exits 3, and starts none

### Requirement: sluice holds a position only for a reader with no storage of its own

For a worktree's branch and a pull request's `pull/<n>`, readers with no
storage of their own, sluice SHALL hold one position on each branch: the
number of the last delivery the reader confirmed there, moved forward
only. Each delivery naming a reader past its position, or every one
where none is held, SHALL be owed to it. sluice SHALL keep no list of
what a reader still owes.

#### Scenario: A later confirmation passes an earlier delivery

- **WHEN** worktree branch `unit-a` is owed submission 12's landing on
  `main` and, after it, submission 15's landing on `main`, and `sluice
  confirm 15:landed` runs in that worktree
- **THEN** `sluice inbox` there hands over neither 12 nor 15

#### Scenario: Positions are held apart on each branch

- **WHEN** `unit-a` is owed `12:landed` on `main` and `13:conflict` on
  `bolt/x`, and `sluice confirm 12:landed` runs in that worktree
- **THEN** `sluice inbox` there hands over 13's conflict alone

#### Scenario: A reader that never confirmed

- **WHEN** worktree branch `unit-b` has confirmed nothing, and was blamed
  for submission 20 on `main`
- **THEN** `sluice inbox` in that worktree hands over 20's blame
