# Verify

The change `sluice-runs-on-the-residents-skeleton` on its branch at
`52e2e7f20`, cut from main at `028928cc5`, checked on 2026-12-03.

**Outcome: archived.** The whole checks pass, OpenSpec's checks pass, and
the work meets each task and each scenario of the change's specs.

## The whole checks

Run once, as CLAUDE.md names them for a place cut from main:
`sluice exec main`. It ran each check that the worktree's changes affect
since `028928c` on main, and exited 0.

```
Tasks: 36 completed (21 cached)
replayed with no result sluice recorded: cli:test; running them again
     Summary [   8.516s] 1309 tests run: 1309 passed, 0 skipped
passed: 36 tasks (20 replayed)
recorded 16 results under their keys for 52e2e7f
exit 0
```

| Check | Outcome |
|---|---|
| `cli:test` | 1309 tests run: 1309 passed. sluice ran it again, as moon's cache had no result that sluice recorded, and it passed again |
| `cli:tools` | 44 tests run: 44 passed (2 leaky), 3 skipped |
| `cli:e2e` | 44 `ok`, no `not ok` |
| `conformance:test` | 440 tests run: 440 passed |
| `core:test` | 186 tests run: 186 passed |
| `store:test` | 44 tests run: 44 passed, 1 skipped |
| `seams:test`, `forge:test`, `fakes:test`, `forge-fake:test` | 5, 2, 18 and 9 tests run, all passed |
| `root:lint`, `root:format`, `root:changes`, `root:toolchain`, `root:screenshots-scene`, `nix:typecheck` | passed |
| `root:specs` | 96 passed, 0 failed (cached) |
| `root:leaks-cases`, `root:changes-cases`, `root:marketplace`, `root:next-version`, `root:release`, `root:versions`, `nix:lint`, `nix:test`, `models:typecheck`, `plugin-board:*`, `plugin-herdr:*`, `plugin-sluice:*` | cached passes |

`resident::the_host_process_ends`, which the check-tools tier stopped at
its 600s limit at `8cd94f14a`, passed in 10.5s. The two leaky tests,
`commands::overview::the_watch_serves_the_folders_on_its_input` and
`git::sluice_protect_and_its_hook_through_sluice_host`, are reported and
pass, as the modified requirement "The Rust test tasks report a leaked
process" states. No refusal by sluice's sandbox is in the run.

The checks were not run again, and nothing was fixed here.

## OpenSpec

- `openspec instructions apply --change sluice-runs-on-the-residents-skeleton --json`:
  `"total": 41, "complete": 41, "remaining": 0`. The items under "Workflow
  follow-up" have no checkbox and are not tasks.
- `openspec validate sluice-runs-on-the-residents-skeleton --strict`:
  `Change 'sluice-runs-on-the-residents-skeleton' is valid`.

## The tasks against the work

Each task was read against the branch's code. The tests that a task names
passed in the run above.

- 1.1: `Cargo.lock` takes weir at `4ab932dba7e9e4f0b9631b481fa0da7fd7dc59d3`
  and livestore-contrib at `fc59ceea48433714d97ba23bd27273d40aac11a2`.
  `root:lint` passed.
- 1.2: `flake.nix` names hashes under `weir-delivery-0.0.0` and
  `livestore-0.0.0`. `nix build .#default.cargoDeps --no-link` built the
  vendored crates, so the hashes hold. The whole package was not built.
- 1.3, 3.15: `root:changes` passed. design.md has "A run whose host was
  killed has no outcome".
- 2.1, 2.6: `host_process/mod.rs` builds both runtimes with
  `weir_resident::tasks::runtime(BLOCKING_THREADS)`, `BLOCKING_THREADS` is
  public, and `IDLE_ASK` is `weir_resident::wait::BACKSTOP`.
- 2.5: `a_commands_pause_ends_at_its_stop` is in `commands.rs`.
- 3.2: no `worker_output` remains.
- 3.6: `own_from_env` is gone. `a_run_reads_as_starting_until_its_outcome`
  is in `runs.rs`, and `a_supervisor_that_never_holds_its_run_is_ended` in
  `tests/end_to_end/processes.rs`.
- 3.7: `Children::own(&paths.dir, &owning, BLOCKING_THREADS)` has the
  comment that names `runs-max-counts-checks-only@2409f7ec2f4f` and the part
  departure from `workers-within-their-tools-limit@205585d82c6b`. Only
  `host_process/client.rs` names `process_wrap`.
- 3.8, 4.2: `tests/leaks.sh` reads `*/sluice/host/children/*`,
  `reference/state.md` names `host/children/`, and `reference/commands.md`
  has a row for `sluice host --stop`. `vale` was not run here.
- 3.9: `sluice supervise` writes `runs::HELD` on its standard output, and
  the edge reads that line.
- 3.10, 3.13: `a_pool_supervisor_that_never_holds_its_run_is_ended` and
  `a_pool_supervisor_is_let_go_once_its_run_has_ended` are in `runs.rs`.
  `a_supervisor_that_never_starts_is_ended` and `NeverStarts` are gone.
- 3.11: `a_release_that_leaves_a_process_has_it_killed`,
  `a_supervisor_dropped_with_its_task_ends_with_its_group` and
  `a_check_that_leaves_a_process_has_it_killed` are gone, and the change has
  no delta of `resident-workers`.
- 3.14: `Programs::supervisors` gives the seam with no `Option`.
- 5.1, 5.10: `no_host_settings`, `serve_host`, `set_version`, the support's
  `#![allow(dead_code)]` and `Silent` and `Count` are gone, and each test
  binary takes `pub mod support`.
- 5.8: `Room::seeing` is gone from the library, and `tests/support/roomed.rs`
  keeps its own `Roomed`.
- 5.9: `support::Watched` waits on a mark of its own before it is made.
  `until_changed`, `Said` and `until_there` are gone. `.config/nextest.toml`
  says that the test's kit ends what the test started.
- 5.11: no test of `retry.rs` or `host_process/room.rs` runs in `kit::run`.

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
| `test-children` | A leaked sleep | `.config/nextest.toml`, `leak-timeout = { period = "500ms", result = "pass" }`; the run above names two leaky tests and passes them |

## A note

`tests/support/mod.rs`, at `version()`, still says "unless [`set_version`]
gave it another", and its thread's `VERSION` has nothing that sets it, now
that `set_version` is gone. No requirement reads it.
