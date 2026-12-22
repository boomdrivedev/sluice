# Spec Delta

## ADDED Requirements

### Requirement: A landing takes no result of a test never cached from another commit

A landing SHALL read a test that its runner never caches from signed
results on the combination's own commit alone. The run's end SHALL keep
the names of those tests, so a landing reads them after the run's files
are gone. An end that an older sluice wrote SHALL read with none
(`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on@600c4f3747d4`).

#### Scenario: Only another commit's pass is left

- **WHEN** a run's end reads `a:live` passed under `flaky = "pass"`, and
  at the landing the signed results that the gate counts are a fail on the
  combination and a pass on another commit
- **THEN** the landing reads `a:live` failed, saying `its signed result on
  this combination failed`, and the same results of a test that is cached
  bear its pass out
  (`a_landing_takes_no_never_cached_pass_of_another_commit` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: The end keeps the names

- **WHEN** a run whose report names `a:live` as never cached ends, and
  `branch.json` is read again
- **THEN** the run's `ended` has `never_cached` `["a:live"]`, and one
  written with no `never_cached` reads with none and is written again
  without it
  (`an_end_keeps_its_tests_never_cached_and_an_older_one_has_none` in
  `crates/sluice-core/src/records.rs`)

### Requirement: A replay that only another commit's pass would prove says so

A replay of a test that its runner never caches SHALL be unproven where no
run of its key on the replay's own commit is recorded. Where a run of its
key on another commit is, its why SHALL be `its runner never caches it,
and no run of it on this commit is recorded`, read after `no run of its
key is recorded` and before every other why.

#### Scenario: A pass on another commit

- **WHEN** a run replays `a:live`, which is never cached, and the only
  pass of its key is on another commit
- **THEN** the replay is unproven with that why, and a pass on the run's
  own commit proves it
  (`a_replay_of_a_never_cached_check_is_proven_on_its_commit_alone` in
  `crates/sluice-core/src/verdict.rs`)
