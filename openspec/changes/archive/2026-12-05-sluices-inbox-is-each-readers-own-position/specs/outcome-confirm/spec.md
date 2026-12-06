# Spec Delta

## MODIFIED Requirements

### Requirement: sluice confirm confirms an outcome by its key

`sluice confirm <key>...`, run in a worktree, SHALL move the position of
the reader the key's delivery names, one the worktree reads as, as
`sluice inbox` reads them, forward to that delivery's number, on
whichever branch holds the key, making the reader's name known where it
was not. It SHALL print `confirmed <key>` with the outcome's submission,
branch and state, and exit 0 (51). An expired outcome SHALL be confirmed
as an owed one.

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

#### Scenario: Confirming a later delivery confirms the earlier

- **WHEN** `unit-a` is owed `12:landed` and, after it in `main`'s feed,
  `15:landed`, and `sluice confirm 15:landed` runs there
- **THEN** it exits 0, and `sluice inbox` there hands over neither 12
  nor 15

### Requirement: A second confirmation writes nothing

Where the reader's position is at or past the key's delivery, `sluice
confirm` SHALL write nothing, say where the position is, the number and
key of the delivery it stands at, and exit 0.

#### Scenario: Confirmed twice

- **WHEN** `unit-a` confirmed `12:landed`, and `sluice confirm 12:landed`
  runs there again
- **THEN** it says `unit-a`'s position on `main` stands at `12:landed`,
  writes nothing, and exits 0

#### Scenario: A delivery a later confirmation passed

- **WHEN** `unit-a` confirmed `15:landed`, which passed `12:landed` on
  `main`, and `sluice confirm 12:landed` runs there
- **THEN** it says `unit-a`'s position on `main` stands at `15:landed`,
  writes nothing, and exits 0

### Requirement: The operator confirms for an outcome's own reader

`sluice confirm <key> --as operator`, run anywhere in the repository,
SHALL move the position of the delivery's reader forward to its number
where that position is before it, and the branch's log SHALL name the
operator as who confirmed (S77).

#### Scenario: A removed worktree's blame

- **WHEN** worktree `unit-b` was removed before anyone collected
  submission 13's blame, and `sluice confirm 13:failed --as operator`
  runs in the main checkout
- **THEN** it exits 0, `sluice status main` shows nothing owed for 13,
  and `main`'s log holds a `confirmed` line for 13 whose `by` is
  `operator`
