# Verify

The change `sluice-reads-its-own-settings-in-each-tree-before-it-lands-it`,
on its branch at `b3e4006e8`, cut from
`bolt/sluice-reads-its-own-settings-in-each-tree` at `bd138168f`.
Verified 2026-12-22.

The work falls short: three of the gate's checks fail. The change is not
archived.

## The checks

`sluice exec bolt/sluice-reads-its-own-settings-in-each-tree` ran once and
ended with exit 1: 17 tasks completed, and `store:test`,
`conformance:test` and `cli:test` failed.

### store:test, 2 of 108 failed

- `sluice-store::schema the_generated_rust_is_what_weir_writes`
- `sluice-store::schema an_event_added_to_the_schema_alone_fails_the_check`

"the committed Rust is not what `weir schema gen schema --rust
crates/sluice-store/src/events` writes", for `mod.rs`, `v1.rs`, `v2.rs`,
`v3.rs`, `v4.rs`, `v5.rs` and `v7.rs`. `b37b93fb9` reformatted these
generated files, and the change touches nothing under `schema/`. They go
back to what they are at `bd138168f`, or to what weir writes.

### conformance:test, 5 failed, 462 of 523 not run

All in `crates/sluice-conformance/tests/copies.rs`, at lines 282 and 380:

- `a_copy_ahead_or_apart_is_said_so_and_submits_the_remotes_revision`
- `a_group_naming_a_bolts_worktree_submits_the_remotes_revision_for_it`
- `a_worktree_on_a_branch_of_its_own_submits_its_head`
- `a_worktree_on_a_bolt_level_with_the_remote_says_nothing_of_it`
- `a_worktree_on_a_bolt_behind_submits_the_remotes_revision`

Each submit to `main` is refused by the new settings check: "no
[branches] table names main", `behind: true`.

### cli:test, 1 failed, 509 of 1666 not run

- `sluice::cli a_waiting_submit_from_a_bolt_carries_its_copy_under_json`,
  `crates/sluice/tests/cli.rs:9941`: "bolt/concurrent-units fails the
  settings check: .config/sluice.toml: no [branches] table names main".

The refusal in these six tests is what "A tree gives its branch a gate"
requires. Their worlds submit to `main` a tree whose policy has no table
for `main`, so the worlds need one.

Both suites stop at their first failure. The gate therefore did not run
`crates/sluice-conformance/tests/settings_check.rs`, among others, and
more tests may fail once these pass.

## OpenSpec

By OpenSpec 1.14.3, the release `devenv.nix` pins:

- `openspec instructions apply --json` reads 46 of 46 tasks done, state
  `all_done`.
- `openspec validate --strict` says the change is valid, with exit 0.
- `openspec archive` was not run, since the checks fail.

## Requirements

Read against the code and its tests, with no scenario found unmet. Most of
this is a reading alone. Of the tests tasks.md names, 13 passed in the
gate: the unit tests of tasks 1.1 to 4.1, but for 3.4 and 3.5, and in
`cli.rs` `a_codebuild_job_hands_over_a_settings_refusal` and
`a_submit_refused_by_the_settings_check_names_the_entry`. The gate did not
reach the others of `cli.rs`, nor those of `settings_check.rs`,
`outcomes.rs` and `requests.rs`.

- settings-check: `crates/sluice-core/src/settings.rs`,
  `crates/sluice-core/src/step/settings_check.rs`, `check_settings` in
  `ops.rs` and `profiles/github/readable.rs`, held by `settings_check.rs`,
  the unit tests beside each, and the tests tasks.md names in `cli.rs`,
  `requests.rs` and `outcomes.rs`.
- branch-gate, "A check leaves with its task": `asked` in `step.rs`, held
  by `a_check_dropped_with_its_task_asks_for_no_result`.
- landing-beside, "A tree that fails the settings check": `read_beside`,
  held by `work_whose_tree_fails_takes_the_queue`.
- moon-runner: `check_settings` runs before `check_kept_out` at each
  submit.
- verdict-report: `verdict_view.rs` and `render.rs`, held by
  `a_blamed_settings_check_is_reported_with_its_entries` and
  `a_dropped_check_is_reported_as_not_asked_for`.

`moon_lists_what_no_task_gives` (task 3.4) is in the slow tier, in no
gate, and was not run here.
