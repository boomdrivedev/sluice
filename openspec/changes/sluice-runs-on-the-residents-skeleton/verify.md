# Verify

The change `sluice-runs-on-the-residents-skeleton` on its branch at
`8cd94f14a`, cut from main at `028928cc5`, checked on 2026-12-03.

**Outcome: not archived.** The whole checks fail in one test of
`cli:tools`, so the change goes back to its code stage. OpenSpec's checks
pass, and the work meets each task and each scenario that was read.

## The whole checks

Run once, as CLAUDE.md names them for a place cut from main:
`sluice exec main`. It ran each check that the worktree's changes affect
since `028928c` on main, and exited 1.

```
Tasks: 35 completed (14 cached), 1 failed
failed: cli:tools
sluice's sandbox refused the run network-outbound /private/var/run/mDNSResponder (a name lookup, by git)
recorded 24 results under their keys for 8cd94f1
```

The test that failed, in `cli:tools`
(`cargo nextest run -p sluice --features tools --test end_to_end`):

```
FAIL [ 600.241s] (47/47) sluice::end_to_end resident::the_host_process_ends
thread 'resident::the_host_process_ends' panicked at
  .../weir-a609498a09e99006/4ab932d/crates/weir-resident/src/kit/mod.rs:158:9:
the test was still running at its limit of 600s
Summary [ 604.721s] 47 tests run: 46 passed, 1 failed, 3 skipped
```

The test, `crates/sluice/tests/end_to_end/resident.rs`, `the_host_process_ends`,
printed nothing more, so its output does not say which of its waits did not
end. The run also has sluice's sandbox refusing a name lookup by git. The
gate's policy gives the executor `network = "localhost"`. The output does
not say which test's git made the lookup.

Each other check passed:

| Check | Outcome |
|---|---|
| `cli:test` | 1304 tests run: 1304 passed |
| `cli:e2e` | passed, no `not ok` |
| `cli:tools` | 47 run: 46 passed, 1 failed (`resident::the_host_process_ends`), 3 skipped |
| `conformance:test` | 440 tests run: 440 passed |
| `core:test` | 186 tests run: 186 passed |
| `store:test` | 44 tests run: 44 passed, 1 skipped |
| `seams:test`, `forge:test`, `fakes:test`, `forge-fake:test` | 5, 2, 18 and 9 tests run, all passed |
| `root:lint`, `root:format`, `root:leaks-cases`, `root:changes`, `root:toolchain`, `root:versions`, `root:screenshots-scene` | passed |
| `nix:lint`, `nix:test`, `nix:typecheck` | passed |
| `plugin-herdr:test-dash`, `plugin-herdr:test-sh`, `plugin-sluice:hooks`, `plugin-sluice:lay-out` | passed |
| `root:specs`, `root:changes-cases`, `root:marketplace`, `root:next-version`, `root:release`, `models:typecheck`, `plugin-board:*`, `plugin-sluice:validate`, `plugin-herdr:manifest` | cached passes |

The checks were not run again, and nothing was fixed here.

## OpenSpec

- `openspec instructions apply --change sluice-runs-on-the-residents-skeleton --json`:
  `"total": 26, "complete": 26, "remaining": 0`. The items under "Workflow
  follow-up" have no checkbox and are not tasks.
- `openspec validate sluice-runs-on-the-residents-skeleton --strict`:
  `Change 'sluice-runs-on-the-residents-skeleton' is valid`.
- `openspec archive` was not run, as the whole checks fail.

## The tasks against the work

Each task was read against the branch's code.

- 1.1: every weir crate is at `4ab932dba7e9e4f0b9631b481fa0da7fd7dc59d3` in
  `Cargo.toml`, LiveStore at `fc59ceea`, with comments that name the revision
  and the claim. `weir-resident` with `kit` is a dev-dependency of `sluice`
  and `sluice-store`. `root:lint` passed.
- 1.2: `flake.nix` names new hashes under `weir-delivery-0.0.0` and
  `livestore-0.0.0` (`34aad187f`). `nix build .#default --no-link` was not
  run here.
