## MODIFIED Requirements

### Requirement: sluice confirm confirms an outcome by its key

`sluice confirm <key>...`, run in a worktree, SHALL commit, in the store
of the key's delivery, a confirmation by its reader, one the worktree
reads as. It SHALL move that reader's position for the host that made
the delivery forward to it, and make its name known. A key is
`<id>:<outcome>` as a notice names it, of the worktree's repository. It
SHALL print `confirmed <key>` with the outcome's submission, branch and
state, and exit 0 (51). An expired outcome SHALL be confirmed as an owed
one.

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
- **THEN** both are confirmed, and it exits 0

#### Scenario: Confirming a later delivery confirms the earlier

- **WHEN** `unit-a` is owed `12:landed` and, after it in the store,
  `15:landed`, both made by one host, and `sluice confirm 15:landed`
  runs there
- **THEN** it exits 0, and `sluice inbox` there hands over neither 12
  nor 15

### Requirement: A second confirmation writes nothing

Where the reader's position is at or past the key's delivery, `sluice
confirm` SHALL write nothing, say where the position is, the key of the
delivery it stands at and its branch, and exit 0.

#### Scenario: Confirmed twice

- **WHEN** `unit-a` confirmed `12:landed` on `main`, and `sluice confirm
  12:landed` runs there again
- **THEN** it says `unit-a`'s position stands at `12:landed` on `main`,
  writes nothing, and exits 0

#### Scenario: A delivery a later confirmation passed

- **WHEN** `unit-a` confirmed `15:landed`, which passed `12:landed` of
  the same host in the store, and `sluice confirm 12:landed` runs there
- **THEN** it says `unit-a`'s position stands at `15:landed`, writes
  nothing, and exits 0
