# asked-checks

## ADDED Requirements

### Requirement: A status says where named checks stand

`sluice check <revision> --check <name>... --status` SHALL print the commit and
where each named check stands there, in the form that `sluice check` prints, and
SHALL exit `0` wherever they stand. A check that waits SHALL have why, as an ask
of it would say. `--branch` and `--json` SHALL do what they do for an ask. With
`--wait` or `--timeout` it SHALL exit `64`.

#### Scenario: One runs and one waits

- **WHEN** `app:tools` runs in the pool `forge` at `4f1c9ae`, `#check-e2e` was asked for there and no machine may run it, and `sluice check 4f1c9ae --check app:tools --check '#check-e2e' --status` runs
- **THEN** it shows `app:tools` as running in `forge` and `#check-e2e` as waiting with why, in that order, and exits `0`

#### Scenario: A failed check

- **WHEN** an asked `app:tools` failed at `4f1c9ae`, and its status is read twice
- **THEN** each shows it as failed, with why and its log, exits `0`, and `app:tools` ran once

#### Scenario: A status that waits

- **WHEN** `--status` is given with `--wait`, or with `--timeout 9m`
- **THEN** it exits `64`, and `sluice host` is asked nothing

### Requirement: A status changes nothing

`sluice check --status` SHALL ask for no check, open no run, and write no record,
ref or note of the host's. It SHALL ask no remote and run no task runner. Where
no `sluice host` answers, it SHALL say so, start none and exit `3`. A
`sluice host` that does not know the read SHALL ask for no check in its place.
(`a-read-of-sluice-changes-nothing@0da3064ddbf7`)

#### Scenario: A check that never ran

- **WHEN** nobody asked for `app:tools` at `4f1c9ae`, its status is read, and the host that leads `main` then takes a round
- **THEN** no run is opened, and `main`'s records name no ask

#### Scenario: A quiet lead

- **WHEN** another host leads `main`, and the status of a check that waits is read
- **THEN** this host's own note of that lead's last sign of life is as it was

#### Scenario: No host

- **WHEN** no `sluice host` runs, and `sluice check 4f1c9ae --check app:tools --status --json` runs
- **THEN** it prints the error document that says no sluice host runs, exits `3`, and none runs after it

### Requirement: A status is read from the records alone

A status SHALL read each check from the results at the revision that count for
the branch's gate and from the asks in the branch's records, both as the host
last read them. A task with such a pass or fail SHALL read as passed or failed,
whether or not anyone asked for it. A tag's tasks SHALL be those its ask at that
revision recorded. An ask that stands for a tag SHALL stand for each of its
tasks.

#### Scenario: A pass that nobody asked for here

- **WHEN** `app:tools` has a pass at `4f1c9ae` signed by `forge`, which `main` trusts, and no ask names it
- **THEN** its status is passed, with when, where and by which signer

#### Scenario: A signer that the branch does not trust

- **WHEN** the one pass of `app:tools` at `4f1c9ae` is by a signer that `main` does not trust, and no ask for it stands
- **THEN** its status is not asked

#### Scenario: A tag that was asked for

- **WHEN** `#check-e2e` was asked for at `4f1c9ae`, has the task `app:e2e`, and passed
- **THEN** the status of `#check-e2e` is passed, its `tasks` naming `app:e2e`

#### Scenario: A task of a tag that waits

- **WHEN** `#check-e2e` was asked for at `4f1c9ae`, no round has taken the ask up, and the status of its task `app:e2e` is read
- **THEN** `app:e2e` is shown as waiting, with why

### Requirement: A check with no result and no ask is not asked

A status SHALL show a check as not asked, on each system where no result of it
counts at the revision and no ask for it stands. A tag that was never asked for
there SHALL read as not asked, with no tasks. A check SHALL be not asked where
one of its systems is and none failed, runs or waits. A name that no task has
SHALL read as not asked, never as refused.

#### Scenario: Never asked for

- **WHEN** nobody asked for `app:tools` or `#check-e2e` at `4f1c9ae`, neither has a result there, and their status is read with `--json`
- **THEN** both have the `state` `not_asked`, `app:tools` with itself as its one task and `#check-e2e` with none, and the exit is `0`

