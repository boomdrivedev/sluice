# Verify

The change `sluice-runs-on-the-residents-skeleton` on its branch at
`4f6189240`, cut from main at `028928cc5`, checked on 2026-12-03.

**Outcome: archived.** The whole checks pass, OpenSpec's checks pass, and
the work meets each task and each scenario of the change's specs.

## The whole checks

Run once, as CLAUDE.md names them for a place cut from main:
`sluice exec main`. It ran each check that the worktree's changes affect
since `028928c` on main, and exited 0.

```
Tasks: 36 completed (20 cached)
replayed with no result sluice recorded: cli:test, cli:tools, root:lint; running them again
cli:tools |      Summary [  40.465s] 44 tests run: 44 passed (2 leaky), 3 skipped
 cli:test |      Summary [   8.978s] 1313 tests run: 1313 passed, 0 skipped
passed: 36 tasks (17 replayed)
recorded 19 results under their keys for 4f61892
exit 0
```

| Check | Outcome |
|---|---|
| `cli:test` | 1313 tests run: 1313 passed. sluice ran it again, as moon's cache had no result that sluice recorded, and it passed again |
| `cli:tools` | 44 tests run: 44 passed (2 leaky), 3 skipped. Run again for the same cause, and passed again |
| `cli:e2e` | 44 `ok`, no `not ok` |
| `root:lint` | passed, run again for the same cause |
| `conformance:test` | 440 tests run: 440 passed |
| `core:test` | 186 tests run: 186 passed |
| `store:test` | 44 tests run: 44 passed, 1 skipped |
| `seams:test`, `forge:test`, `fakes:test`, `forge-fake:test` | 5, 2, 18 and 9 tests run, all passed |
| `root:format`, `root:changes`, `root:toolchain`, `root:versions`, `root:screenshots-scene`, `nix:typecheck`, `nix:lint`, `nix:test` | passed |
| `root:specs` | 96 passed, 0 failed (cached) |
| `root:leaks-cases`, `root:changes-cases`, `root:marketplace`, `root:next-version`, `root:release`, `models:typecheck`, `plugin-board:*`, `plugin-herdr:*`, `plugin-sluice:*` | cached passes |

The two leaky tests, `forge::the_github_seam_over_http` and
`git::the_branch_protection_against_real_git`, are reported and pass, as
the modified requirement "The Rust test tasks report a leaked process"
states. `resident::the_host_process_ends` passed in 10.2s. No refusal by
sluice's sandbox is in the run.

The checks were not run again, and nothing was fixed here.

## OpenSpec

- `openspec instructions apply --change sluice-runs-on-the-residents-skeleton --json`:
  `"total": 49, "complete": 49, "remaining": 0`, state `all_done`. The
  items under "Workflow follow-up" have no checkbox and are not tasks.
- `openspec validate sluice-runs-on-the-residents-skeleton --strict`:
  `Change 'sluice-runs-on-the-residents-skeleton' is valid`.

## The tasks against the work

Each task was read against the branch's code. The tests that a task names
passed in the run above.

- 1.1 to 1.4: `Cargo.toml` and `Cargo.lock` take every weir crate at
  `fb6e9003a0214ffb1857bdd1a581f1d5f15c5ea9`, and the comment names the
  revision and why. `flake.nix` names the hash of weir at `fb6e9003` under
  `weir-delivery-0.0.0`. `nix build .#default.cargoDeps --no-link` built
  the vendored crates, so the hashes hold; the whole package was not
  built. The proposal and design.md name `fb6e9003`. `root:lint` and
  `root:changes` passed.
- 2.1, 2.6: both runtimes are `weir_resident::tasks::runtime(BLOCKING_THREADS)`,
  `BLOCKING_THREADS` is public, and `IDLE_ASK` is `weir_resident::wait::BACKSTOP`.
- 2.5: `a_commands_pause_ends_at_its_stop` passed.
- 2.7, 2.8: the daemon's wait for its place and the binding of the host's
  settings run through `Tasks::core`.
- 2.11: twelve core calls run through `Tasks::core_caught`: the judgment,
  the hook's write, the hooks folder's finding, the command and its
  worktree's top, the start lock, the results, the folder's resolve, the
  read and the overview document, the wait and the change. No
  `catch_unwind` is in `crates/`. `a_judgment_that_panics_is_said_and_the_next_is_judged`
  and `a_finding_that_panics_answers_its_words_and_is_found_again` passed.
- 2.12: `Connections` is in `host_process/mod.rs`, and
  `a_connection_that_ends_by_a_panic_is_not_counted` passed.
- 2.13: `a_read_after_a_panicked_read_answers` passed.
- 3.2: no `worker_output` remains.
- 3.5: `sluice supervise`'s `end_group`, `forget` and `Watch` are gone.
  The `end_group` of `Processes` stays for `Runs::end`, which ends a run's
  checks as on main (task 3.9).
- 3.6: `own_from_env` is gone, and `a_run_reads_as_starting_until_its_outcome`
  passed.
- 3.7: `crates/sluice/src/workers.rs` is gone, and only
  `host_process/client.rs` names `process_wrap`.
- 3.8, 4.2: `tests/leaks.sh` reads `*/sluice/host/children/*`,
  `reference/state.md` names `host/children/`, and `reference/commands.md`
  has a row for `sluice host --stop`. `vale` over the two pages: 0 errors,
  0 warnings, 59 suggestions.
- 3.10, 3.13: `a_pool_supervisor_that_never_holds_its_run_is_ended` and
  `a_pool_supervisor_is_let_go_once_its_run_has_ended` passed.
- 3.16: the end-to-end `a_supervisor_that_never_holds_its_run_is_ended` is
  gone. `a_real_supervisor_is_heard_by_its_word_and_a_host_stop_leaves_no_result`
  starts the real `sluice supervise` on the edge through `Children` owned on
  a state folder of its own, and passed, as did
  `host_stop_waits_for_the_host_and_its_checks`.
- 3.17: the helper `heard` is gone, and the two units of a stop wait for
  `edge.runs.stop()`. Both passed.
- 4.1: `host_stop_waits_for_the_host_and_its_checks` and
  `host_stop_with_no_host_exits_at_once` passed.
- 5.1: `tests/support/guard.rs` and `tests/support/child.rs` are gone.
- 5.7: the four tests of `kit_end::` passed in `cli:tools`.
- 5.9: `support::until_path` waits through `support::Watched`.
- 5.10, 5.13: `tests/support/` holds `kit.rs`, `folders.rs`,
  `isolation.rs`, `fake_host.rs` with `fake_host/roomed.rs`, `http.rs`,
  `aws.rs`, `aws_here.rs`, `fake_http.rs` and `mod.rs`, and none of them
  allows dead code. `set_version`, `owing_for` and `OnDisk::repository` are
  gone.
- 5.11, 5.12: no unit of `retry.rs` or `host_process/room.rs` runs in
  `kit::run`, and neither do `ending`'s unit,
  `a_folder_in_no_worktree_has_no_top` or
  `a_revision_reads_as_the_commit_git_verifies`.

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

## Notes

These do not fail a task or a scenario.

- `a_supervisor_ended_while_it_starts_is_ended_with_its_grace` in
  `runs.rs` keeps one `tokio::task::yield_now()` before it reads that no
  outcome was told. It is no spin, and the read holds without it:
  `EdgeSupervisors::end` returns only once the edge's task of the start
  has ended.
- `crates/sluice/tests/profiles/forge/github.rs`, which the end-to-end
  set takes as `mod github`, keeps `#![allow(dead_code)]`, as on main. It
  is not part of `tests/support/`, which task 5.13 covers.
