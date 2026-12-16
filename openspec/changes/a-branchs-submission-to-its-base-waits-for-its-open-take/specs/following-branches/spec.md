## ADDED Requirements

### Requirement: A branch's own submission to its base is refused while a take of that base is open

A submission to `<base>` whose work is a branch that follows `<base>`,
by name or from a worktree on the branch, SHALL be refused, exiting `2`
and writing nothing, while the branch holds a take of `<base>` that has
not landed, failed, conflicted or been withdrawn. The refusal SHALL name
each such take by its number and its state, and say that a submission
of the branch to `<base>` is taken once the take is decided.

#### Scenario: By name while a take is queued

- **WHEN** `bolt/x` follows `main`, a landing on `main` was taken into `bolt/x` as submission 5, still `queued`, and `sluice submit main --head bolt/x` runs
- **THEN** it exits `2` saying `refused: bolt/x takes main in as #5, queued: a submission of bolt/x to main is taken once #5 is decided`, and `main`'s records gain no submission

#### Scenario: From a worktree on the branch while the take is under test

- **WHEN** take 5 of `main` is `testing` on `bolt/x`, and `sluice submit main` runs in a worktree on `bolt/x`
- **THEN** it exits `2`, its refusal names `#5` as `testing`, and `main`'s records gain no submission

#### Scenario: The way on

- **WHEN** `sluice submit main --head bolt/x --json` runs while take 5 of `main` is queued on `bolt/x`
- **THEN** it exits `2` and prints `{"error":{"kind":"refused","message":"bolt/x takes main in as #5, queued: a submission of bolt/x to main is taken once #5 is decided","next":["sluice wait 5 --branch bolt/x","sluice status bolt/x"]}}`

#### Scenario: Taken once the take is decided

- **WHEN** take 5 of `main` lands on `bolt/x`, or conflicts there, and `sluice submit main --head bolt/x` then runs
- **THEN** the submission is taken into `main`'s queue

#### Scenario: A group that names a worktree on the branch

- **WHEN** take 5 of `main` is open on `bolt/x`, and one `sluice submit main` names a worktree on `bolt/x` and a worktree on `unit/a`
- **THEN** the act exits `2`, its refusal names the worktree on `bolt/x` with `#5`, and `main`'s records gain no submission

#### Scenario: A branch that follows no base

- **WHEN** the policy at `bolt/x`'s revision gives `[branches."bolt/*"]` `follow_base = false`, `bolt/x` holds a queued submission by name of `main`, and `sluice submit main --head bolt/x` runs
- **THEN** the submission is taken into `main`'s queue

### Requirement: A resubmission the take waits behind is taken

Where the branch's own submission to `<base>` is in `<base>`'s queue, a
submission of the branch that replaces it SHALL be taken as any
resubmission is, whatever takes of `<base>` the branch holds: those
takes wait behind the branch's own submission, and SHALL go on waiting
behind the one that replaces it.

#### Scenario: A new head while the take waits

- **WHEN** submission 9, `bolt/x` by name, is under test on `main`, `bolt/x`'s take of `main` waits behind it, and `sluice submit main --head bolt/x` runs at a new revision of `bolt/x`
- **THEN** the submission is taken, 9 is withdrawn `by` `resubmission`, and the next round of `bolt/x` leaves the take `waiting`, formed into no combination
