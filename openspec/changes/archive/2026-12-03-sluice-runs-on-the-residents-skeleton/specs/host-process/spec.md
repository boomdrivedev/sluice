## ADDED Requirements

### Requirement: A command stops sluice host and waits for its end

`sluice host --stop` SHALL ask the host process of the user's state folder to end, as its service manager's stop ends it, and SHALL return once that host process has exited. The host process SHALL end each of its workers before it exits. Where no host process runs, the command SHALL exit 0 at once and SHALL start none. (`workers-end-with-their-owner@292e869158d6`, `sluices-runs-end-with-its-host-process@e814b716f3b1`)

#### Scenario: A stop while a combination is under test

- **WHEN** `sluice host` runs a combination's checks, and `sluice host --stop` runs
- **THEN** the command exits 0 once the host process has exited, and no process of the checks runs

#### Scenario: No host process

- **WHEN** no host process runs, and `sluice host --stop` runs
- **THEN** the command exits 0 at once, and no host process runs after it
