## MODIFIED Requirements

### Requirement: A branch's status shows what is owed

`sluice status <branch>` SHALL show, after its queue, an `OWED` section
listing each reader with a delivery of the branch past that reader's
position in the delivery's store, owed or expired, the reader marked
`never confirmed` where no reader has ever confirmed under its name, and
under it each such delivery by key and submission, `owed` or `expired`
with the time it expires or expired, and each hand-over's way and time.
It SHALL show no such section where nothing is owed (51; S77).

#### Scenario: An expired blame of a removed worktree

- **WHEN** submission 13 from worktree branch `unit-b`, which never
  confirmed an outcome, was blamed on `main` and handed over by
  `notice`, its worktree was removed, and its span has passed
- **THEN** `sluice status main` shows `unit-b` marked `never
  confirmed`, and under it `13:failed` `expired` with its expiry and
  the hand-over by `notice`

#### Scenario: Nothing owed

- **WHEN** each reader's position in its store has reached each
  delivery of `main` naming it
- **THEN** `sluice status main` shows no `OWED` section

#### Scenario: A reader's later confirmation on another branch

- **WHEN** `unit-a` was blamed for submission 13 on `main`, and then
  confirmed a later delivery of `bolt/x` in the same store
- **THEN** `sluice status main` shows no `OWED` section
