# Spec Delta

## MODIFIED Requirements

### Requirement: A take and a submission to the base never run at once

A branch that follows a base SHALL read its base's records itself,
before it takes the base in. A take of the base SHALL wait while a
submission of the branch is in the base's queue, and also where the
base's records cannot be read. A submission of the branch to its base
SHALL be refused while a take of the base into the branch is under test,
and the refusal SHALL name the take
(`a-branchs-submission-to-its-base-and-a-take-into-it-never-run-at-once@f166d61f3617`).

#### Scenario: The branch is being submitted

- **WHEN** `bolt/x` is in `main`'s queue, and `main` lands something
  else
- **THEN** the take of `main` into `bolt/x` waits until `bolt/x`'s
  submission has left `main`'s queue

#### Scenario: A take is open

- **WHEN** a take of `main` is open on `bolt/x` with its run started, and
  `bolt/x` is submitted to `main`
- **THEN** the submit is refused, and the refusal names the take

#### Scenario: The base cannot be read

- **WHEN** `bolt/x`'s host cannot read `main`'s records
- **THEN** the take waits, and nothing of it is formed
