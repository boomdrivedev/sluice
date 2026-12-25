## Purpose

Lets a branch whose own settings hold a fault get its mend, and says the
way out where no queue can land one.

## ADDED Requirements

### Requirement: A list that names a pool that is not there blames nobody and stops only its checks

Where the branch's own revision lists in `[runs_on]` a pool that the
policy does not have, sluice SHALL read that list without the pool and
go on with the branch. A check that is left no place SHALL run nowhere,
and its run SHALL stay open with nobody blamed. A check SHALL never run
in a place that the branch's own list does not name.

#### Scenario: One of two places is there

- **WHEN** `cli:dist` lists `forge` and `studio`, and the policy has
  `studio` alone
- **THEN** `cli:dist` runs in `studio`, and the status names `forge` as
  a pool that is not there

#### Scenario: No place is left

- **WHEN** `cli:dist` lists `forge` alone, and there is no such pool
- **THEN** `cli:dist` runs nowhere, and `main`'s other checks run

### Requirement: The mend of such a list can land

A submission that mends such a list SHALL be tested and land as any
other. Where a check left no place needs a result for it, the status and
the submission's wait SHALL say that no queue can land the mend, and
SHALL give the way out of a policy that does not parse.

#### Scenario: The change cannot alter the check

- **WHEN** `#1` changes only the list, and the landing's reading says
  that it cannot alter `cli:dist`
- **THEN** `#1` lands on its other checks, and the next combination runs
  `cli:dist` where the mended list says

#### Scenario: The check needs a result

- **WHEN** nothing covers `main`'s revision, so `cli:dist` needs a
  result and has no place
- **THEN** the status names the check, the list and the command that
  pushes the mend past the queue

### Requirement: A change is refused only for a fault that it brings

The settings check SHALL blame a submission only for a fault that its
change brings. Two patterns that match a branch equally closely, and
tasks that the runner cannot list, SHALL blame nobody where the branch's
own revision holds the same fault. The status SHALL name that fault. A
submission that mends it SHALL be tested.

#### Scenario: The branch holds the fault

- **WHEN** `main` has two patterns that match `bolt/x` equally, and `#1`
  leaves them
- **THEN** `#1` is not blamed, and the status names both patterns

#### Scenario: The change brings it

- **WHEN** `#2` adds the second pattern
- **THEN** `#2` is refused at its submit, and the refusal names both
  patterns

### Requirement: A policy that does not parse says the way out

Where the policy at a branch's own revision does not parse, sluice SHALL
refuse that branch alone. The refusal SHALL name the file and the line.
It SHALL say that no queue can land the mend, who may push the mend past
the queue, and the command for it.

#### Scenario: A push past the queue broke it

- **WHEN** line 12 of `.config/sluice.toml` on `main` does not parse
- **THEN** each command on `main` names the file, line 12, who may push
  the mend and the command, and `bolt/x` goes on
