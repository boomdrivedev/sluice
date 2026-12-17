# Tasks

Each slow check runs through sluice: `sluice exec main -- <command>`.

## 1. The run's report keeps each failed task's output

- [x] 1.1 `RunReport` in `crates/sluice-seams/src/lib.rs` has `output`, a list of `TaskOutput` (task, exit, signal, tail, cut, run_output), left out where empty, and a report that holds it reads as before in a reader that knows no `output` (spec: "A pool's run keeps each failed task's output in its report"). Check: `cargo test -p sluice-seams --lib an_older_reader_reads_a_report_that_keeps_output`.
- [x] 1.2 `crate::scrub::tail` cuts a text to its last lines and at most so many bytes of them, from a line's start where one starts within them (design, decision 2). Check: `cargo test -p sluice --lib a_tail_is_the_last_lines_within_its_bytes`.
- [x] 1.3 `Checks::progress` in `crates/sluice/src/profiles/checks.rs` fills `output` for each failed task, check left without a result and check not run, from what the task printed of its own or else the run's output, scrubbed by the run's environment before it is cut to 200 lines and 64 KiB, with the command's exit or signal; moon's reader in `crates/sluice/src/profiles/moon.rs` gives each task's exit (design, decisions 3, 4 and 5). Check: `cargo test -p sluice --lib a_failed_tasks_output_is_kept_in_its_report_bounded_and_scrubbed` and `cargo test -p sluice --lib a_failed_moon_tasks_output_is_its_own_log_and_exit`.

## 2. The job's log and a wait show it

- [x] 2.1 `sluice job run` prints each task of the report's `output` after its count, with how the run read it, its exit and its tail, each line after `  | ` (spec: "sluice job run prints each failed task's output"). Check: `sluice exec main -- cargo test -p sluice --test cli job_run_prints_each_failed_tasks_output`.
- [x] 2.2 `sluice wait` and `sluice status <id>` name, for a failed check a pool's job ran and no host kept the output of, that job's log and report (spec: "A wait names the job that holds a pool's failed output"). Check: `cargo test -p sluice --lib a_pools_failed_check_is_named_with_the_job_that_holds_its_output`.
- [x] 2.3 The pull request's report names the same job, in its comment and in the check's own text. Check: `cargo test -p sluice --lib a_pools_failed_check_names_the_job_that_holds_its_output`.
- [x] 2.4 The pool's page says what `sluice job run` prints of a failed task and what `report.json` keeps, and where a wait names it, in `site/src/content/docs/guides/pools.md` and `site/src/content/docs/reference/commands.md`. Check: `vale site/src/content/docs/guides/pools.md site/src/content/docs/reference/commands.md` gives no warning.

## 3. The change

- [x] 3.1 Run `openspec validate a-failed-tasks-output-reaches-its-report-and-the-log --strict`, and the change's check as it would archive. Check: `moon run root:changes`.
- [x] 3.2 Archive the change with `openspec archive a-failed-tasks-output-reaches-its-report-and-the-log`.
