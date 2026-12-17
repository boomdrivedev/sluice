# failed-output Specification

## Purpose
What a failed run keeps of what it printed, the run's own output and each
failed test's, whichever way the run ended, so a person reads why it failed
from where `sluice wait` or `sluice status` names it, after its checkout
is gone.

## Requirements

### Requirement: A failed run keeps its own output beside each failed test's

When a combination's run is read failed, sluice SHALL keep the end of what
the run printed, at most 64 KiB, as `run.out`, and the end of what each
test that failed on its own printed of its own, as `<test>.log`, in the
combination's folder under `.logs/<branch>/`, on the host that ran it,
before its checkout is released. A failed test that printed nothing of its
own SHALL name the run's output as its log. A test failed by a task it
depends on SHALL keep nothing of its own.

#### Scenario: A test that printed output of its own

- **WHEN** a combination's run fails `a:test`, which printed `assertion failed` of its own, and moon printed its own lines around it
- **THEN** the combination's folder holds `a:test.log` with `assertion failed` and `run.out` with moon's lines, and `sluice wait` prints `log of a:test` and `log of the run`, each with its file (`a_failed_runs_output_is_kept_beside_each_failed_tests` in `crates/sluice-conformance/tests/verdicts.rs`)

#### Scenario: A test that printed nothing of its own

- **WHEN** a branch's `[tests] command` exits 1, failing its one test, having printed `cannot reach the database`
- **THEN** the test's log and the run's log name the same `run.out`, which holds `cannot reach the database`

### Requirement: A passed run keeps nothing of what it printed

A combination's run read passed SHALL keep nothing of what it printed, and
no folder under `.logs/<branch>/` SHALL be made for it.

#### Scenario: A combination that lands

- **WHEN** a combination's run passes every test and its submission lands
- **THEN** `.logs/<branch>/` holds no folder for the combination, and the submission's record names no `run_logs`

### Requirement: A run the time limit ended keeps its output

When the branch's time limit ends a combination's run, sluice SHALL keep
what the run printed until the limit, and what each test the limit ended
printed of its own, whether or not the run names a test that the limit
ended. A `[tests] command` run, which names none, SHALL keep its output too.

#### Scenario: A command the limit ended

- **WHEN** a branch's `[tests] command` prints `waiting for the database` and runs past the time limit
- **THEN** the submission is blamed as timed out, and `sluice wait` prints `timed out` and `log of the run`, whose file holds `waiting for the database` (`a_run_the_limit_ended_naming_no_test_keeps_its_output` in `crates/sluice-conformance/tests/verdicts.rs`)

#### Scenario: A test running when the limit came

- **WHEN** the time limit ends a combination's run while `b:test` runs
- **THEN** `sluice wait` names `b:test` as running when the limit ended the run, and prints `log of b:test` and `log of the run`

### Requirement: A run whose executor stopped keeps its output once read failed

When a run's executor stopped before it reported, its supervisor gone or
its processes ended by the stop or restart of `sluice host`, and the run is
read failed, its tests named after as many runs in a row with no outcome as
the bound, sluice SHALL keep what the run printed until it stopped, before
its checkout is released. Under the bound, the run has no outcome and SHALL
keep nothing.

#### Scenario: The host process stopped during the last run in a row

- **WHEN** a combination's runs end with no outcome as many times in a row as the bound, the last because `sluice host` stopped while it ran and started again
- **THEN** the submission is blamed, each test named as one that could not run, and `sluice status <id>` prints `log of the run`, whose file holds what the run printed before it stopped (`a_lost_run_read_failed_keeps_its_output` in `crates/sluice-conformance/tests/run_life.rs`)

#### Scenario: A run lost under the bound

- **WHEN** a combination's first run ends with no outcome because its executor stopped
- **THEN** nothing of it is kept under `.logs/<branch>/`, and the combination is tested again

### Requirement: A failed run whose output is gone says so

Where a run is read failed and nothing of what it printed is left on the
host that ran it, its run's folder gone, sluice SHALL keep nothing for it
and read it as it would otherwise. `sluice wait` and `sluice status <id>`
SHALL print `no log of the run: what it printed was gone before sluice
read it` in place of `log of the run`.

#### Scenario: The run's folder removed

- **WHEN** a combination's run is read failed past the bound after its run's folder was removed
- **THEN** the submission is blamed as before, and `sluice status <id>` prints `no log of the run: what it printed was gone before sluice read it`

### Requirement: A wait and a status name where each failed run's output is kept

`sluice wait` and `sluice status <id>` SHALL print, for each run of a
blamed combination that was read failed, `log of the run: <file>`, as `log
of the run on <system>: <file>` where the branch's policy names systems,
after each failed test's `log of` row. Their `--json`, and `sluice inbox
--json`, SHALL give `run_logs`, each with `log` and, where named,
`system`. No field SHALL be renamed or removed.

#### Scenario: The record names the run's output

- **WHEN** `sluice wait 12 --json` follows submission 12 to its blame for a failed `a:test`
- **THEN** its document's `failed` names `a:test` with its `log`, and its `run_logs` holds one element whose `log` names the combination's `run.out` (`a_failed_runs_output_is_named_by_wait_and_status` in `crates/sluice/tests/cli.rs`)

#### Scenario: Two systems

- **WHEN** a branch's policy names `linux-x64` and `macos-arm64`, and a combination's run fails on each
- **THEN** `sluice status <id>` prints `log of the run on linux-x64` and `log of the run on macos-arm64`, each with its own file

### Requirement: A branch keeps the output of its last twenty failed combinations

A branch SHALL keep the output, the run's and each test's, of its last
twenty failed combinations alone. Keeping a twenty-first SHALL remove the
oldest's folder whole.

#### Scenario: Twenty-one failed combinations

- **WHEN** twenty-one combinations of `bolt/x` fail one after another
- **THEN** `.logs/bolt/x/` holds twenty folders, each with its `run.out`, and the first combination's is gone (`a_runs_output_is_kept_with_its_tests_for_the_last_ones` in `crates/sluice/tests/local_files.rs`)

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
