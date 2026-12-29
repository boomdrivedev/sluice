# Verify

The change `a-branch-names-the-checks-that-run-after-each-merge`, on
`change/a-branch-names-the-checks-that-run-after-each-merge` at `e705c10fb`,
cut from `bolt/sluice-29-december` at `b2c09403e`. Verified 2026-12-29 by
reading the code, the tests and the documents.

The work falls short in three places, named below, so the change is not
archived. Every other requirement and scenario is met as far as reading shows.

## The checks

The gate has no verdict here. `sluice exec bolt/sluice-29-december` was started
once and ended part way (exit 143) by this stage, on boomdrive-ops' word that
no tests run on this computer. Before it ended, `plugin-board:test`,
`plugin-board:validate`, `plugin-sluice:validate`, `plugin-board:typecheck`
(from the cache) and `nix:typecheck` had completed. No other task reached an end.

Owed on the Mac Studio, on the bolt's newest head:

- the whole gate, `#check-static` and `#check-fast`. The new Rust code and its
  tests were not seen to compile, lint or pass here;
- in it, each test that `tasks.md` names, in `sluice-core`,
  `sluice-conformance` and `sluice`'s `in_process`, and `plugin-herdr:test-sh`;
- the `vale` runs that `tasks.md` names for the site's pages.

## OpenSpec

With the 1.14.3 that the repository pins:

- `openspec instructions apply --json` reads 31 of 31 tasks done, `all_done`.
- `openspec validate --strict` says the change is valid.
- `sh check-changes.sh` passes: each open change is valid and archives into
  valid specs, this one among them.

## What falls short

### 1. A retry that waits for a machine is given up at the next merge

after-merge-checks, "A check of the list that runs goes on to its end": while a
run of the list "is to be tried again for want of a result, sluice SHALL ask for
the list at no newer commit".

`AskedChecks::list_goes` (`crates/sluice-core/src/asked.rs`) says that a run is
to be tried again only where the last run of its chain is `Closed`. But
`step_asked` settles `FollowAsked` in the same update that reads the lost run's
end, and that opens the follow-up run as `Open`. For an `Open` last run
`list_goes` is false. So where no machine takes the retry in that round, as on a
full host or where another host must run it, and a newer merge has landed:

1. the next round's `ask_list` asks for the list at the newer commit;
2. `list_moves_on` closes the waiting retry;
3. the check ends with no result at the older commit, and reads `passed over`.

`a_newer_ask_of_the_list_takes_the_place_of_what_waits` reads `list_goes` right
after the lost run's end, before `FollowAsked`, so it does not see this. No
conformance test loses a run of the list.

Design D3 and D4 say that an open run that nobody took is not under way, and do
not say it of a retry. A retry that no machine may take must still hold nothing
up ("A waiting check of the list moves on to the newest commit").

This was read from the code and not run.

### 2. The board's README gives a sentence of RELEASE FAILED to the new rows

`plugins/sluice-board/README.md`: the FAILED AFTER A MERGE bullet was put before
the last sentence of the RELEASE FAILED bullet. "The band's line for the branch,
and the status line, end `· 1 held: release failed`" now stands under FAILED
AFTER A MERGE. That is false there, since the band says nothing of such a
failure (design's Non-Goals, and `board.test.ts`), and RELEASE FAILED has lost it.

### 3. A failure that was passed since can come back

after-merge-checks, "A failure after a merge stands on the branch": it shows
"until the check passes at a commit that holds that one, whoever asked".

`BranchDoc::list_found` (`crates/sluice-core/src/records.rs`) keeps the newest
ask of anybody that judged the check, whether it passed or not. Where the list
failed at A, somebody's ask passed at a newer C, and somebody then asks for the
check at another commit, the ask at C is kept no more by this rule. Once twenty
later asks ended, it is pruned, and `failed_after_merge` shows the failure at A
again. It needs no merge to have asked for the list since, so it is rare.

This too was read from the code and not run.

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
- "A check of the list that runs goes on to its end": both scenarios by
  `the_list_runs_next_at_the_newest_merge`. The requirement's words on a retry
  are not met (1).
- "A waiting check of the list moves on to the newest commit" and "What somebody
  else asked for stays at its commit": `the_list_runs_next_at_the_newest_merge`,
  `a_newer_ask_of_the_list_takes_the_place_of_what_waits` and
  `a_dropped_list_starts_nothing_more`.
- "A commit between two runs of the list reads passed over":
  `a_commit_between_two_runs_of_the_list_reads_passed_over` and
  `check_status_shows_a_commit_passed_over`.
- "A failure after a merge stands on the branch": its four scenarios by
  `a_failure_after_a_merge_stands_until_it_passes` and
  `pruning_keeps_what_the_list_last_found`. Not met in the case of (3).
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
