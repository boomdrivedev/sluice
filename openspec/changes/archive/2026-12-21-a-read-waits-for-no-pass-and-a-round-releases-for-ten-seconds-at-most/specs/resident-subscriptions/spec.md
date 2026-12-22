# Spec Delta

## MODIFIED Requirements

### Requirement: Many asks of one read make one read in flight

For each repository, `sluice host` SHALL have at most one read in flight of each kind. The kinds are a folder's resolution, a reading of the repository, the read of the state that a change wrote, and each read with the same request. An ask that comes while its read is in flight SHALL join that read. An ask that comes after a command told of a change SHALL be answered from a read begun after that change. (`one-read-in-flight@46e5af6765be`)

#### Scenario: Ten statuses at one time

- **WHEN** `sluice host` read the repository within its tick, and ten `sluice status main --json` run at one time
- **THEN** each prints the same queue, and `sluice host` read `main`'s queue one time for them

#### Scenario: Twenty statuses during a reading

- **WHEN** a reading of the repository is in flight, a command told of a change, and twenty `sluice status main` run within the reading's time
- **THEN** one read of the state follows the change, the twenty are answered after it and before the reading ends, and no reading starts for those statuses

#### Scenario: A subscription and a status of one repository

- **WHEN** a subscription serves a worktree, and `sluice status main` runs in another worktree of the same repository while a reading is in flight
- **THEN** the status is answered without waiting for that reading, and no other reading starts for it
