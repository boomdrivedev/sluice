# Spec Delta

## MODIFIED Requirements

### Requirement: A follow-up run runs every check it holds

A follow-up run that starts SHALL run each check that it holds. It SHALL
NOT narrow those checks to what its combination changed since the
branch's revision. The run that it follows chose them, and the branch can
move under the combination after that choice (17, 36, 70, record 0122). A
run of the gate's checks SHALL still run only the checks that its
combination affects.

#### Scenario: The work ahead lands before the follow-up starts

- **WHEN** `main + #1 + #2` replays `a:test` unproven, #1 changed `a/`
  and #2 changed only `c/`, and #1 lands on its own combination before
  the follow-up run that holds `a:test` starts
- **THEN** the follow-up runs `a:test` with no replay, and once it
  passes, #2 lands
  (`a_follow_up_run_runs_its_checks_after_the_work_ahead_lands` in
  `crates/sluice-conformance/tests/run_life.rs`)

## ADDED Requirements

### Requirement: A follow-up bound for a pool starts no job where its combination can change none of its checks

The lead SHALL read a follow-up run bound for a pool that starts jobs as
it reads any run bound for one. Where the combination affects none of its
checks, it SHALL start no job. Where it affects one, the job SHALL hold
every check of the follow-up. A follow-up that holds a check for a replay
that no counted pass proved SHALL keep its job.

#### Scenario: The work ahead that changed the check has landed

- **WHEN** `main + #1 + #2`'s job signs nothing for `b:test`, which #1
  changed and #2 did not, and #1 lands before the follow-up run that
  holds `b:test` goes to the pool
- **THEN** no job starts for the follow-up, it ends with `b:test` passed
  and nothing run, and #2 lands
  (`a_follow_up_its_combination_cannot_change_starts_no_job` in
  `crates/sluice-conformance/tests/run_life/pool_reading.rs`)

#### Scenario: A replay that nothing proved

- **WHEN** the same, and the follow-up holds `b:test` because its replay
  was unproven
- **THEN** a job starts for it and runs `b:test` with no replay
  (`a_follow_up_of_an_unproven_replay_keeps_its_job` in
  `crates/sluice-conformance/tests/run_life/pool_reading.rs`)
