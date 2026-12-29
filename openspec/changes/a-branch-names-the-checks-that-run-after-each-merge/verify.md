# Verify

The change `a-branch-names-the-checks-that-run-after-each-merge`, on
`change/a-branch-names-the-checks-that-run-after-each-merge` at `a7786663d`,
cut from `bolt/sluice-29-december` at `b2c09403e`. Verified 2026-12-29 by
reading the code, the tests and the documents.

The work falls short in one place, named below, so the change is not archived.
Every other requirement and scenario is met as far as reading shows.

## The checks

The gate has no verdict here. `sluice exec bolt/sluice-29-december` was started
once and ended part way (exit 143) by this stage, on boomdrive-ops' word that
no tests run on this computer. Before it ended, `plugin-board:test`,
`plugin-board:typecheck`, `plugin-board:validate` and `plugin-sluice:validate`
passed from the cache, and `nix:typecheck` passed. `seams:test` and `core:test`
had started. No Rust test had run.

Owed on the Mac Studio, on the bolt's newest head:

- the whole gate, `#check-static` and `#check-fast`. The Rust code and its tests
  were not seen to compile, lint or pass here;
- in it, each test that `tasks.md` names, in `sluice-core`,
  `sluice-conformance` and `sluice`'s `in_process`, and `plugin-herdr:test-sh`;
- the `vale` runs that `tasks.md` names for the site's pages.

## OpenSpec

With the 1.14.3 that the repository pins:

- `openspec instructions apply --json` reads 34 of 34 tasks done, `all_done`.
- `openspec validate --strict` says the change is valid.
- `sh check-changes.sh` passes: each open change is valid and archives into
  valid specs, this one among them.

## The faults of the last report

- A retry that waits for a machine holds the list at its commit
  (`AskedChecks::list_goes`), and one that no machine may take does not. Mended.
- The board's README has the RELEASE FAILED line under its own heading. Mended.
- A pass that cleared a failure is kept where the runs of the failure's ask did
  not pass. Mended for that case, and not for the second one below.

## What falls short

### Pruning and the status read a different "newest answer" of the list

after-merge-checks, "A failure after a merge stands on the branch": the status
shows a failure "until the check passes at a commit that holds that one".

`failed_after_merge` (`crates/sluice-core/src/after_merge.rs`) takes the newest
ask of the list whose answer ended, over every system of the check and by the
results. `BranchDoc::list_found` (`crates/sluice-core/src/records.rs`), which
says what `prune_asked` keeps, takes the newest ask with any one chain of runs
that is over (`judged_check`), and reads a pass from the runs' ends alone
(`holds_or_passed_check`). Where the two differ, pruning lets go of what the
status needs.

1. **A failure goes with no pass.** `#e2e` runs on `linux-x64` and
   `macos-arm64`. At A it fails on `macos-arm64`, and the one such machine then
   goes away. B lands, `#e2e` passes there on `linux-x64` and waits on
   `macos-arm64`. The answer at B has not ended, so the status rightly shows the
   failure at A. But `judged_check` is true at B by its `linux-x64` run, so
   `list_found` keeps B and not A. Once twenty later asks ended, as twenty more
   merges make, A is pruned and the failure is gone, though `#e2e` passed on
   `macos-arm64` nowhere since.
2. **A failure comes back after its pass.** With `flaky = "fail"`, the list's run
   passes at A under a key that failed elsewhere, so the status reads A as failed.
   A `sluice check` at a newer C, under another key, passes and clears it.
   `holds_or_passed_check` is true at A by its run's end, so `list_found` does not
   keep C. Once C is pruned, the failure at A shows again.

No test has a check of the list on two systems, or a flaky key, and then prunes.
Both cases were read from the code and not run.

## Requirements

Met, by the code and by the tests that hold them, which are owed a run:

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
  `a_failure_after_a_merge_stands_until_it_passes` and
  `pruning_keeps_what_the_list_last_found`. Not met in the two cases above.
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
  `board.test.ts` and `register.test.tsx`, which passed here.
- herdr-status, "The popup shows what failed after a merge": the three new cases
  of `tests/run.sh`.
