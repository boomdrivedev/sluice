# Spec Delta

## ADDED Requirements

### Requirement: A replay says its key passed only where its check may not run

Where a replay's key ran on the run's system only under signers that the
branch counts and the check's `[runs_on]` does not admit, the replay
SHALL be unproven, and its why SHALL be `no result of its key is signed
by a signer its [runs_on] admits`.

#### Scenario: A pass from outside the pool

- **WHEN** `[runs_on]` keeps `a:test` to the pool `studio`, and a run on
  `studio` replays `a:test`, whose key only `sessions`, which the branch
  trusts, passed on that system
- **THEN** the log's `unproven` line names `a:test` with its key and
  `no result of its key is signed by a signer its [runs_on] admits`

#### Scenario: A signer the branch does not trust

- **WHEN** the same key was passed only under a signer the branch does
  not trust
- **THEN** its why stays `no result of its key is signed by a signer the
  branch counts`
