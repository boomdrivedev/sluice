## MODIFIED Requirements

### Requirement: The host's count is kept in the host process

sluice's host process SHALL keep the host's count, each run started, each
room held and each run waiting, and no other process of this sluice SHALL
decide whether a run may start (71, 135). A running check SHALL also be
recorded in the host's state, never in a branch's records, so the next
host process counts runs that outlived the last. A record whose run
ended, or whose room was given back unstarted, SHALL count for nothing
(core.11, core.18).

#### Scenario: A killed run frees its part of the bound

- **WHEN** a submission's run's supervisor is killed with its record left
  in the host's state
- **THEN** the host process counts it no longer and may start a run in
  its stead

#### Scenario: A finished run waiting for its result to be read

- **WHEN** a submission's run has ended and its round has not yet read its
  result
- **THEN** it does not count against the bound

#### Scenario: A run that outlived the host process

- **WHEN** the bound is one, a combination's run is under test, and the
  host process is killed and then started again by a command
- **THEN** the new host process counts the run, and starts no other
  until it ends
