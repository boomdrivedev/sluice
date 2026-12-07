# Tasks

Work in the place on `fix/main--a-run-where-nothing-ran-blames-no-one`,
cut from `main`, the base every `sluice exec` below names. Each commit
cites `a-run-where-nothing-ran-blames-no-one`'s claim,
`a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`, and the
claim it departs from,
`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@1c8429195124`.

## 1. The check seam names the step a start failed at

- [x] 1.1 `StartFailed { step, words }` and `start_failed` in `crates/sluice-seams/src/lib.rs`, whose `at` leaves an error the core passes on as it is, and whose words are what a start has always said. `Checks::start` fails at `equip` where a step equipping the working copy fails, at `runner` where moon's plan fails, and at `executor` where the executor refuses the run or its supervisor cannot start. True when `cargo test -p sluice --lib a_start_that_failed_names_its_step` passes.

## 2. The records keep a host's failure to start

- [x] 2.1 `StartFailure`, `BranchDoc::start_failures` and the `start-failed` and `started-again` lines in `crates/sluice-core/src/records.rs`; `crates/sluice-core/src/start_failures.rs` notes a host's failure once, and again where its step changes, and ends it at the host's next start. True when `cargo test -p sluice-core --lib start_failures` passes.

## 3. A run that could not start counts toward nothing

- [x] 3.1 `not_started` in `crates/sluice-core/src/step.rs` ends the run with no outcome, counting toward no runs in a row, keeps the host's failure with its step and words, and warns the operator as it begins; `write_running` ends the host's failure. The fakes' failing start names `equip`. True when `cargo test -p sluice-conformance --test could_not_start an_equip_that_fails_run_after_run_blames_no_one_and_names_equip` passes.
- [x] 3.2 Starts that fail count toward nothing beside checks that could not run, which count as before. True when `cargo test -p sluice-conformance --test could_not_start starts_that_fail_count_toward_nothing_beside_checks_that_could_not_run` passes.
- [x] 3.3 A pool's machine with no engine counts toward nothing and keeps its failure at `executor`. True when `cargo test -p sluice-conformance --test engine a_pools_job_on_a_machine_with_no_engine_runs_nothing_and_counts_toward_nothing` passes.

## 4. The operator reads it, and no pull request is told

- [x] 4.1 `sluice status <branch>` gives each host's failure, in text and in JSON as `start_failures`. True when `cargo test -p sluice --lib runs_that_could_not_start_are_said_with_the_step_and_its_words` passes.
- [x] 4.2 Two pull requests whose equip fails in six rounds are blamed on neither, get no comment, report or failed check, and land once equipping succeeds; the status names `equip`. True when `cargo nextest run -p sluice --test requests -E 'test(an_equip_that_fails_blames_no_one_and_posts_nothing)'` passes.

## 5. The pages say so

- [x] 5.1 The configuration, command and state references and the using-sluice skill's verdicts reference say a run that could not start blames nobody and counts toward no runs in a row, and give `start_failures` and its lines. True when `vale` reports nothing on the lines changed.
- [x] 5.2 The specs of this change check as they would archive. True when `moon run root:changes` passes.
