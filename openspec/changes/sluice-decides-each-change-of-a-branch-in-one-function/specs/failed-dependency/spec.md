## MODIFIED Requirements

### Requirement: The task's run is recorded under its own key

sluice SHALL record the run of a task a required check is failed by
under the task's own key, before the verdict is read, as any check's run
is: `ran` in the branch's log and a line in the results with its task,
hash, outcome, executor, branch, combination and system. On a branch
with signers and a remote, the line SHALL be signed with the run's only
where the task runner's own manifest bears its key out (16, 149; rule
core.7). sluice SHALL NOT record a dependency's pass.

#### Scenario: The fail in the results

- **WHEN** `root:integration` is failed by `api:integration` on
  combination `c41`
- **THEN** a fail of `api:integration` under its hash, on `c41`, with
  the run's executor and host, is recorded, and nothing for
  `root:integration`

#### Scenario: A pass of the dependency

- **WHEN** a later run passes `api:integration` and `root:integration`
- **THEN** a pass of `root:integration` is recorded, and nothing for
  `api:integration`

#### Scenario: A signed branch

- **WHEN** `main` has signers and a remote, its policy names this host's
  signer, and `root:integration` is failed by `api:integration`
- **THEN** the run's signed record holds `api:integration`'s fail under
  its key, and the gate counts it through that signer

### Requirement: A check whose dependency could not run has no result

When the task runner skipped a required check because a task it depends
on exited with a code the branch's `[tests] not_run` lists, and no task
it depends on ran and failed, sluice SHALL record no result for the
check or for the task, list the check as not run, saying which task
could not run and why, blame nobody, and test the combination again
(114, 115). A required check the runner skipped for any other reason
SHALL read as missing, as before (15).

#### Scenario: The dependency's exit is a not-run exit

- **WHEN** `[tests] not_run = [77]`, `api:integration` exits 77 and moon
  skips `root:integration`
- **THEN** no result is recorded for either, `root:integration` is
  listed could not run with "its dependency api:integration could not
  run: exited 77", and no submission is blamed
  (`a_check_whose_dependency_could_not_run_is_tested_again` in
  `crates/sluice-conformance/tests/conformance/failed_dependency.rs`)

#### Scenario: Three runs in a row

- **WHEN** `api:integration` exits 77 in three runs in a row of the same
  combination
- **THEN** the combination's newest submission is blamed with
  `root:integration` could not run, and why

#### Scenario: One failed and one could not run

- **WHEN** `root:integration` depends on `api:integration`, which fails,
  and `ui:integration`, which exits 77
- **THEN** `root:integration` is failed by `api:integration`

#### Scenario: Skipped for no dependency

- **WHEN** moon skips a required check and no task it depends on failed
  or could not run
- **THEN** the check reads missing, as before

#### Scenario: The time limit ended the run

- **WHEN** the time limit ended a run while `api:integration` ran, and
  moon reports it failed and `root:integration` skipped
- **THEN** the run reads as timed out, and nothing is read through
  `api:integration`

## REMOVED Requirements

### Requirement: An older record reads as before

**Reason**: A branch's records begin with none that an earlier sluice
wrote.

**Migration**: `record-start` says what a first start reads.
