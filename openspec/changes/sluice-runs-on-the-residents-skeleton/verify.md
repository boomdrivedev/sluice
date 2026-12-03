# Verify

The change `sluice-runs-on-the-residents-skeleton` on its branch at
`40595171e`, cut from main at `028928cc5`, checked on 2026-12-03.

**Outcome: archived.** The whole checks pass, OpenSpec's checks pass, and
the work meets each task and each scenario of the change's specs.

## The whole checks

Run once, as CLAUDE.md names them for a place cut from main:
`sluice exec main`. It ran each check that the worktree's changes affect
since `028928c` on main, and exited 0.

```
Tasks: 36 completed (31 cached)
replayed with no result sluice recorded: plugin-herdr:test-dash, plugin-herdr:test-sh; running them again
▮▮▮▮ plugin-herdr:test-dash (1m 11s 124ms, 52627853)
▮▮▮▮ plugin-herdr:test-sh (1m 13s 855ms, a1dd5a70)
passed: 36 tasks (29 replayed)
recorded 7 results under their keys for 4059517
exit 0
```

| Check | Outcome |
|---|---|
| `plugin-herdr:test-sh`, `plugin-herdr:test-dash` | each group passed: 38 passed and 2 skipped, 39 passed and 1 skipped, 39 passed and 0 skipped, 38 passed and 1 skipped. sluice ran both again, as moon's cache had no result that sluice recorded, and they passed again. `watch: three servers, two repositories, four processes` and `watch: ten repositories, four processes` ran and passed under both shells |
| `cli:test` | 1313 tests run: 1313 passed (replayed) |
| `cli:tools` | 44 tests run: 44 passed, 3 skipped (replayed) |
| `cli:e2e` | 44 `ok`, no `not ok` |
| `conformance:test` | 440 tests run: 440 passed (replayed) |
| `core:test` | 186 tests run: 186 passed (replayed) |
| `store:test` | 44 tests run: 44 passed, 1 skipped (replayed) |
| `seams:test`, `forge:test`, `fakes:test`, `forge-fake:test` | 5, 2, 18 and 9 tests run, all passed (replayed) |
| `root:format`, `root:changes`, `root:toolchain`, `root:screenshots-scene` | passed |
| `root:specs` | 96 passed, 0 failed (replayed) |
| `root:lint`, `root:versions`, `root:leaks-cases`, `root:changes-cases`, `root:marketplace`, `root:next-version`, `root:release`, `models:typecheck`, `nix:typecheck`, `nix:lint`, `nix:test`, `plugin-board:*`, `plugin-sluice:*`, `plugin-herdr:manifest` | replayed passes |

`resident::the_host_process_ends` passed in 15.2s. No test was reported
as leaky. The four tests of `plugin-herdr` that need `ps` skip in each
shell, as the sandbox refuses `/bin/ps`: `a killed watcher's sources are
ended`, `a killed watcher's source ends`, `a source is known without
ps's start times` and `a watcher stops only its own sources`.

The checks were not run again, and nothing was fixed here.

## OpenSpec

- `openspec instructions apply --change sluice-runs-on-the-residents-skeleton --json`:
  `"total": 49, "complete": 49, "remaining": 0`, state `all_done`.
- `openspec validate sluice-runs-on-the-residents-skeleton --strict`:
  `Change 'sluice-runs-on-the-residents-skeleton' is valid`.

## The tasks against the work

Each task was read against the branch's code. The tests that a task names
passed in the run above, run or replayed.

