## MODIFIED Requirements

### Requirement: A failed run keeps its own output beside each failed test's

When a combination's run is read failed, sluice SHALL keep the end of
what the run printed, at most 64 KiB, as `run.out`, and the end of what
each test that failed on its own printed of its own, as `<test>.log`, in
one folder under its digest, on the host that ran it, before its
checkout is released. A failed test that printed nothing of its own
SHALL name the run's output as its log. A test failed by a task it
depends on SHALL keep nothing of its own.

#### Scenario: A test that printed output of its own

- **WHEN** a combination's run fails `a:test`, which printed `assertion
  failed` of its own, and moon printed its own lines around it
- **THEN** the run's folder holds `a:test.log` with `assertion failed`
  and `run.out` with moon's lines, and `sluice wait` prints `log of
  a:test` and `log of the run`, each with its file
  (`a_failed_runs_output_is_kept_beside_each_failed_tests` in
  `crates/sluice-conformance/tests/conformance/verdicts.rs`)

#### Scenario: A test that printed nothing of its own

- **WHEN** a branch's `[tests] command` exits 1, failing its one test,
  having printed `cannot reach the database`
- **THEN** the test's log and the run's log name the same `run.out`,
  which holds `cannot reach the database`

### Requirement: A passed run keeps nothing of what it printed

A combination's run read passed SHALL keep nothing of what it printed,
and no folder SHALL be made for it.

#### Scenario: A combination that lands

- **WHEN** a combination's run passes every test and its submission
  lands
- **THEN** no folder holds output of the combination, and the
  submission's record names no `run_logs`

### Requirement: A run whose executor stopped keeps its output once read failed

When a run's executor stopped before it reported, its supervisor gone or
its processes ended by the stop or restart of `sluice host`, and the run
is read failed, its tests named after as many runs in a row with no
outcome as the bound, sluice SHALL keep what the run printed until it
stopped, before its checkout is released. Under the bound, the run has
no outcome and SHALL keep nothing.

#### Scenario: The host process stopped during the last run in a row

- **WHEN** a combination's runs end with no outcome as many times in a
  row as the bound, the last because `sluice host` stopped while it ran
  and started again
- **THEN** the submission is blamed, each test named as one that could
  not run, and `sluice status <id>` prints `log of the run`, whose file
  holds what the run printed before it stopped
  (`a_lost_run_read_failed_keeps_its_output` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: A run lost under the bound

- **WHEN** a combination's first run ends with no outcome because its
  executor stopped
- **THEN** nothing of what it printed is kept, and the combination is
  tested again

### Requirement: A branch keeps the output of its last twenty failed combinations

A branch SHALL keep the output, the run's and each test's, of its last
twenty failed combinations alone. Keeping a twenty-first SHALL remove
the oldest's folder whole.

#### Scenario: Twenty-one failed combinations

- **WHEN** twenty-one combinations of `bolt/x` fail one after another
- **THEN** twenty folders are kept for `bolt/x`, each with its
  `run.out`, and the first combination's is gone