#### Scenario: A tag whose tasks passed

- **WHEN** every task of `#check-e2e` has a trusted pass at `4f1c9ae`, and nobody asked for the tag there
- **THEN** the status of `#check-e2e` is not asked, and that of each task is passed

#### Scenario: One system of two

- **WHEN** the policy asks `app:tools` on `linux-x64` and `macos-arm64`, it passed on `linux-x64`, and no ask for it stands
- **THEN** it is not asked, with its pass on `linux-x64` beside it

### Requirement: A status refuses a revision that the branch does not hold

A status SHALL refuse, with exit `2`, a revision that the branch does not hold as
this host last read it. Where the host has no commit and no tag of that name, the
refusal SHALL say that a status asks no remote, and that the commit can be
named. Each command that a refusal names SHALL be a status too.

#### Scenario: A commit that has not landed

- **WHEN** `main` does not hold `9b0e4d1`, and the status of `app:tools` is read there
- **THEN** it is refused saying that `main` does not hold `9b0e4d1`, and exits `2`

#### Scenario: A tag that only the remote has

- **WHEN** the remote holds the tag `v0.42.0`, this host does not, and `sluice check v0.42.0 --check app:tools --status` runs
- **THEN** it is refused, saying to name the commit, exits `2`, and the remote is asked nothing

#### Scenario: Another branch holds it

- **WHEN** `bolt/x` holds `9b0e4d1`, `main` does not, and the status of `app:tools` is read there on `main`
- **THEN** the command that the refusal names has `--branch bolt/x` and `--status`

## MODIFIED Requirements

### Requirement: sluice check asks for named checks at a landed revision

`sluice check <revision> --check <name>...` SHALL ask for each named check at
that revision, a name being a task or a `#tag`. It SHALL print the commit and
where each check stands, and exit `0` without waiting unless `--wait` is given.
With `--status` it SHALL ask for none. The branch SHALL be the repository's
default branch unless `--branch` names another. With no `--check` it SHALL exit
`64`.

#### Scenario: Two checks of a tagged revision

- **WHEN** the tag `v0.42.0` names `4f1c9ae`, which `main` holds, and `sluice check v0.42.0 --check '#check-tools' --check '#check-e2e'` runs
- **THEN** both checks are asked for at `4f1c9ae`, the command names the commit, `main` and where each check stands, and it exits `0`

#### Scenario: No check named

- **WHEN** `sluice check v0.42.0` runs
- **THEN** nothing is written, and it exits `64`

### Requirement: The revision is one that the branch holds

The revision SHALL be named by a commit, whole or shortened to what is unique,
or by a tag. A tag SHALL be read from the branch's remote where its records are
there, and for a status from this host alone. sluice SHALL refuse, naming the
revision and why, one that names no commit, one named by a branch, and one that
the branch does not hold. A refusal SHALL write nothing and exit `2`.

#### Scenario: A commit that has not landed

- **WHEN** `9b0e4d1` is the head of a worktree, `main` does not hold it, and `sluice check 9b0e4d1 --check app:tools` runs
- **THEN** it is refused saying that `main` does not hold `9b0e4d1`, records nothing and exits `2`

#### Scenario: A tag this host has not seen

- **WHEN** the remote holds the tag `v0.42.0` at a commit of `main`, and the host's copy has no such tag
- **THEN** `sluice check v0.42.0 --check app:tools` asks for the check at that commit

#### Scenario: A branch's name

- **WHEN** `sluice check main --check app:tools` runs
- **THEN** it is refused, saying that a commit or a tag is named, and exits `2`

### Requirement: The answer is one document for a tool

With `--json`, `sluice check` SHALL print one JSON document, with `--wait` at the
end: `branch`, `revision`, the whole commit, and `checks`. Each check SHALL give
`check`, `tasks`, `state` and its `runs`, one for each system, each with a
`state`: `passed`, `failed`, `running`, `waiting` or, for a status, `not_asked`.
One that waits or failed SHALL give `why`, and one that failed its `cause`:
`failed`, `time_limit` or `no_result`. A refusal SHALL print the error document.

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
