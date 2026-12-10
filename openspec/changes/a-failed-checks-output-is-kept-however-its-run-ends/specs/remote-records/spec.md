# Spec Delta

## MODIFIED Requirements

### Requirement: A failed result's output is kept on the remote
The output kept of a failed combination's run and of its tasks SHALL be
pushed under `refs/sluice/logs/<branch>/<run>`, the run's own as `run.out`
beside each task's, and the blamed submission's state SHALL name where to
read it from any host. Only the last 20 failed combinations of a branch
SHALL keep theirs.

#### Scenario: Reading a failure from another host
- **WHEN** a combination fails on host B and its submitter is on host A
- **THEN** `sluice status` on host A shows the failed tasks and reads their output from `refs/sluice/logs/main/<run>`

#### Scenario: The run's output beside its tasks'
- **WHEN** `main`'s records are on `origin`, and a combination's run fails `a:test` or the time limit ends it
- **THEN** `refs/sluice/logs/main/<run>` holds `run.out` with what the run printed, beside `a:test.log` where `a:test` failed (`a_runs_output_is_pushed_beside_its_tasks` in `crates/sluice/src/profiles/remote_refs.rs`)