- 2.1: `host_process/mod.rs` builds both runtimes with
  `weir_resident::tasks::runtime(BLOCKING_THREADS)`, and `BLOCKING_THREADS` is
  public.
- 2.4: `Stores::new(host, tasks)` takes the resident's `Tasks` and keeps a
  scope of them. The tests of `drive.rs` build it on the kit's tasks.
- 2.5: `Stopping` holds a `CancellationToken`, and
  `a_commands_pause_ends_at_its_stop` exists in `commands.rs`.
- 2.6: `IDLE_ASK` is `weir_resident::wait::BACKSTOP`.
- 3.6: `EdgeSupervisors` starts each supervisor through `Children` as a task
  of a scope, and its `end` aborts that task. `a_run_reads_as_starting_until_its_outcome`
  is in `runs.rs`.
- 3.7: `Children::own(&paths.dir, &owning, BLOCKING_THREADS)` has the comment
  that names `runs-max-counts-checks-only@2409f7ec2f4f` and the part departure
  from `workers-within-their-tools-limit@205585d82c6b`. `idle` reads
  `children.count()`. `workers.rs` is gone, and only `host_process/client.rs`
  names `process_wrap`.
- 3.8 and 4.2: `reference/state.md` names `host/children/` and the run's
  checks under the host. `reference/commands.md` has a row for
  `sluice host --stop`. `tests/leaks.sh` reads `*/sluice/host/children/*`.
  `vale` was not run here.
- 4.1: `Client::stop` sends `hand-over` with `ends`, then takes `host/lock`,
  and returns at once where no host answers. `main.rs` calls it for
  `sluice host --stop`.
- 5.1: `tests/support/guard.rs`, `tests/support/child.rs` and `Scratch` are
  gone. `serve_host` serves `sluice host` through `Kit::serve` with
  `sluice host --stop` as its stop command.

The other tasks are proved by the checks above, which passed apart from the
one test.

## The specs against the work

Each scenario has a test that reads what the scenario states.

| Spec | Scenario | Test |
|---|---|---|
| `resident-workers` | A dropped worker with a process of its own | `processes.rs`, `a_supervisor_dropped_with_its_task_ends_with_its_group` |
| `resident-workers` | A release command that leaves a process | `processes.rs`, `a_release_that_leaves_a_process_has_it_killed` |
| `resident-workers` | A check that leaves a process | `processes.rs`, `a_check_that_leaves_a_process_has_it_killed` |
| `host-process` | A stop while a combination is under test | `commands.rs`, `host_stop_waits_for_the_host_and_its_checks` |
| `host-process` | No host process | `commands.rs`, `host_stop_with_no_host_exits_at_once` |
| `test-children` | A test that leaves a run | `processes.rs`, `kit_end::a_kit_that_ends_while_checks_run_leaves_no_process` |
| `test-children` | A test that panics | `processes.rs`, `kit_end::a_kit_whose_test_panics_leaves_no_process` |
| `test-children` | A host in a session of its own | `processes.rs`, `kit_end::a_host_in_a_session_of_its_own_ends_with_the_kit` |
| `test-children` | Two tests at one time | `processes.rs`, `kit_end::two_kits_stop_only_their_own_hosts` |
| `test-children` | A leaked sleep | `.config/nextest.toml`, `leak-timeout = { period = "500ms", result = "pass" }` |

Each of these tests passed in the run above.

## Notes for the code stage

- `.config/nextest.toml`, line 8, says "The test support's guard fails a test
  that leaves a process." The guard is gone, and the modified requirement
  "The Rust test tasks report a leaked process" says that the kit ends what a
  test started.
- `tests/support/mod.rs` keeps a private `no_host_settings(kit)`, which task
  5.1 names among the helpers that go. It now makes its folder under
  `Kit::state()`, as 5.1 asks of `XDG_CONFIG_HOME`, so this note asks only
  whether the name should stay.
