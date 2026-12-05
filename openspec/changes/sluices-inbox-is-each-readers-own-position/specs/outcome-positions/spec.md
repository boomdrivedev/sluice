# Spec Delta

## Purpose

Gives each outcome of a submission a position in its branch's log, so a
reader of sluice's outcomes asks for those after the position it saved
and keeps its own place, and sluice keeps a position only for a reader
with no storage of its own (`a-reader-keeps-its-own-position@d51065348f25`).

## ADDED Requirements

### Requirement: An outcome's position is the line of the log that decides it

Each landed, failed, conflicting or refused outcome SHALL have a
position: its branch, the branch's home, `here` or the remote's name,
and the number of the log line that decides it, counting that home's log
of the branch from 1. Outcomes that one line decides, as a landing of
several submissions, SHALL share its position.

#### Scenario: A landing's position

- **WHEN** submission 12 lands on `main`, kept in this host's own files,
  and its `landed` line is the 40th line of `main`'s log, and `sluice
  outcomes --json` runs
- **THEN** its element holds `position` with `branch` `main`, `home`
  `here` and `line` 40

#### Scenario: One landing of two submissions

- **WHEN** submissions 12 and 13 land on `main` together, by one `landed`
  line, and `sluice outcomes --json` runs
- **THEN** the elements of 12 and 13 hold the same `position`

### Requirement: sluice outcomes gives every outcome after a position

`sluice outcomes --after <position> --json`, run in a repository, SHALL
print one document holding `outcomes`, each outcome on each branch whose
line is after the position's line for that branch, in branch then line
order, and `position`, a list holding each branch, its home and the
number of the last line of its log that the read read. A branch the
position does not name SHALL be read from its first line.

#### Scenario: A first read and the next

- **WHEN** submission 12 landed on `main` and 13 was blamed on `bolt/x`,
  `sluice outcomes --json` runs with no `--after`, then submission 14 is
  blamed on `main`, then `sluice outcomes --after '<position>' --json`
  runs with the `position` the first read gave
- **THEN** the first read gives 12 and 13, and the second gives 14 alone,
  and each exits 0

#### Scenario: Nothing after the position

- **WHEN** `sluice outcomes --after '<position>' --json` runs with the
  `position` a read just gave, and nothing was decided since
- **THEN** it prints a document whose `outcomes` is `[]` and whose
  `position` is the one it was given, and exits 0

### Requirement: Without --json, sluice outcomes prints notices and the position

Without `--json`, `sluice outcomes` SHALL print each outcome after the
position as the one-line notice the round pushes for it, in branch then
line order, then one line `position:` followed by the position as the
JSON text `--after` takes.

#### Scenario: Two outcomes in text

- **WHEN** submission 12 landed on `main` and 13 was blamed on `bolt/x`,
  and `sluice outcomes` runs with no `--after`
- **THEN** it prints 13's notice, then 12's, then a line opening
  `position:`, and exits 0

### Requirement: Each outcome read by position is its submission's record

Each element of `outcomes` SHALL be the submission's record as `sluice
wait <id> --json` prints it, with its `notice`, its `key` `<id>:<outcome>`,
its `position`, and its `reader` where the outcome has one: the
worktree's branch it was submitted from, or `pull/<n>` for a pull
request's. A submission by name SHALL be given with no `reader`.

#### Scenario: A blame from a worktree

- **WHEN** submission 13 from worktree branch `unit-a` is blamed on `main`
  for `cli:test`, and `sluice outcomes --json` runs
- **THEN** its element holds `id` 13, `branch` `main`, `state` `failed`,
  `failed` holding `cli:test`, `key` `13:failed`, `reader` `unit-a`, a
  `notice` naming `#13`, and its `position`

#### Scenario: A landing by name

- **WHEN** submission 17, `bolt/x` submitted to `main` by name, lands, and
  `sluice outcomes --json` runs
- **THEN** its element holds `key` `17:landed` and no `reader`

### Requirement: A read by position changes nothing

`sluice outcomes` SHALL record no hand-over and no confirmation, SHALL
move no reader's position, and SHALL give the same outcomes each time it
is given the same position.

#### Scenario: Reading twice

- **WHEN** submission 12 from `unit-a` landed and is owed to `unit-a`, and
  `sluice outcomes --json` runs twice
- **THEN** both give 12, `main`'s log holds no `handed` and no
  `confirmed` line for 12, and `sluice inbox` in `unit-a`'s worktree then
  hands 12 over

### Requirement: A position from a home the branch has left starts the current home

Where a position names, for a branch, a home other than the branch's
current one, the read SHALL read the current home's log of the branch
from its first line.

#### Scenario: A branch carried to its remote

- **WHEN** a reader's position names `bolt/x` in `here` at line 30, and
  `bolt/x`'s queue was since carried to `origin`, whose log of `bolt/x`
  holds the blame of submission 53 at its line 2
- **THEN** `sluice outcomes --after '<position>' --json` gives 53's blame,
  and its `position` names `bolt/x` in `origin`

### Requirement: A position that does not read is refused

A `--after` that is not a list of branches, each with its home and a
line number, SHALL be refused naming `--after` and what it could not
read, with the error document every command prints, exit 2, and nothing
read.

#### Scenario: A position that is no list

- **WHEN** `sluice outcomes --after 'main:40' --json` runs
- **THEN** it prints the error document naming `--after`, and exits 2

### Requirement: A branch that cannot be read keeps its place

When a branch's records cannot be read, `sluice outcomes` SHALL still
give the outcomes of every branch it could read, SHALL hold `unread`,
each with the branch and the reader's own words, SHALL give in
`position` the line it was given for that branch, and SHALL exit 3.

#### Scenario: One unreadable branch

- **WHEN** submission 12 landed on `main`, the records of `bolt/x` cannot
  be read, and `sluice outcomes --after '<position>' --json` runs with a
  position naming `bolt/x` at line 30
- **THEN** it gives 12, holds `unread` naming `bolt/x`, gives `bolt/x` at
  line 30 in its `position`, and exits 3

### Requirement: sluice outcomes with no sluice host reads nothing

`sluice outcomes` SHALL start no `sluice host`. Where none answers, it
SHALL give nothing, SHALL say that no sluice host runs, and SHALL exit 3.

#### Scenario: No host

- **WHEN** no `sluice host` runs, and `sluice outcomes --json` runs
- **THEN** it says that no sluice host runs, exits 3, and starts none

### Requirement: sluice keeps a position only for a reader with no storage of its own

For a worktree's branch and a pull request's `pull/<n>`, readers with no
storage of their own, sluice SHALL keep one position on each branch: the
furthest outcome that a `confirmed` line of that branch's log names for
the reader. A reader with no such line SHALL have none there, and each
of its outcomes on that branch lies after it. sluice SHALL keep no list
of what a reader still owes.

#### Scenario: A later confirmation passes an earlier outcome

- **WHEN** worktree branch `unit-a` is owed submission 12's landing on
  `main` and, after it, submission 15's landing on `main`, and `sluice
  confirm 15:landed` runs in that worktree
- **THEN** `sluice inbox` there hands over neither 12 nor 15

#### Scenario: Positions are kept apart on each branch

- **WHEN** `unit-a` is owed `12:landed` on `main` and `13:conflict` on
  `bolt/x`, and `sluice confirm 12:landed` runs in that worktree
- **THEN** `sluice inbox` there hands over 13's conflict alone

#### Scenario: A reader that never confirmed

- **WHEN** worktree branch `unit-b` has confirmed nothing, and was blamed
  for submission 20 on `main`
- **THEN** `sluice inbox` in that worktree hands over 20's blame
