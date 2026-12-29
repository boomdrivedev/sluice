# Spec Delta

## ADDED Requirements

### Requirement: The policy of the workflow's own commit says whose a pushed file is

The sign job SHALL push a file only where its key is borne out by the
combination's tree under the task runner of the policy at `GITHUB_SHA`,
beside that of the policy at the run's base. A file that either refuses
SHALL be left out with its result, and named with why.

#### Scenario: A branch that names a runner which proves every key

- **WHEN** the policy of the branch `x` names the command runner, that of
  `main` at `GITHUB_SHA` names moon, and a run of `x` leaves a file under a
  key that moon does not bear out
- **THEN** the sign job neither pushes the file nor signs its result, and
  its log says why
