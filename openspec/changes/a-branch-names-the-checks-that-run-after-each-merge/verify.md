# Verify

The change `a-branch-names-the-checks-that-run-after-each-merge`, on
`change/a-branch-names-the-checks-that-run-after-each-merge` at `cada7a342`,
cut from `bolt/sluice-29-december` at `b2c09403e`. Verified 2026-12-29 by
reading the code, the tests and the documents.

The work falls short in two places, named below, so the change is not archived.
Every other requirement and scenario is met as far as reading shows.

## The checks

The gate has no verdict here. `sluice exec bolt/sluice-29-december` was started
once and ended by this stage (exit 143) while it waited for room, on
boomdrive-ops' word that no tests run on this computer. It had started no check.

The Mac Studio runs the unit's tests at `cada7a342`, by boomdrive-planner's word.
This stage has seen no outcome of them.

Owed there, on the bolt's newest head:

- the whole gate, `#check-static` and `#check-fast`. The Rust code and its tests
  were not seen to compile, lint or pass here;
- in it, each test that `tasks.md` names, in `sluice-core`,
  `sluice-conformance` and `sluice`'s `in_process`, and `plugin-board:test` and
  `plugin-herdr:test-sh`. Each Rust test named there is in the tree;
- the `vale` runs that `tasks.md` names for the site's pages.

The branch merges with the bolt at `2c46fce29` with no conflict, by
`git merge-tree`.

## OpenSpec

With the 1.14.3 that the repository pins:

- `openspec instructions apply --json` reads 35 of 35 tasks done, `all_done`.
- `openspec validate --strict` says the change is valid.
- `sh check-changes.sh` passes: each of the 14 open changes is valid and
  archives into valid specs, this one among them.

## The faults of the last report

The two cases that it named are mended, by reading. The cause under them, two
readings of the list's newest answer, is not: see the second fault below.


- An ask of the list with an answer on some systems alone takes the place of no
  older one (`AskedChecks::has_answer`, `failed_somewhere`), so a failure on one
  system is kept while the check waits there. Held by
  `a_failure_on_one_system_stands_until_it_passes_there`.
- Each ask with an answer since is kept, whatever its runs' ends say
  (`BranchDoc::list_found`), so a flaky failure that was cleared does not come
  back. Held by `a_flaky_failure_that_was_cleared_does_not_come_back`.

## What falls short

### A failure goes with no pass after 200 more asks of the list

after-merge-checks, "A failure after a merge stands on the branch": the status
"SHALL show it until the check passes at a commit that holds that one, whoever
asked, or the list no longer names it".

`list_asked` (`crates/sluice-core/src/machine/record.rs`) keeps the list's last
200 asks (`KEPT_LIST_ASKS`) and lets go of older ones, whatever failed at them.
`failed_after_merge` (`crates/sluice-core/src/after_merge.rs`) and `list_found`
(`crates/sluice-core/src/records.rs`) look for a failure among those asks alone.

The case: the list is `#e2e` and `app:gpu`. `app:gpu` fails at A, and the one
machine that may run it goes away. A waiting check holds nothing up, so each
later merge asks for the list again, and `app:gpu` moves on each time with no
answer. At the 201st such ask, A is let go of, and the status, the overview, the
pane and the popup show no failure, though `app:gpu` passed nowhere and the list
still names it.

design.md, D6, says that a failure goes "once the failure's ask is no more among
the list's last 200". The requirement does not say so, and nor does the state
page, whose "The checks asked for" says that a failure "stays with its log until
the check passes". The spec, the page and the code have to agree: either the
requirement and the page give the limit, as "A commit between two runs of the
list reads passed over" gives its own, or the ask that a standing failure is read
from is kept beyond the 200. The first is what the design decides already.

This was read from the code and not run. No test holds it:
`pruning_keeps_what_the_list_last_found` makes 205 asks with no failure among
them.

### A second ask at the failed commit hides the failure while it runs

The same requirement: the status shows the failure "until the check passes". The
planner passed this case on from the build stage, and it holds by reading.

`#e2e` of the list fails at A, and somebody runs `sluice check A --check '#e2e'`,
without `--again`. A failed check is wanted once more (`asks::ask`,
`AskedCheck::asked_again`), and its new run is the last chain at A. `answer_from`
then gives A as waiting, and as running once a machine takes it.
`failed_after_merge` takes only an ask whose answer ended, so it passes A by:

- with no older answer of the list, the status shows no failure;
- with an older one, it shows what that one came to, a pass or an older failure.

The status, the overview, the pane and the popup all lose the failure until the
new run ends, though the check passed nowhere.

**Pruning and the status still read the newest answer in two ways.**
`failed_after_merge` reads each ask through `answer_from`, by the results and the
policy. `BranchDoc::list_found` reads it by `has_answer` and `failed_somewhere`,
from the runs' ends. The last mend made the second keep more, and left two
readings. Both pass A by while its new run goes, so pruning errs there too: where
a pass at a newer C had cleared the failure at A, and A is the list's one answer,
`list_found` keeps nothing for the check. Once twenty later asks end during that
run, C is pruned, and a new failure at A then stands though C passed.

The mend is one function on the branch's records that both call. It names, for a
check of the list, the asks that its newest answer is read from. An ask whose
earlier runs judged the check counts while a later run of it goes. Pruning keeps
those asks and what may have cleared them. The status reads the results of those
alone, and shows the failure that ended while the new run goes. The records hold
no policy, so whether an answer is a pass stays the status's to read.

Two tests are owed with it: one asks again at the failed commit and reads the
status before the new run is opened, while it runs, and after it ends. The other
prunes during that run, with a newer pass that had cleared the failure.

No test in `after_merge.rs` asks again, without `--again`, at a commit where the
list's run failed. This was read from the code and not run.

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
  `a_failure_after_a_merge_stands_until_it_passes`,
  `pruning_keeps_what_the_list_last_found` and
  `pruning_keeps_the_answer_that_the_status_reads`. Its text is not met in the
  two cases above.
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
