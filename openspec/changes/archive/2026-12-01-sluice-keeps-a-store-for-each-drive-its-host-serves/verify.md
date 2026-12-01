# Verify: sluice-keeps-a-store-for-each-drive-its-host-serves

Branch `change/sluice-keeps-a-store-for-each-drive-its-host-serves` at
`968306d`, cut from `main` at `cb2d160`.

**Outcome: the work holds, and the change is archived.** main's gate passes,
OpenSpec reads every task done and the change valid, and each requirement and
scenario of the spec has code and a test that meets it.

## The whole checks

`sluice exec main`, run once, exited 0:

```
passed: 34 tasks (25 replayed)
recorded 9 results under their keys for 968306d
```

sluice ran the checks that the worktree's changes affect since `cb2d160`.
These tasks ran: `root:format`, `root:lint`, `root:toolchain`,
`root:changes`, `root:screenshots-scene`, `nix:typecheck`, `cli:test`,
`cli:e2e` and `cli:tools`. The others were replayed from passes recorded under
their keys, among them `store:test`, `core:test`, `seams:test`,
`fakes:test`, `conformance:test`, `root:specs` and `root:versions`.

- `cli:test`: 1233 tests run, 1233 passed, 11 skipped. The four tests of the
  drive's store through the binary are among them:
  `drive_store_holds_two_repositories_landings`,
  `drive_store_keeps_a_landing_across_a_hand_over`,
  `drive_store_that_cannot_be_written_holds_up_no_landing` and
  `drive_store_is_opened_by_no_second_host_process`.
- `cli:tools`: 378 tests run, 378 passed, 70 skipped. The conformance
  harness holds the records as `Bound` gives them, `Recorded<Records>`
  (task 5.9), so the target builds.
- `cli:e2e`: passed.

## OpenSpec

- `openspec instructions apply --change sluice-keeps-a-store-for-each-drive-its-host-serves --json`:
  `state: all_done`, 20 of 20 tasks complete.
- `openspec validate sluice-keeps-a-store-for-each-drive-its-host-serves --strict`:
  `Change 'sluice-keeps-a-store-for-each-drive-its-host-serves' is valid`.

## The spec's requirements against the work

Each requirement was read against the code and its tests, and each test named
below exists where the table says. The tests of `sluice-store` passed under
`store:test`, and the tests through the binary passed under `cli:test`.

| Requirement | Where the work meets it |
|---|---|
| sluice's store has one schema in sluice's repository | `schema/v1/` holds `shared.schema.json` and five events, each closed (`additionalProperties: false`) with its one `x-permission`: `Submitted` (`sluice.submit`), `Combined` (`sluice.test`), `Judged` (`sluice.judge`), `Blamed` (`sluice.judge`), `Landed` (`sluice.land`). `Landed` has an example for each of `tested`, `beside` and `elsewhere`. Tested by `the_generated_rust_is_what_weir_writes`, `each_example_reads_and_writes_back` and `each_event_defines_its_name` in `crates/sluice-store/tests/schema.rs`. |
| The committed Rust is what weir writes from the schema | `the_generated_rust_is_what_weir_writes` checks the committed `src/events/` against `weir_schema::check`. `an_event_added_to_the_schema_alone_fails_the_check` sees the check fail naming `v1.rs`. treefmt leaves `crates/sluice-store/src/events/**` out. |
| Each submission written is a submitted event | `written.rs`: `a_submitted_line_is_a_submitted_event` (scenario "A submit") and `a_pull_requests_submission_names_its_work` (scenario "A pull request taken in", work `pull/12`). Through the binary: `drive_store_holds_two_repositories_landings`. |
| Each combination put under test is a combined event | `a_testing_line_is_a_combined_event`, with submissions 4 and 5. |
| Each result of a combination is a judged event | `a_result_line_is_a_judged_event` and `a_failed_result_names_its_checks` (`cli:test`). The order after `v1.Combined` is held by `tests/lives.rs`. |
| Each blame is a blamed event | `a_blamed_line_is_a_blamed_event`. The order after `v1.Judged` is held by `a_blamed_life_is_in_the_store_in_order`. |
| Each landing is a landed event | `a_landed_line_lands_tested`, `a_landed_line_beside_lands_beside` and `a_found_landed_line_lands_elsewhere` (scenario "Work the branch already held"). |
| An event is committed only once its write stands | `Recorded::write` reads the write's events, has the records take the write, and commits the events only on `Written::Written`. A write with no changes gives no events. Tested by `a_write_taken_commits_its_events`, `a_refused_write_commits_nothing`, `a_write_that_changes_nothing_commits_nothing` and `a_landed_life_is_in_the_store_in_order`. |
| The branch's records stay the queue's records | `a_failing_store_leaves_the_write_standing`. Through the binary: `drive_store_that_cannot_be_written_holds_up_no_landing`, which sees the submission land, `sluice status` read it landed, and the log name the store and `main`. |
| A host that is not attached serves one drive, its own | `drive::of` answers `local`, and the store `sluice_local` is kept at `host/stores/sluice_local/` with no sync backend. Tested by `every_repository_is_of_the_drive_local`, `the_store_of_local_is_sluice_local_in_the_host_folder`, `a_store_reopened_holds_what_was_committed` and `drive_store_holds_two_repositories_landings`. |
| sluice host is the one process that opens the store | `Hosting.stores` is shut at the end of the host process's run and before it hands over (`host_process/mod.rs`). Tested by `drive_store_keeps_a_landing_across_a_hand_over` and `drive_store_is_opened_by_no_second_host_process`. |
| The store holds only what its events name | `an_event_holds_no_path_session_or_trace`, and every event's schema is closed. |

## Observation, not a failure

The new tests in `crates/sluice/tests/host_process.rs` wait with
`within(60, …)` and `within(120, …)`. These are real-time bounds, which
`a-gate-test-asserts-no-real-time-bound` rules out. They follow the pattern
that the file already uses everywhere, so this change adds no new departure.
