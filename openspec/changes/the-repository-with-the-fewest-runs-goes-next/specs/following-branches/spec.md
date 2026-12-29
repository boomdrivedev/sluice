# Spec Delta

## MODIFIED Requirements

### Requirement: A take's runs are under the host's bound

A take's runs SHALL take room under the host's bound as any
combination's runs do, and wait for room where the bound is reached. A
take that sluice made and nobody waits for SHALL go last
(`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).

#### Scenario: A take at the host's bound

- **WHEN** the host has no room for a run, and `bolt/x` takes a landing on `main`
- **THEN** the take's combination is formed and its run waits for room, and the run starts once the host has room

## ADDED Requirements

### Requirement: A branch's own submission to its base is refused while a take of that base is under test

A submission to `<base>` whose work is a branch that follows `<base>`,
by name or from a worktree on the branch, SHALL be refused, exiting `2`
and writing nothing, while a take of `<base>` into the branch is under
test: from its run's start until it lands, is blamed, conflicts or is
withdrawn. The refusal SHALL name the take by number and state, and say
that the submission is taken once the take is decided
(`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).

#### Scenario: By name while the take is under test

- **WHEN** `bolt/x` follows `main`, take 5 of `main` is `testing` on `bolt/x` with its run started, and `sluice submit main --head bolt/x` runs
- **THEN** it exits `2` saying `refused: bolt/x takes main in as #5, testing: a submission of bolt/x to main is taken once #5 is decided`, and `main`'s records gain no submission

#### Scenario: From a worktree on the branch while the take is under test

- **WHEN** take 5 of `main` is `testing` on `bolt/x`, and `sluice submit main` runs in a worktree on `bolt/x`
- **THEN** it exits `2`, its refusal names `#5` as `testing`, and `main`'s records gain no submission

#### Scenario: The way on

- **WHEN** `sluice submit main --head bolt/x --json` runs while take 5 of `main` is under test on `bolt/x`
- **THEN** it exits `2` and prints `{"error":{"kind":"refused","message":"bolt/x takes main in as #5, testing: a submission of bolt/x to main is taken once #5 is decided","next":["sluice wait 5 --branch bolt/x","sluice status bolt/x"]}}`

#### Scenario: Taken once the take is decided

- **WHEN** take 5 of `main` lands on `bolt/x`, or conflicts there, and `sluice submit main --head bolt/x` then runs
- **THEN** the submission is taken into `main`'s queue

#### Scenario: A group that names a worktree on the branch

- **WHEN** take 5 of `main` is under test on `bolt/x`, and one `sluice submit main` names a worktree on `bolt/x` and a worktree on `unit/a`
- **THEN** the act exits `2`, its refusal names the worktree on `bolt/x` with `#5`, and `main`'s records gain no submission

#### Scenario: A branch that follows no base

- **WHEN** the policy at `bolt/x`'s revision gives `[branches."bolt/*"]` `follow_base = false`, `bolt/x` holds a queued submission by name of `main`, and `sluice submit main --head bolt/x` runs
- **THEN** the submission is taken into `main`'s queue

### Requirement: A take that only waits for room refuses no submission

A submission of a branch to its base, by name or from a worktree on the
branch, SHALL be taken while a take of the base into the branch is queued,
waits or is formed with no run of it started. The take SHALL then wait
behind the submission.

#### Scenario: The take is queued

- **WHEN** `bolt/x` follows `main`, take 5 of `main` is queued on `bolt/x`,
  and `sluice submit main --head bolt/x` runs
- **THEN** the submission is taken into `main`'s queue, and the next round
  of `bolt/x` leaves take 5 `waiting`, formed into no combination
  (`a_branch_is_taken_at_its_base_while_its_take_is_queued` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: The take is formed and the host is full

- **WHEN** take 5 is formed into a combination that waits for room, on a
  branch with signers or without, and `bolt/x` is submitted to `main`
- **THEN** the submission is taken, and the next round of `bolt/x` drops
  the combination and starts no run of it
  (`a_take_that_waits_for_room_refuses_no_submission` in
  `crates/sluice-core/src/step.rs`)

## REMOVED Requirements

### Requirement: A branch's own submission to its base is refused while a take of that base is open

**Reason**: A take that only waits for room refuses no submission
(`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).

**Migration**: "A branch's own submission to its base is refused while a
take of that base is under test" holds each scenario of it for a take whose
run started, and "A take that only waits for room refuses no submission"
gives the rest.
