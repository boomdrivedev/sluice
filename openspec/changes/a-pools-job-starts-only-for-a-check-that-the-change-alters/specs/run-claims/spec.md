# Spec Delta

## ADDED Requirements

### Requirement: A pool's job starts only for a check that its combination can change

Before the lead claims a combination's run for a pool that starts jobs,
it SHALL read which of the run's checks the combination affects since the
branch's revision. Where it affects none, the lead SHALL start no job. It
SHALL write the run ended and closed, each check passed, saying that
nothing ran and why
(`a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`).

#### Scenario: A system whose checks the combination cannot change

- **WHEN** a verdict covers `bolt/x`, which requires `a:test` on
  `macos-arm64` and `b:test` on `linux-x64`, each bound for the pool
  `forge`, and `#2` changes only `a/lib`
- **THEN** one job starts, for `a:test`, the run of `linux-x64` ends with
  `b:test` passed and nothing run, no result of `b:test` is signed for
  the combination, and `#2` lands once `a:test` passes
  (`an_unaffected_check_lands_with_no_job` in
  `crates/sluice-conformance/tests/run_life/pool_reading.rs`)

#### Scenario: A system whose check the combination can change

- **WHEN** the same, and `#2` changes `a/lib` and `b/lib`
- **THEN** a job starts on each system, and `#2` lands only once both
  checks have passed
  (`an_affected_check_never_lands_without_its_job` in
  `crates/sluice-conformance/tests/run_life/pool_reading.rs`)

#### Scenario: A tag whose tasks the combination cannot change

- **WHEN** `bolt/x` requires `#gate` on `macos-arm64` and `#lint` on
  `linux-x64`, and `#2` changes a file that a task of `#gate` reads and
  no task of `#lint` does
- **THEN** no job starts on `linux-x64`, and `#2` lands once `#gate`
  passes
  (`a_tag_its_combination_cannot_change_lands_with_no_job` in
  `crates/sluice-conformance/tests/run_life/pool_reading.rs`)

### Requirement: A pool's job holds only the checks that its combination can change

Where a run that follows no other holds some checks that its combination
affects and some that it does not, the lead SHALL claim the run for the
pool with the first alone. It SHALL write the others in a run of their
own, of the same system, ended with no job.

#### Scenario: Two checks on one system

- **WHEN** a verdict covers `bolt/x`, which requires `a:test` and
  `b:test`, both on `macos-arm64` and bound for the pool `forge`, and
  `#2` changes only `a/lib`
- **THEN** one job starts and holds `a:test` alone, `b:test` ends passed
  in a run of its own with nothing run, no second job starts, and `#2`
  lands
  (`a_pools_job_holds_only_the_checks_its_combination_affects` in
  `crates/sluice-conformance/tests/run_life/pool_reading.rs`)

### Requirement: A pool's job runs every check where the reading rules none out

Where the affected reading fails, or no verdict covers the branch's
revision, the lead SHALL start the job of each run bound for a pool with
every check that the run holds
(`an-uncovered-revision-runs-every-required-check@77cc01a1885f`). After a
reading that failed, the job SHALL run each of them and narrow none by a
reading of its own.

#### Scenario: A reading that fails

- **WHEN** a verdict covers `bolt/x`, which requires `a:test` on
  `macos-arm64` and `b:test` on `linux-x64`, `#2` changes only `a/lib`,
  and the affected reading fails
- **THEN** a job starts on each system, each runs its check, and `#2`
  lands on their signed results
  (`a_reading_that_fails_runs_every_check` in
  `crates/sluice-conformance/tests/run_life/pool_reading.rs`)

#### Scenario: A revision that no verdict covers

- **WHEN** no verdict covers `bolt/x`, and `#1` changes only `a/lib`
- **THEN** a job starts on each system, and nothing asks what the
  combination affects
  (`an_uncovered_revision_runs_every_check` in
  `crates/sluice-conformance/tests/run_life/pool_reading.rs`)

### Requirement: A check that no task of the tree gives is never read as unaffected

The lead SHALL read a required check as one that the combination cannot
change only where a task of the combination's own tree gives it, and the
reading names none of those tasks.

#### Scenario: A check that the combination takes away

- **WHEN** `bolt/x` requires `a:test` and `z:test`, and no task of
  `#2`'s tree gives `z:test`
- **THEN** `z:test` is not read as unaffected, whatever `#2` changes, and
  its run keeps its job
  (`a_check_no_task_gives_is_never_unaffected` in
  `crates/sluice-core/src/step.rs`)
