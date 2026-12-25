# Verify: a-pools-job-starts-only-for-a-check-that-the-change-alters

Branch `change/a-pools-job-starts-only-for-a-check-that-the-change-alters`
at `d7b2e353f`, cut from `bolt/sluice-starts-only-pool-runs-that-can-help`,
which stood at `3859d8e`. Verified 2026-12-24.

**Outcome: the checks pass and every requirement is met.**

## The gate's checks

`sluice exec bolt/sluice-starts-only-pool-runs-that-can-help`, run once in
the place with no command, exited 0: 16 tasks passed, 15 of them replayed
from results already kept under their keys.

They are `root:format`, `root:lint`, `root:fence`, `root:changes`,
`root:commits`, `nix:typecheck`, `core:test` (363 tests), `cli:test` (1758
tests), `conformance:test` (571 tests), `store:test`, `forge:test`,
`forge-fake:test`, `fakes:test`, `core:count`, `cli:count` and `cli:aws`.

The run left out `cli:dist-x86_64-linux`, `cli:dist-aarch64-linux`,
`cli:dist-aarch64-darwin` and `site:archive`, which run only in the forge.

## OpenSpec

With the repository's pinned OpenSpec, 1.14.3:

- `openspec validate <change> --strict`: the change is valid.
- `openspec instructions apply --change <change> --json`: 19 of 19 tasks
  done, state `all_done`.
- In a scratch copy of `openspec`, `openspec archive <change> --yes`
  passes: 7 requirements added, 3 modified. `run-claims`, `run-signing`,
  `run-life` and `actions-pool` each then pass
  `openspec validate --type spec --strict`.

## The specs against the work

Each test named here passed in the gate's run. The tests are in
`crates/sluice-conformance/tests/run_life/pool_reading.rs`, unless said.
The code is in `crates/sluice-core/src/step.rs`.

### run-claims

- **A pool's job starts only for a check that its combination can
  change.** Met, by `Sluice::spared` and `end_spared`, called in
  `launch_on_pools` once the pool is chosen and before the claim.
  `an_unaffected_check_lands_with_no_job`,
  `an_affected_check_never_lands_without_its_job` and
  `a_tag_its_combination_cannot_change_lands_with_no_job`.
- **A pool's job holds only the checks that its combination can change.**
  Met. `a_pools_job_holds_only_the_checks_its_combination_affects`, which
  also holds that each run is opened once and ended once in the log.
- **A pool's job runs every check where the reading rules none out.** Met:
  a reading that fails sets the candidate's `every_check`, and `start_run`
  then gives no `since`. `a_reading_that_fails_runs_every_check`, on two
  systems and on one, and `an_uncovered_revision_runs_every_check`.
- **A check that no task of the tree gives is never read as unaffected.**
  Met, by the ask of `tasks_of` at the combination in
  `Sluice::unaffected`. `a_check_no_task_gives_is_never_unaffected` in
  `step.rs`. It holds the reading; no test follows such a check through to
  its job.

### run-signing

- **A landing reads a tag through the tasks its own runs named.** Met.
  `a_dependency_that_failed_an_earlier_test_of_the_combination_leaves_its_pass_signed`
  in `unsigned_pass.rs`.
- **A landing passes a tag whose runs named no task where the gate reads
  nothing of the change.** Met. The four scenarios of `unsigned_pass.rs`
  pass with their tests unchanged, and
  `a_landing_says_why_each_pass_is_not_signed` in `step.rs` counts the
  asks.
- **A landing passes a check that its combination cannot change with no
  signed result.** Met, by `unsigned_checks`, which takes this host's own
  reading and never reads a run's `why`.
  `an_unaffected_check_lands_with_no_job`,
  `a_pass_written_for_a_check_the_combination_affects_lands_nothing`,
  `a_landing_whose_reading_fails_passes_no_unsigned_check` and, for a tag
  beside an unaffected check, a signed fail and an unproven replay,
  `a_landing_says_why_each_pass_is_not_signed`.

### run-life

- **A follow-up run runs every check it holds.** Met.
  `a_follow_up_run_runs_its_checks_after_the_work_ahead_lands` in
  `run_life.rs`.
- **A follow-up bound for a pool starts no job where its combination can
  change none of its checks.** Met.
  `a_follow_up_its_combination_cannot_change_starts_no_job`, which also
  holds a follow-up claimed whole, and
  `a_follow_up_of_an_unproven_replay_keeps_its_job`.

### actions-pool

- **A run job's report never says that a check is unaffected.** Met;
  `end_read` is not changed.
  `a_run_jobs_report_never_passes_an_unsigned_check`.

## The docs

`guides/pools.md` and `reference/state.md` were read against the specs,
and agree with them. `vale`, which tasks 6.1 and 6.2 name, was not run
again here. The outcome that task 1.1 names for the code before the change
was not repeated either.
