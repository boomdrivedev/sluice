# Verify

The change `a-branch-names-the-checks-that-run-after-each-merge`, on
`change/a-branch-names-the-checks-that-run-after-each-merge` at `0ce0ce418`,
cut from `bolt/sluice-29-december` at `b2c09403e`. Verified 2026-12-29.

The work holds by reading the code, the tests and the documents, so the change
is archived. The gate gave no verdict: its Rust tests were not run here, and are
owed on the Mac Studio.

## The checks

`sluice exec bolt/sluice-29-december` was started once, on exactly this head.
This stage ended it (exit 143) on boomdrive-ops' word: tests run on the Mac
Studio, on the bolt's newest head, and a verify stage judges by reading. What it
had shown by then:

- Passed: `root:lint`, which is clippy over the whole workspace and every
  target with warnings denied, so the head and its tests compile;
  `root:format`; `root:commits`; `root:fence`; `nix:typecheck`;
  `plugin-board:typecheck`; `plugin-board:test`, `plugin-herdr:test-sh` and
  `plugin-herdr:test-dash`, with the cases of a failure after a merge;
  `seams:test`. Several came from the runner's cache.
- Started and not ended: `core:test`, `fakes:test`, `forge:test`.
- Not shown: `conformance:test`, `cli:test` and the rest.

No Rust test of this change has run at this head.

The branch merges with the bolt at `2c46fce29` with no conflict, by
`git merge-tree`. `vale` finds no error in the five pages that the change
touches, and the `sed` of task 6.6 prints `1`.

## OpenSpec

With 1.14.3, the version that the repository pins:

- `openspec instructions apply --json` reads 38 of 38 tasks done, `all_done`.
- `openspec validate --strict` says the change is valid.

Tasks whose check is a test are ticked as written, with that test owed.

## The faults of the last report

Each is mended, by reading:

1. **The head did not compile.** `kept` in `let_go_of_list_asks` has its type,
   and lint compiled it from a clean tree.
2. **The conformance suite's status was refused.** `status_at` reads with
   `.holding()`, as `status` in `asked.rs` does.
3. **An idle pass read a branch three times.** `owed_list` reads the list by the
   records' `base`, and the branch only where the list is owed. A landing sets
   `base` and `merged` together, so a lead that takes over still finds the
   missing ask. `is_idle` holds it for a branch with no list and for one whose
   names have no task.
4. **The status fixture's clock.** `e2e_ends` stops it at `21:15:51Z`, the time
   the results are signed at, and the expected `asked_at` moves with it. The
   example and the page are as they were.
5. **A held run was never ended.** `a_failure_stands_while_the_check_runs_once_more`
   calls `complete_all` before it settles.

## Owed on the Mac Studio

- `sluice-core`: `after_merge`, `pruning_keeps` and
  `a_branchs_list_of_checks_after_a_merge_is_read`.
- `sluice-conformance`: `after_merge::` and
  `a_take_lands_and_the_list_is_asked_for_at_each_merged_commit`.
- `sluice`, `in_process`: `an_idle_pass_reads_no_branchs_view`,
  `status_shows_the_checks_after_a_merge`,
  `check_status_shows_a_commit_passed_over`,
  `overview_shows_what_failed_after_a_merge` and the tests of `plugin_docs.rs`.
- the whole gate, on the bolt's newest head. Eleven conformance examples were
  stopped by fault 2 at `cada7a342`, so what they say of the program past it is
  first learned there.

## Requirements

The code meets each by reading. The test that holds each:

- after-merge-checks, "A branch's table names the checks that run after each
  merge": `a_branchs_list_of_checks_after_a_merge_is_read`.
- "The list is no part of the gate": `a_list_after_a_merge_fails_no_settings_check`
  and `no_merge_waits_for_the_list`.
- "The lead asks for the list at the merged commit", "The list is read from the
  branch's current revision" and "Merges that land together ask once":
  `the_list_is_asked_for_at_each_merged_commit`,
  `only_a_landing_of_sluices_own_is_a_merge` and
  `a_take_lands_and_the_list_is_asked_for_at_each_merged_commit`.
- "A lead writes the ask that is missing": `a_new_lead_writes_the_lists_missing_ask`.
- "The list runs as asked checks do": `no_merge_waits_for_the_list` and
  `the_list_and_a_person_ask_for_one_check`.
- "A check of the list that runs goes on to its end":
  `the_list_runs_next_at_the_newest_merge`, and "A run that is lost" by
  `a_lost_run_of_the_list_is_tried_again_at_its_commit`.
- "A waiting check of the list moves on to the newest commit" and "What somebody
  else asked for stays at its commit": `the_list_runs_next_at_the_newest_merge`,
  `a_newer_ask_of_the_list_takes_the_place_of_what_waits`,
  `a_lost_run_of_the_list_is_tried_again_at_its_commit` and
  `a_dropped_list_starts_nothing_more`.
- "A commit between two runs of the list reads passed over":
  `a_commit_between_two_runs_of_the_list_reads_passed_over` and
  `check_status_shows_a_commit_passed_over`.
- "A failure after a merge stands on the branch": its five scenarios by
  `a_failure_after_a_merge_stands_until_it_passes`,
  `pruning_keeps_what_the_list_last_found` and
  `pruning_keeps_the_answer_that_the_status_reads`, and its sixth, "It waits
  through many merges", by `a_failure_outlives_the_lists_last_asks`.
- "A failure stands while its check runs once more":
  `a_second_ask_leaves_the_lists_answer_until_its_run_ends` and
  `a_failure_stands_while_the_check_runs_once_more`.
- "The status shows where the list stands" and "A name of the list that no task
  has stops no other": `a_status_says_where_the_list_stands`,
  `status_shows_the_checks_after_a_merge` and
  `a_name_no_task_has_stops_no_other_of_the_list`.
- "A removed branch takes its waiting list with it":
  `a_removed_branch_takes_its_waiting_list`.
- asked-checks, its four changed requirements: `Stands::PassedOver`, `ran_at` and
  the example `passed_over.json`, held by the tests of a commit passed over and
  `the_site_gives_each_key_of_a_checks_answer`.
- overview, "A branch gives what failed after a merge":
  `overview_shows_what_failed_after_a_merge`.
- plugin-board, "The pane shows what failed after a merge": the new tests of
  `board.test.ts` and `register.test.tsx`.
- herdr-status, "The popup shows what failed after a merge": the three new cases
  of `tests/run.sh`.