- 1.1 to 1.3: `Cargo.toml` takes `weir-delivery`, `weir-pack`,
  `weir-bounded`, `weir-schema`, `weir-resident` and `weir-attach` at
  `fb6e9003a0214ffb1857bdd1a581f1d5f15c5ea9`, and its comment names the
  revision and why. `flake.nix` names the hash of weir under
  `weir-delivery-0.0.0`. The proposal and design.md ("sluice takes weir at
  fb6e9003") name `fb6e9003`. `root:lint` and `root:changes` passed.
- 2.1, 2.6: `sluice host` and `sluice daemon` build their runtimes with
  `weir_resident::tasks::runtime(BLOCKING_THREADS)`, `BLOCKING_THREADS` is
  `pub const`, and `IDLE_ASK` is `weir_resident::wait::BACKSTOP`.
- 2.5: `a_commands_pause_ends_at_its_stop` passed.
- 2.7, 2.8: the daemon's wait for its place and the core calls of
  `host_process/` run through `Tasks::core`.
- 2.11: no `catch_unwind` is in a crate's `src/`.
  `a_judgment_that_panics_is_said_and_the_next_is_judged` and
  `a_finding_that_panics_answers_its_words_and_is_found_again` passed.
- 2.12: `a_connection_that_ends_by_a_panic_is_not_counted` passed.
- 2.13: `a_read_after_a_panicked_read_answers` polls each ask once with
  `now_or_never`, which puts the read's call in flight and joins the
  second ask to it, then opens the gate, with no `settle()` and no spawn.
  It passed.
- 3.2: no `worker_output` remains.
- 3.3: `OnFirstChild` and `Programs::direct` are gone.
  `release::a_worktrees_release_runs_in_sluice_host` passed.
- 3.6: `own_from_env` is gone, and `a_run_reads_as_starting_until_its_outcome`
  passed.
- 3.7: `crates/sluice/src/workers.rs` is gone, and only
  `host_process/client.rs` names `process_wrap`.
- 3.8, 4.2: `reference/state.md` names `host/children/`, `tests/leaks.sh`
  reads `*/sluice/host/children/*`, and `reference/commands.md` gives
  `sluice host --stop` its row. `root:leaks-cases` passed.
- 3.10, 3.13: `a_pool_supervisor_that_never_holds_its_run_is_ended` and
  `a_pool_supervisor_is_let_go_once_its_run_has_ended` passed.
- 3.10, 3.17: `NeverStarts` and the edge's helper `heard` are gone from
  `src/`, and no `yield_now` is in `runs.rs`.
- 3.11: `a_release_that_leaves_a_process_has_it_killed`,
  `a_supervisor_dropped_with_its_task_ends_with_its_group` and
  `a_check_that_leaves_a_process_has_it_killed` are gone, and the change
  has no `resident-workers` delta.
- 3.16: `a_real_supervisor_is_heard_by_its_word_and_a_host_stop_leaves_no_result`
  and `host_stop_waits_for_the_host_and_its_checks` passed.
- 4.1: `host_stop_waits_for_the_host_and_its_checks` and
  `host_stop_with_no_host_exits_at_once` passed.
- 5.1: `tests/support/guard.rs` and `tests/support/child.rs` are gone, and
  no test defines or calls `Scratch`, `test_user_scratch`, `soon`,
  `kill_host_process` or `no_host_settings`.
- 5.7: the four tests of `kit_end::` passed in `cli:tools`.
- 5.9: `until_changed` and `until_there` are gone. Each test that waits on
  a path waits through `support::until_path`, which waits on
  `support::Watched`. `resident::the_host_process_ends` passed.
- 5.10, 5.13: `root:lint` passed with no `#![allow(dead_code)]` in
  `tests/support/`.
- 5.14: in `plugins/herdr/tests/run.sh`, `tree_of` gives each process
  under a pid at any depth, and `doing` gives that tree under the watcher
  and the last 20 lines of `watch.log`. Each failure of
  `watch: three servers, two repositories, four processes` and
  `watch: ten repositories, four processes` gives `doing` of the watcher,
  whose pid each test reads once `ensured` has seen it hold the lease.
  Both tests passed in `plugin-herdr:test-sh` and
  `plugin-herdr:test-dash`.

## The specs against the work

Each scenario has a test that reads what the scenario states, and each of
these passed in the run above.

| Spec | Scenario | Test |
|---|---|---|
| `host-process` | A stop while a combination is under test | `commands.rs`, `host_stop_waits_for_the_host_and_its_checks` |
| `host-process` | No host process | `commands.rs`, `host_stop_with_no_host_exits_at_once` |
| `test-children` | A test that leaves a run | `processes.rs`, `kit_end::a_kit_that_ends_while_checks_run_leaves_no_process` |
| `test-children` | A test that panics | `processes.rs`, `kit_end::a_kit_whose_test_panics_leaves_no_process` |
| `test-children` | A host in a session of its own | `processes.rs`, `kit_end::a_host_in_a_session_of_its_own_ends_with_the_kit` |
| `test-children` | Two tests at one time | `processes.rs`, `kit_end::two_kits_stop_only_their_own_hosts` |
| `test-children` | A leaked sleep | `.config/nextest.toml`, `leak-timeout = { period = "500ms", result = "pass" }`: nextest names a leaky test and does not fail it. The scenario is as on main; the requirement changes only what ends the process, the kit in place of the guard |

## Notes

These do not fail a task or a scenario.

- `host_process/joined.rs` keeps `settle()`, ten `yield_now`s, in its
  other tests, as on main. Task 2.13 covers
  `a_read_after_a_panicked_read_answers` alone, which does not use it.
- The tests of `plugin-herdr` that need `ps` skip in the sandbox, so the
  gate's run reads them only where `ps` runs.
