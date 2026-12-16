## ADDED Requirements

### Requirement: CI tests no landing again and tests whole a push no landing made

CI SHALL tell a push to main that a landing made by the `Sluice-Result`
trailer of its head commit, which every landing writes, through the
queue or beside it, and SHALL NOT read `Sluice-Tested` to tell one. A
push whose head has a `Sluice-Result` SHALL run no build and no test
job, and goes on to its release. A push whose head has none SHALL be
built and tested whole before its release.

#### Scenario: A landing through the queue

- **WHEN** `root:release` runs the `landing` job's step of
  `.github/workflows/ci.yml` on a head with `Sluice-Tested` and
  `Sluice-Result: passed (6 run, 1 replayed)`
- **THEN** the step's `result` is `passed (6 run, 1 replayed)`
- **AND** `build`, `fast`, `linux` and `conventional` each run only
  where `result` is empty, on a condition with no `||`

#### Scenario: A landing beside the queue

- **WHEN** `root:release` runs the step on a head with no
  `Sluice-Tested` and a `Sluice-Result` that opens `passed (0 run, 0
  replayed) beside the queue`
- **THEN** the step's `result` is that `Sluice-Result`'s words
- **AND** `binaries` goes on without the test jobs where `result` is
  not empty

#### Scenario: A push made by hand

- **WHEN** `root:release` runs the step on a head with no `Sluice-Result`
  and a `Co-Authored-By` trailer
- **THEN** the step's `result` is empty, so each of `build`, `fast`,
  `linux` and `conventional` runs
