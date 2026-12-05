# Spec Delta

## MODIFIED Requirements

### Requirement: sluice confirm confirms an outcome by its key

`sluice confirm <key>...`, run in a worktree, SHALL move the position of
the reader the key's outcome names, one the worktree reads as, as `sluice
inbox` reads them, to that outcome, on whichever branch holds the key,
by one `confirmed` line of that branch's log, making the reader's name
known where it was not. It SHALL print `confirmed <key>` with the
outcome's submission, branch and state, and exit 0 (51). An expired
outcome SHALL be confirmed as an owed one.

#### Scenario: A landing confirmed

- **WHEN** submission 12 from worktree branch `unit-a` landed on `main`
  and is owed, and `sluice confirm 12:landed` runs in that worktree
- **THEN** it prints a line naming `12:landed`, `#12`, `main` and
  `landed`, exits 0, and `sluice inbox` in that worktree then prints
  nothing of 12

#### Scenario: An expired blame confirmed

- **WHEN** submission 13's blame expired, owed to `unit-a`, and `sluice
  confirm 13:failed` runs in that worktree
- **THEN** it exits 0, and `sluice status main` shows nothing owed for
  13

#### Scenario: Two keys at once

- **WHEN** `unit-a` is owed `12:landed` on `main` and `15:conflict` on
  `bolt/x`, and `sluice confirm 12:landed 15:conflict` runs there
- **THEN** both are confirmed, each on its own branch, and it exits 0

#### Scenario: Confirming a later outcome confirms the earlier

- **WHEN** `unit-a` is owed `12:landed` and, after it, `15:landed`, both
  on `main`, and `sluice confirm 15:landed` runs there
- **THEN** it exits 0, `main`'s log holds one `confirmed` line, for 15,
  and `sluice inbox` there hands over neither 12 nor 15

### Requirement: A second confirmation writes nothing

Where the reader's position has passed the key's outcome, `sluice
confirm` SHALL write nothing, say when the reader's position passed it,
the time of the `confirmed` line that moved it there, and exit 0.

#### Scenario: Confirmed twice

- **WHEN** `unit-a` confirmed `12:landed` at `2026-11-08T10:40:12Z`,
  and `sluice confirm 12:landed` runs there again
- **THEN** it says `12:landed` was confirmed at `2026-11-08T10:40:12Z`,
  writes nothing, and exits 0

#### Scenario: An outcome a later confirmation passed

- **WHEN** `unit-a` confirmed `15:landed` at `2026-11-08T10:40:12Z`, which
  passed `12:landed` on `main`, and `sluice confirm 12:landed` runs there
- **THEN** it says `12:landed` was confirmed at `2026-11-08T10:40:12Z`,
  writes nothing, and exits 0

### Requirement: A key no branch holds is not found

A key that names no outcome on any branch SHALL be answered not found,
naming the key, with `sluice inbox` as the command that moves the reader
on, exit 1. Where a branch could not be read, it SHALL say which, in the
reader's own words, and exit 3, since whether the key is there is not
known (rule core.11).

#### Scenario: A key never recorded

- **WHEN** `sluice confirm 99:landed` runs where no branch's log decides
  submission 99 landed
- **THEN** it says no outcome is owed under `99:landed`, names `sluice
  inbox`, and exits 1

### Requirement: Another reader's outcome is refused

A key whose outcome's reader is none of the readers the worktree reads
as SHALL be refused, naming that reader, with `sluice confirm <key> --as
operator` as the command that moves the operator on, exit 2, and nothing
written.

#### Scenario: Another worktree's blame

- **WHEN** `13:failed` is owed to `unit-b`, and `sluice confirm
  13:failed` runs in the worktree on `unit-a`
- **THEN** it is refused naming `unit-b`, exits 2, and 13 stays owed

### Requirement: The operator confirms for an outcome's own reader

`sluice confirm <key> --as operator`, run anywhere in the repository,
SHALL move the position of the outcome's reader to it where that
position has not passed it, and the branch's log SHALL name the operator
as who confirmed (S77).

#### Scenario: A removed worktree's blame

- **WHEN** worktree `unit-b` was removed before anyone collected
  submission 13's blame, and `sluice confirm 13:failed --as operator`
  runs in the main checkout
- **THEN** it exits 0, `sluice status main` shows nothing owed for 13,
  and `main`'s log holds a `confirmed` line for 13 whose `by` is
  `operator`
