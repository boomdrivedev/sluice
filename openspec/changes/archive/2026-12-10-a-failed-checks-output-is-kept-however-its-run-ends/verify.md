# Verify

This report checks the change `a-failed-checks-output-is-kept-however-its-run-ends`
on `change/a-failed-checks-output-is-kept-however-its-run-ends` at
`18edb95ec`. The branch was cut from
`bolt/sluice-keeps-a-failed-checks-output` at `5c42b8271`. The work
holds: the gate's checks pass, OpenSpec reads every task done and the
change valid, and the tests each task names pass through sluice. Each
requirement and scenario of the two specs is met.

## The gate's checks

`sluice exec bolt/sluice-keeps-a-failed-checks-output` ran once, on the
branch as it stands, and exited 0. It ran the `#check-static` tasks the
change affects:

| Task | Outcome |
|---|---|
| `nix:typecheck` | passed, "every case holds" |
| `root:format` | passed, 555 files, 0 changed |
| `root:lint` | passed |

sluice recorded the 3 results under their keys for `18edb95`.

## OpenSpec

- `openspec instructions apply --change a-failed-checks-output-is-kept-however-its-run-ends --json`
  gives `"state": "all_done"`, 12 tasks of 12 complete.
- `openspec validate a-failed-checks-output-is-kept-however-its-run-ends --strict`
  gives "Change 'a-failed-checks-output-is-kept-however-its-run-ends'
  is valid", exit 0.

## The tests each task names

Each ran once, through
`sluice exec bolt/sluice-keeps-a-failed-checks-output -- …`:

| Command | Outcome | Tasks |
|---|---|---|
| `cargo test -p sluice-seams` | 5 passed, 0 failed | 1.1 |
| `cargo test -p sluice-conformance --test verdicts` | 31 passed, 0 failed | 1.2, 2.1 |
| `cargo test -p sluice-conformance --test run_life` | 32 passed, 0 failed | 3.1, 3.2 |
| `cargo test -p sluice --lib profiles::checks::tests::runs_logs_` | 3 passed, 0 failed | 1.3 |
| `cargo test -p sluice --lib profiles::remote_refs::tests::` | 26 passed, 0 failed | 1.5 |
| `cargo test -p sluice --lib words::tests::the_runs_log_lines` | 1 passed, 0 failed | 4.1 |
| `cargo test -p sluice --test local_files` | 18 passed, 0 failed | 1.4 |
| `cargo nextest run -p sluice --test cli` | 264 passed, 0 failed | 4.2 |
| `moon run plugin-sluice:validate` | "Validation passed" | 4.3 |
| `vale` on `reference/state.md`, `guides/walkthrough.md`, `reference/commands.md` | 0 errors, 0 warnings | 1.6, 4.3 |

The `cli` file was first run whole with `cargo test`, and 66 of its
264 tests failed with `still waiting` and exit 130.
`a_wait_stopped_between_tries_is_a_stopped_wait`, which is on the bolt
already and unchanged here, raises a real SIGINT. Its comment says it
counts on cargo-nextest to run it in a process of its own. Under
`cargo test`, every test shares that process, so the signal stops each
wait that runs alongside or after it. The file passes whole under
`cargo nextest run`, as the crate's moon tasks run it. With a test name
given, as task 4.2 gives one, `cargo test` passes too.

Vale gave 65 suggestions on the three pages. None is on a line this
change wrote.

## Tasks against the work

- **1.1** `RunLogs { run, tasks }`, `RUN_LOG = "run.out"`,
  `Tests::logs -> Result<RunLogs>` and
  `State::keep_logs(branch, candidate, &RunLogs) -> Result<RunLogs>` are
  in `crates/sluice-seams/src/lib.rs`. Their comments cite
  `a-failed-checks-output-is-kept-for-the-last-twenty-failed-combinations`
  and say that the run's output names a failed task with nothing of its
  own.
- **1.2** `crates/sluice-core/src/records.rs` has `RunLog` and
  `run_logs` on `Candidate`, `CandidateForm` and `Submission`.
  `serde(default)` is set, and empty lists are skipped. `blame` copies
  `run_logs`, and the landing that clears `failed` clears `run_logs`.
  In `crates/sluice-core/src/step.rs`, `Sluice::keep_output` asks
  `Tests::logs` for the tasks with no `failed_by` and keeps them under
  the key `finish_run` used before. It gives each such task its own kept
  file, or else the kept `run.out`, and pushes the run's `RunLog`. The
  `OUTPUT` event stays one per task. The stubs in `ops.rs` and the fakes
  in `sluice-fakes` take the new shape. The fakes' `logs` answer
  `<run> printed`, and `keep_logs` keeps `logs/<branch>/<candidate>/run.out`.
- **1.3** `Checks::logs` answers `out.log`'s tail as `run`, moon's own
  log of each task that has one, and no tasks for a `[tests] command`
  run. Where `request.json` is gone, `gone()` reads the `NotFound` error,
  and the answer is `RunLogs::default()`. The three named unit tests are
  in its `tests` module.
- **1.4** `LocalFiles::keep_logs` writes `run.out` beside each
  `<task>.log`, makes no folder for an empty `RunLogs`, and prunes as
  before. `records.rs`, `recorded.rs` and `job.rs`'s `Unwritten` pass the
  new shape through. `a_runs_output_is_kept_with_its_tests_for_the_last_ones`
  finds twenty folders, each with its `run.out`, and finds `c1` gone.
