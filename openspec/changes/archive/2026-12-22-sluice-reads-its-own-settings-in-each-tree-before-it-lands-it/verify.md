# Verify

The change `sluice-reads-its-own-settings-in-each-tree-before-it-lands-it`,
on its branch at `c9d124052`, cut from
`bolt/sluice-reads-its-own-settings-in-each-tree` at `bd138168f`.
Verified 2026-12-22.

The checks pass and the work holds.

## The checks

`sluice exec bolt/sluice-reads-its-own-settings-in-each-tree` ran once and
ended with exit 0: 20 tasks passed, 9 of them replayed. Among them:

- `store:test`: 108 passed, 1 skipped.
- `core:test`: 334 passed.
- `conformance:test`: 523 passed, all of `settings_check.rs` among them.
- `cli:test`: 1666 passed.
- `root:format`, `root:lint`, `nix:typecheck`, `root:changes` and
  `root:commits` passed.

## OpenSpec

By OpenSpec 1.14.3, the release `devenv.nix` pins:

- `openspec instructions apply --json` reads 49 of 49 tasks done, state
  `all_done`.
- `openspec validate --strict` says the change is valid, with exit 0.

## Requirements

Read against the code and its tests, with no requirement or scenario found
unmet. Each test tasks.md names exists.

- settings-check: `crates/sluice-core/src/settings.rs`,
  `Policy::governed` in `policy.rs`,
  `crates/sluice-core/src/step/settings_check.rs`, `check_settings` in
  `ops.rs`, the list in `profiles/checks.rs` and `profiles/moon.rs`, and
  `profiles/github/readable.rs`. Held by
  `crates/sluice-conformance/tests/settings_check.rs`, the unit tests
  beside each, and the tests tasks.md names in `cli.rs`, `requests.rs`
  and `outcomes.rs`.
- branch-gate, "A check leaves with its task": `asked` in `step.rs`, held
  by `a_check_dropped_with_its_task_asks_for_no_result`.
- landing-beside, "A tree that fails the settings check": `read_beside`,
  held by `work_whose_tree_fails_takes_the_queue`.
- moon-runner: `check_settings` runs before `check_kept_out` at each
  submit, held by `a_submission_whose_tree_fails_is_refused_before_the_queue`
  and `a_submission_that_cannot_be_checked_is_taken_with_a_warning`.
- verdict-report: `verdict_view.rs` and `render.rs`, held by
  `a_blamed_settings_check_is_reported_with_its_entries` and
  `a_dropped_check_is_reported_as_not_asked_for`.

## Not run here

- `moon_lists_what_no_task_gives` (task 3.4), which asks the real moon, is
  in the slow tier and in no gate.
- The `vale` checks of the documentation tasks (5.5, 7.6, 8.5, 8.6, 10.3
  and 10.4) are in no task of this gate.

## Noted

No requirement covers this, and it holds nothing back. The way on that
`settings_mend` in `crates/sluice/src/words.rs` gives says "adds the task or
stops requiring it" for any refusal that names an entry. A workflow's
refusal names one too, such as the input `combination`, so its sender reads
the right file, entry and why, and then a way on that speaks of a task.
