# Spec Delta

## MODIFIED Requirements

### Requirement: A check that no machine may run waits

An asked check that no live host and no pool may take SHALL stay waiting, under
no time limit, and SHALL start once a machine may take it, with no new ask. One
that only the branch's `after_merge` asked for SHALL wait until that list moves
on. The answer SHALL show it as waiting and say why. sluice SHALL record no
result for it, and SHALL never show it as passed.

#### Scenario: A pool with no such runner

- **WHEN** `app:tools` may run only in `forge` on `linux-arm64`, `forge` has no runner for it, and a day passes
- **THEN** it is shown as waiting, naming `linux-arm64` and `forge`, and no result of it is recorded

#### Scenario: Two keys that leave no place

- **WHEN** the `[runs_on]` keys that name `app:tools` have no place in common, and no branch requires it
- **THEN** the policy still reads, and an asked `app:tools` waits, naming those keys

#### Scenario: A runner added

- **WHEN** the policy then gives `forge` a runner for `linux-arm64`
- **THEN** the run starts, with no new ask

### Requirement: The answer is one document for a tool

With `--json`, `sluice check` SHALL print one JSON document, with `--wait` at the
end: `branch`, `revision`, the whole commit, and `checks`. Each check SHALL give
`check`, `tasks`, `state` and its `runs`, one for each system, each with a
`state`: `passed`, `failed`, `running`, `waiting` or, for a status, `not_asked`
or `passed_over`. One that waits or failed SHALL give `why`, and one that failed
its `cause`: `failed`, `time_limit` or `no_result`. A refusal SHALL print the
error document.

#### Scenario: Each state

- **WHEN** a check passed, failed, runs or waits, and it is asked for with `--json`
- **THEN** the document has the form of the example for that state, key for key

#### Scenario: Each state of a status

- **WHEN** a check passed, failed, runs, waits or was not asked for, and its status is read with `--json`
- **THEN** the document has the form of the example for that state, key for key

#### Scenario: A run that its time limit ended

- **WHEN** the branch's time limit ends the run of an asked check
- **THEN** its `state` is `failed`, and its `cause` is `time_limit`

#### Scenario: Two systems that differ

- **WHEN** a check failed on `linux-x64` and still runs on `macos-arm64`
- **THEN** its `state` is `failed`, and its `runs` give `failed` and `running`

#### Scenario: A refusal

- **WHEN** the revision is one that `main` does not hold, and `--json` is given
- **THEN** the one document printed is the error document, of the kind `refused`, and the exit is `2`

#### Scenario: A check passed over

- **WHEN** the branch's list ran `#check-e2e` at an older commit and at the newer `b7d2e94`, and its status at a commit between them is read with `--json`
- **THEN** its `state` and that of each of its `runs` is `passed_over`, and its `ran_at` is the whole commit `b7d2e94`

### Requirement: sluice asks no one why

`sluice host` SHALL start an asked check only for an ask, which a caller makes,
or the branch's own `after_merge` at a landing. It SHALL start none by a clock or
by a tag, and SHALL read no version, channel or policy of another tool.

#### Scenario: A tag on a quiet night

- **WHEN** a tag is made at a landed revision, nobody asks, and a day passes on a paused clock
- **THEN** no run is opened at that revision

#### Scenario: A landing on a branch with no list

- **WHEN** work lands on a branch whose table has no `after_merge`, and nobody asks
- **THEN** no run is opened at the merged commit

### Requirement: A check with no result and no ask is not asked

A status SHALL show a check as not asked, on each system where no result of it
counts at the revision, no ask for it stands and the branch's list did not pass
it over. A tag that was never asked for there SHALL read as not asked, with no
tasks. A check SHALL be not asked where one of its systems is and none failed,
runs or waits. A name that no task has SHALL read as not asked, never as refused.

#### Scenario: Never asked for

- **WHEN** nobody asked for `app:tools` or `#check-e2e` at `4f1c9ae`, neither has a result there, and their status is read with `--json`
- **THEN** both have the `state` `not_asked`, `app:tools` with itself as its one task and `#check-e2e` with none, and the exit is `0`

#### Scenario: A tag whose tasks passed

- **WHEN** every task of `#check-e2e` has a trusted pass at `4f1c9ae`, and nobody asked for the tag there
- **THEN** the status of `#check-e2e` is not asked, and that of each task is passed

#### Scenario: One system of two

- **WHEN** the policy asks `app:tools` on `linux-x64` and `macos-arm64`, it passed on `linux-x64`, and no ask for it stands
- **THEN** it is not asked, with its pass on `linux-x64` beside it
