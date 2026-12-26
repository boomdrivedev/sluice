## ADDED Requirements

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

## MODIFIED Requirements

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
