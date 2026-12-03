# Verify

The change `sluice-runs-on-the-residents-skeleton` on its branch at
`2eba56271`, cut from main at `028928cc5`, checked on 2026-12-03.

**Outcome: archived.** The whole checks pass, OpenSpec's checks pass, and
the work meets each task and each scenario of the change's specs.

## The whole checks

Run once, as CLAUDE.md names them for a place cut from main:
`sluice exec main`. It ran each check that the worktree's changes affect
since `028928c` on main, and exited 0.

```
Tasks: 36 completed (20 cached)
replayed with no result sluice recorded: cli:test, root:lint; running them again
 cli:test |      Summary [   9.753s] 1313 tests run: 1313 passed, 0 skipped
passed: 36 tasks (18 replayed)
recorded 18 results under their keys for 2eba562
exit 0
```

| Check | Outcome |
|---|---|
| `cli:test` | 1313 tests run: 1313 passed. sluice ran it again, as moon's cache had no result that sluice recorded, and it passed again |
| `cli:tools` | 44 tests run: 44 passed, 3 skipped |
| `cli:e2e` | 44 `ok`, no `not ok` |
| `root:lint` | passed, run again for the same cause as `cli:test` |
| `conformance:test` | 440 tests run: 440 passed |
| `core:test` | 186 tests run: 186 passed |
| `store:test` | 44 tests run: 44 passed, 1 skipped |
| `seams:test`, `forge:test`, `fakes:test`, `forge-fake:test` | 5, 2, 18 and 9 tests run, all passed |
| `root:format`, `root:changes`, `root:toolchain`, `root:versions`, `root:screenshots-scene`, `nix:typecheck`, `nix:test` | passed |
| `root:specs` | 96 passed, 0 failed (cached) |
| `root:leaks-cases`, `root:changes-cases`, `root:marketplace`, `root:next-version`, `root:release`, `models:typecheck`, `nix:lint`, `plugin-board:*`, `plugin-herdr:*`, `plugin-sluice:*` | cached passes |

`resident::the_host_process_ends` passed in 15.2s. No test was reported
as leaky in this run. The four tests of `plugin-herdr` that need `ps`
skip, as the sandbox refuses `ps`, and their tasks pass from cache.

The checks were not run again, and nothing was fixed here.

## OpenSpec

- `openspec instructions apply --change sluice-runs-on-the-residents-skeleton --json`:
  `"total": 48, "complete": 48, "remaining": 0`, state `all_done`.
- `openspec validate sluice-runs-on-the-residents-skeleton --strict`:
  `Change 'sluice-runs-on-the-residents-skeleton' is valid`.

## The tasks against the work

Each task was read against the branch's code. The tests that a task names
passed in the run above.

- 1.1 to 1.3: `Cargo.toml` and `Cargo.lock` take every weir crate at
  `fb6e9003a0214ffb1857bdd1a581f1d5f15c5ea9`, and the comment names the
  revision and why. `weir-resident` with the feature `kit` is a
  dev-dependency of `sluice` and `sluice-store`. `flake.nix` names the hash
  of weir under `weir-delivery-0.0.0`. Neither `flake.nix` nor `Cargo.lock`
  changed since `4f6189240`, where `nix build .#default.cargoDeps --no-link`
  built the vendored crates, so the hash holds. The proposal, design.md
  and tasks name `fb6e9003` and no earlier revision as the pin.
  `root:lint` and `root:changes` passed.
- 2.1, 2.6: both runtimes are `weir_resident::tasks::runtime(BLOCKING_THREADS)`,
  `BLOCKING_THREADS` is public, and `IDLE_ASK` is `weir_resident::wait::BACKSTOP`.
- 2.5: `a_commands_pause_ends_at_its_stop` passed.
- 2.7, 2.8: the daemon's wait for its place and the core calls of
  `host_process/` run through `Tasks::core`.
- 2.11: the core calls that answer a client or a hook run through
  `Tasks::core_caught`, and no `catch_unwind` is in a crate's `src/`;
  the one in `tests/end_to_end/processes.rs` catches the panic of
  `kit_end::a_kit_whose_test_panics_leaves_no_process`'s inner kit.
  `a_judgment_that_panics_is_said_and_the_next_is_judged` and
  `a_finding_that_panics_answers_its_words_and_is_found_again` passed.
- 2.12: `a_connection_that_ends_by_a_panic_is_not_counted` passed.
- 2.13: `a_read_after_a_panicked_read_answers` polls each ask once with
  `now_or_never`, which puts the read's call in flight and joins the
  second ask to it, then opens the gate, with no `settle()` and no spawn.
  It passed in both runs of `cli:test`.
- 3.2: no `worker_output` remains.
- 3.3: `Programs::of_command` gives a command `AsStd`, which runs each call
  as std's `Command` runs it, its input from `tempfile::tempfile()`, and a
  call with a limit through `weir_bounded::output_given`. `OnFirstChild`,
  `programs::direct` and `Programs::direct` are gone. `gh auth token`
  (`profiles/mod.rs`), `git symbolic-ref` (`init.rs`), and the starts of
  `sluice` and `wt` in `profiles/worktrunk/mod.rs` and `wt_submit.rs` are
  std's `Command`, with no `Direct`. `DirectSupervisors::new` takes a state
  folder and makes its `Direct` there at a supervisor's start, through
  `direct_on`. `release::a_worktrees_release_runs_in_sluice_host` reads the
  state folder unchanged after a release with nothing to free, and passed.
- 3.5: `sluice supervise` makes its `Direct` on `host_state()` through
  `direct_on`.
- 3.6: `own_from_env` is gone, and `a_run_reads_as_starting_until_its_outcome`
  passed.
- 3.7: `crates/sluice/src/workers.rs` is gone, and only
  `host_process/client.rs` names `process_wrap`.
- 3.8, 4.2: the site pages and `tests/leaks.sh` did not change since
  `4f6189240`, where they named `host/children/` and `sluice host --stop`
  and vale gave 0 warnings.
- 3.10, 3.13: `a_pool_supervisor_that_never_holds_its_run_is_ended` and
  `a_pool_supervisor_is_let_go_once_its_run_has_ended` passed, each with
  `DirectSupervisors` on the kit's state folder.
- 3.16: `a_real_supervisor_is_heard_by_its_word_and_a_host_stop_leaves_no_result`
  and `host_stop_waits_for_the_host_and_its_checks` passed.
- 3.17: no `yield_now` is in `runs.rs`. The units of a stop wait for the
  edge's stop, and `a_supervisor_ended_while_it_starts_is_ended_with_its_grace`
  reads that no outcome was told once the end returns. All three passed.
- 4.1: `host_stop_waits_for_the_host_and_its_checks` and
  `host_stop_with_no_host_exits_at_once` passed.
- 5.1: `tests/support/guard.rs` and `tests/support/child.rs` are gone.
- 5.7: the four tests of `kit_end::` passed in `cli:tools`.
- 5.10, 5.13: `root:lint` passed with no `#![allow(dead_code)]` in
  `tests/support/`.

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

- `host_process/joined.rs` keeps `settle()`, ten `yield_now`s, in four
  of its other tests, as on main. Task 2.13 covers
  `a_read_after_a_panicked_read_answers` alone, which no longer uses it.
- A pool's job is a command: its git calls run through `AsStd`, as on
  main, and only its run's supervisor starts through a `Direct`, as
  design.md's "A run's supervisor and a pool's job start their children
  through Direct" states.
