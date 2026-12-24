# Spec Delta

## ADDED Requirements

### Requirement: A wait names the fault its submission waits for

While the submission a wait follows waits for a host or pool that could
not start a run, `sluice wait` and a waiting `sluice submit` SHALL name
the fault and the next try, as `sluice status <n>` does, once and again
when the fault or its next try changes. The wait SHALL NOT end for the
fault. Under `--json` its document SHALL carry `start_failures` as
`sluice status <n> --json` does.

#### Scenario: The fault begins and is tried again

- **WHEN** `sluice wait 1` runs while `forge` cannot start #1's run on
  `linux-x64`, twice in a row
- **THEN** it prints the fault with its first next try, prints it again
  with the second, and goes on waiting

#### Scenario: Out of time

- **WHEN** `sluice wait 1 --timeout 2s --json` runs while the fault
  stands
- **THEN** it exits 5, and its document carries the fault and its `next_at`
  under `start_failures`

#### Scenario: The pool starts a run

- **WHEN** the pool then starts #1's run, and it passes
- **THEN** the wait ends with #1 landed, and its document has no
  `start_failures`
