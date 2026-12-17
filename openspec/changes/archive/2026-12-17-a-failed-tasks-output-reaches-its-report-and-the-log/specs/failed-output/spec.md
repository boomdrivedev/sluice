## ADDED Requirements

### Requirement: A pool's run keeps each failed task's output in its report

The report a pool's run job writes, `report.json`, SHALL keep under
`output`, for each task that failed or ended with no result, its exit
code or the signal that ended it, where its runner gives one, and the end
of what it printed: at most its last 200 lines and 64 KiB. A task that
passed SHALL keep none. A sluice that knows no `output` SHALL read the
report as before.

#### Scenario: A task that fails

- **WHEN** a run fails `a:test`, a `[tests] command` that printed 300 lines and exited 1
- **THEN** its report's `output` names `a:test` with exit 1 and its last 200 lines, and a run whose task passed has no `output` (`a_failed_tasks_output_is_kept_in_its_report_bounded_and_scrubbed` in `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A moon task that fails

- **WHEN** moon's run fails `a:test`, which printed to stdout and stderr and exited 127, and `c:test`, which printed nothing of its own
- **THEN** `a:test`'s output is its stdout then its stderr with exit 127, and `c:test`'s is the run's own output (`a_failed_moon_tasks_output_is_its_own_log_and_exit` in `crates/sluice/src/profiles/checks.rs`)

#### Scenario: An older sluice reads the report

- **WHEN** a sluice whose report knows no `output`, as 0.133.0's does, reads a report that holds it
- **THEN** it reads the report's tasks as written (`an_older_reader_reads_a_report_that_keeps_output` in `crates/sluice-seams/src/lib.rs`)

### Requirement: The output a pool's run keeps names no secret

Before a failed task's output reaches the report or the job's log, sluice
SHALL replace with `[redacted]` the value of each variable of the run's
environment whose name says it is secret, and each text shaped as a
secret, as it does for output posted on a pull request.

#### Scenario: A task that prints a secret

- **WHEN** a run's environment holds `DEPLOY_TOKEN`, and its failed task prints that variable's value and a GitHub token
- **THEN** the report's tail holds `[redacted]` in place of each, and neither value (`a_failed_tasks_output_is_kept_in_its_report_bounded_and_scrubbed` in `crates/sluice/src/profiles/checks.rs`)

### Requirement: sluice job run prints each failed task's output

`sluice job run` SHALL print, after its count of results, each task that
failed or ended with no result: its name, how the run read it, its exit,
and the end of what it printed, as the report keeps it, each line after
`  | `, so the job's log shows why the task failed.

#### Scenario: A run job whose task fails

- **WHEN** `sluice job run --claim <c> --branch main` runs a run that fails `a:test` and passes `b:test`
- **THEN** it prints `a:test failed, exited 1; what it printed:` and then `a:test`'s lines, each after `  | `, and nothing of `b:test` (`job_run_prints_each_failed_tasks_output` in `crates/sluice/tests/cli.rs`)

### Requirement: A wait names the job that holds a pool's failed output

For a failed check that a pool's job ran, whose output no host kept,
`sluice wait` and `sluice status <id>` SHALL print `log of <check>: in the
log of <claim>'s run job, and in its report.json`, and the pull request's
report SHALL name the same job for it.

#### Scenario: A check a pool's job failed

- **WHEN** submission 7 is blamed for `cli:dist`, which `pool/forge/73`'s job ran and failed
- **THEN** `sluice wait 7` prints `log of cli:dist: in the log of pool/forge/73's run job, and in its report.json` (`a_pools_failed_check_is_named_with_the_job_that_holds_its_output` in `crates/sluice/src/lib.rs`)

#### Scenario: A pull request's report

- **WHEN** a pull request's combination fails `cli:dist` in `pool/forge/73`'s job
- **THEN** its report and the check `cli:dist` name `pool/forge/73`'s run job and its report.json (`a_pools_failed_check_names_the_job_that_holds_its_output` in `crates/sluice/src/profiles/github/render.rs`)
