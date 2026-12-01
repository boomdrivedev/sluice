# Verify: sluice-keeps-a-store-for-each-drive-its-host-serves

Branch `change/sluice-keeps-a-store-for-each-drive-its-host-serves` at
`3e674c9`, cut from `main` at `cb2d160`.

**Outcome: not archived.** main's gate fails on `cli:tools`, which does not
compile. The change goes back to its code stage.

## The whole checks

`sluice exec main`, run once, exited 1.

`Tasks: 33 completed (1 cached), 1 failed`, then `failed: cli:tools`.

Every other task of main's gate passed. These include `root:format`,
`root:lint`, `root:toolchain`, `root:versions`, `root:specs`, `root:changes`,
`nix:typecheck`, `nix:test`, `seams:test`, `core:test`, `fakes:test`,
`conformance:test` and `store:test` (28 of 28 passed). `cli:test` passed
1233 of 1233, with 11 skipped, and it passed again when sluice ran it a
second time. `cli:e2e` also passed.

### What fails: `cli:tools`

The integration tests built with the `tools` feature do not compile:

```
error[E0308]: mismatched types
   --> crates/sluice/tests/profiles/conformance.rs:564:13
    |
564 |             state,
    |             ^^^^^ expected `Records`, found `Recorded<Records>`
    |
    = note: expected struct `Records`
               found struct `sluice_store::recorded::Recorded<Records>`
error: could not compile `sluice` (test "conformance") due to 1 previous error
```

`6789ca0` changed `Bound::state` from `records::Records` to
`Recorded<records::Records>`. The conformance harness in
`crates/sluice/tests/profiles/conformance.rs` still builds its seams from a
`Bound` and puts `state` in a field that expects `Records`. That test target
builds only with `--features tools`, so `cli:test` does not see it, and only
`cli:tools` fails. Task 5.3 is proved by `cli:test` alone, so it did not
catch this.

### sluice's summary of the failure

The run ends with this line:

```
sluice's sandbox refused the run network-outbound /private/var/run/mDNSResponder (a name lookup, by git)
```

The only error in the log is the compile error above, and the log has no
other line about a name lookup. So sluice gives the sandbox's refusal as the
reason for the failure, but the log shows a compile error. The compile error
fails `cli:tools` with or without the refusal. Whether sluice blames the
wrong cause here is for sluice's maintainers to look at. It does not change
this verdict.

## OpenSpec

- `openspec instructions apply --change sluice-keeps-a-store-for-each-drive-its-host-serves --json`:
  `state: all_done`, 19 of 19 tasks complete.
- `openspec validate sluice-keeps-a-store-for-each-drive-its-host-serves --strict`:
  `Change 'sluice-keeps-a-store-for-each-drive-its-host-serves' is valid`.

## The spec's requirements against the work

These were read against the code and its tests. Except for `cli:tools`,
every test named below ran and passed in the gate run above.

| Requirement | Where the work meets it |
|---|---|
| sluice's store has one schema in sluice's repository | `schema/v1/`: five closed events (`additionalProperties: false`), each with its one `x-permission` as the spec names it. Tested by `the_generated_rust_is_what_weir_writes`, `each_example_reads_and_writes_back` and `each_event_defines_its_name`. |
| The committed Rust is what weir writes from the schema | `tests/schema.rs`: `the_generated_rust_is_what_weir_writes` and `an_event_added_to_the_schema_alone_fails_the_check`. treefmt leaves `src/events/**` out. |
| Each submission written is a submitted event | `written.rs`: `a_submitted_line_is_a_submitted_event` and `a_pull_requests_submission_names_its_work`. Through the binary: `drive_store_holds_two_repositories_landings`. |
| Each combination put under test is a combined event | `a_testing_line_is_a_combined_event`, with submissions 4 and 5. |
| Each result of a combination is a judged event | `a_result_line_is_a_judged_event` and `a_failed_result_names_its_checks`. The order after `v1.Combined` is held by `tests/lives.rs`. |
| Each blame is a blamed event | `a_blamed_line_is_a_blamed_event`. The order after `v1.Judged` is held by `a_blamed_life_is_in_the_store_in_order`. |
| Each landing is a landed event | `a_landed_line_lands_tested`, `a_landed_line_beside_lands_beside` and `a_found_landed_line_lands_elsewhere`. |
| An event is committed only once its write stands | `Recorded::write` reads the events, writes the records, and commits only on `Written::Written`. Tested by `a_refused_write_commits_nothing`, `a_write_that_changes_nothing_commits_nothing` and `a_landed_life_is_in_the_store_in_order`. |
| The branch's records stay the queue's records | `a_failing_store_leaves_the_write_standing`. Through the binary: `drive_store_that_cannot_be_written_holds_up_no_landing`. |
| A host that is not attached serves one drive, its own | `drive::of` returns `local`, and the store is `sluice_local` in `host/stores/`. Tested by `every_repository_is_of_the_drive_local`, `the_store_of_local_is_sluice_local_in_the_host_folder` and `drive_store_holds_two_repositories_landings`. |
| sluice host is the one process that opens the store | `Hosting.stores` is shut at the end of `run_holding` and in `start_afresh` before a hand-over. Tested by `drive_store_keeps_a_landing_across_a_hand_over` and `drive_store_is_opened_by_no_second_host_process`. |
| The store holds only what its events name | `an_event_holds_no_path_session_or_trace`, and every schema object is closed. |

Each requirement and scenario has code and a test that meets it. What does
not hold is the gate: the change breaks the build of a test target that
`cli:tools` compiles.

## Observation, not a failure

The new tests in `crates/sluice/tests/host_process.rs` wait with
`within(60, …)` and `within(120, …)`. These are real-time bounds, and
`a-gate-test-asserts-no-real-time-bound` rules them out. They follow the
pattern the file already uses everywhere, so this change does not add a
new departure.

## What the code stage must do

Make `crates/sluice/tests/profiles/conformance.rs` build against
`Bound::state: Recorded<Records>`. For example, give the harness's field
the type `Recorded<Records>`. `Recorded` derefs to the records, so the
harness can still read them through it. Then pass `sluice exec main`, with
`cli:tools` among its checks.