- **1.5** `RemoteRefs::keep_logs` pushes `run.out` in the same commit as
  each `<task>.log`. `a_runs_output_is_pushed_beside_its_tasks` reads the
  pushed tree and finds both files.
- **1.6** `reference/state.md` and `guides/walkthrough.md` show
  `run.out` beside `<task>.log` for the last 20 failed combinations, and
  say that `run.out` names a failed test with nothing of its own.
- **2.1** `finish_run` keeps output where
  `!v.passed && (v.timed_out || !v.failed.is_empty())`. The fakes gain
  `runs_past_the_limit`. `a_run_the_limit_ended_naming_no_test_keeps_its_output`
  passes, and the cut-off test now also finds `b:test`'s log and a
  `run_logs` element.
- **3.1** `lapsed_end` answers `(Ended, Option<Vec<FailedTask>>)`. In
  the round's `Progress::Lost` branch for a run this host holds, a run
  read failed calls `keep_output` before `end_run`. The lapse of
  another host's claim only adds the named checks through `add_failed`.
  `a_lost_run_read_failed_keeps_its_output` passes.
- **3.2** The fakes gain `lose_with_its_folder`, whose `logs` answer
  nothing. `a_lost_run_whose_output_is_gone_names_no_log` passes.
- **4.1** `words::run_log` and `words::no_run_log` give the four lines,
  and `the_runs_log_lines` holds each.
- **4.2** `write_logs` in `crates/sluice/src/lib.rs` prints the `log of`
  rows and then one `run_log` or `no_run_log` line for each element of
  `run_logs`. The wait's `report` calls it, and so does `sluice status
  <id>` for a failed submission, after its rows.
  `a_failed_runs_output_is_named_by_wait_and_status`,
  `a_timed_out_submission_names_the_test_the_limit_ended`,
  `a_flaky_failure_says_so` and `submit_fails_and_names_the_combination`
  pass.
- **4.3** `reference/commands.md` shows `log of the run` in the wait's
  and the status's examples and `run_logs` in the record's fields. The
  skill and `references/verdicts.md` say to open `log of the run` when
  a test's own log doesn't say why, and say what `no log of the run`
  means.

## Requirements and scenarios

### failed-output

- **A failed run keeps its own output beside each failed test's.**
  "A test that printed output of its own" and "A test that printed
  nothing of its own" are covered by
  `a_failed_runs_output_is_kept_beside_each_failed_tests`, where
  `b:test` has the run's `run.out` as its log, and by
  `runs_logs_hold_its_output_beside_each_tasks_own` for a
  `[tests] command` run. A test that a dependency failed is filtered out
  by `failed_by.is_empty()`.
- **A passed run keeps nothing.** "A combination that lands" is covered
  by the second half of the same conformance test: the kept logs do not
  change, and `run_logs` is empty.
- **A run the time limit ended keeps its output.** "A command the limit
  ended" is covered by `a_run_the_limit_ended_naming_no_test_keeps_its_output`.
  "A test running when the limit came" is covered by
  `a_check_the_time_limit_cut_off_is_recorded_under_no_key_and_the_same_head_lands`
  and by `a_timed_out_submission_names_the_test_the_limit_ended`.
- **A run whose executor stopped keeps its output once read failed.**
  "The host process stopped during the last run in a row" and "A run
  lost under the bound" are covered by
  `a_lost_run_read_failed_keeps_its_output`: the first lost run keeps
  nothing and stays in testing, and the last keeps `run-2 printed`.
  `runs_logs_of_a_lost_run_hold_what_it_printed` covers the profile's
  side.
- **A failed run whose output is gone says so.** "The run's folder
  removed" is covered by `a_lost_run_whose_output_is_gone_names_no_log`
  and `runs_logs_of_a_gone_run_hold_nothing`. The status line comes from
  `write_logs` with `words::no_run_log`.
- **A wait and a status name where each failed run's output is kept.**
  "The record names the run's output" is covered by
  `a_failed_runs_output_is_named_by_wait_and_status`, which reads the
  wait, the status, its `--json` and `sluice inbox --json`. "Two systems"
  is covered by `the_runs_log_lines`. `keep_output` names each run's
  system and keys a candidate with more than one run by `<id>-<system>`.
  No field is renamed or removed.
- **A branch keeps the output of its last twenty failed combinations.**
  "Twenty-one failed combinations" is covered by
  `a_runs_output_is_kept_with_its_tests_for_the_last_ones`.

### remote-records

- **A failed result's output is kept on the remote.** "The run's output
  beside its tasks'" is covered by `a_runs_output_is_pushed_beside_its_tasks`.
  The remote's pruning test in `remote_refs::tests` now keeps a run's
  output with each candidate and reads it back. "Reading a failure from
  another host" is unchanged.

## Outside the change's criteria

- In `crates/sluice/src/lib.rs`, `write_logs` was inserted between
  `failed_name` and its doc comment. As a result, `write_logs`'s comment
  opens with `failed_name`'s two lines ("A failed task as a person reads
  it: …"), and `failed_name` has no comment. No requirement or task
  turns on it. It is a two-line move for whoever next touches the
  file.
