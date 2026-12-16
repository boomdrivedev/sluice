# Spec Delta

## MODIFIED Requirements

### Requirement: Runs go to standing hosts before pools
The lead SHALL start a run on a pool only when no live host able to take
it has room by its last sign of life: one of the run's system, whose
signer the branch trusts, where every check of the run may run on hosts.
Among pools, the lead SHALL take the first the policy lists that runs
the run's system and where every check of the run may run (107;
`a-pool-gets-a-run-only-when-no-live-host-has-room@1ae7e9f4251b`).

#### Scenario: The box has room
- **WHEN** a run needs `linux-x64`, and the `box` host signs for `linux-x64`, is trusted by `main`, and has room
- **THEN** the box claims the run and no job starts on the pool (S41)

#### Scenario: The box is full
- **WHEN** the same run is open and the box has no room
- **THEN** the lead starts the run on the first pool the policy lists that runs `linux-x64`

#### Scenario: Checks that may run only in pools
- **WHEN** a run needs `linux-x64`, `[place]` lets its checks run only in `forge`, `forge`'s usual start is 90 seconds, and the box has room
- **THEN** the box claims nothing, and the lead starts the run on `forge` at its first round

#### Scenario: A pool the run's checks may not use
- **WHEN** the policy lists `[pools.forge]` before `[pools.github]`, each with a runner for `linux-x64`, and `[place]` lets the run's checks run only in `github`
- **THEN** the lead starts the run on `github`, and no job starts on `forge`

#### Scenario: No pool where the checks may run has a runner
- **WHEN** a run needs `macos-arm64`, `[place]` lets its checks run only in `github`, and `github` has no runner for `macos-arm64`
- **THEN** the run stays open, and once the branch's `timeout` has passed since it opened it ends with no outcome, the combination not passed and no submission blamed
