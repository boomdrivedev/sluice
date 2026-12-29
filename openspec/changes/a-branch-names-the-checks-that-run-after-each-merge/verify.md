# Verify

The change `a-branch-names-the-checks-that-run-after-each-merge`, on
`change/a-branch-names-the-checks-that-run-after-each-merge` at `5de024d15`,
cut from `bolt/sluice-29-december` at `b2c09403e`. Verified 2026-12-29.

The work does not hold, so the change is not archived. The head does not
compile. Thirteen tests were red at `cada7a342`, by three causes, and none of
the three is mended at this head. One new test cannot pass as it is written.

## The checks

`sluice exec bolt/sluice-29-december` was started once, on exactly this head.
This stage ended it (exit 143) on boomdrive-ops' word, since the Mac Studio runs
the whole gate. By then its tasks had run, 12 completed and 8 failed, and it
waited for room to run four plugin tasks once more that had come from the
runner's cache. It gave no verdict.

- Failed, all eight by the one compile error below: `core:test`, `forge:test`,
  `fakes:test`, `root:lint`, `forge-fake:test`, `store:test`,
  `conformance:test`, `cli:test`.
- No Rust test that needs `sluice-core` ran, so no test of this change in Rust
  has run at this head.
- `plugin-board:test`, `plugin-herdr:test-sh` and `plugin-herdr:test-dash` show
  their cases of a failure after a merge as passed.

The unit's tests ran on the Mac Studio at `cada7a342`: 3,624 of 3,637 passed, and
the plugins' tests passed. The thirteen that failed are under "What falls short".

The branch merges with the bolt at `2c46fce29` with no conflict, by
`git merge-tree`.

## OpenSpec

With the `openspec` on this host's path, 2.4.2, and not the version that the
repository pins:

- `openspec instructions apply --json` reads 37 of 37 tasks done, `all_done`.
- `openspec validate --strict` says the change is valid.

## The faults of the last report

By reading, both are mended:

- A failure outlives the list's last 200 asks: `let_go_of_list_asks` keeps the
  older asks that it is read from.
- A second ask at the failed commit hides no failure while it runs. The status
  and the pruning both take the newest answer from `BranchDoc::list_answers`,
  and `For::Found` reads the run that ended while the new one goes.

`a_failure_outlives_the_lists_last_asks` and
`a_second_ask_leaves_the_lists_answer_until_its_run_ends` in `sluice-core` hold
them, and have not run.

## What falls short

### 1. The head does not compile

`crates/sluice-core/src/records.rs:1976`, in `let_go_of_list_asks`:

    error[E0282]: type annotations needed for `std::collections::BTreeSet<_>`
    1976 |         let mut kept = BTreeSet::new();

The place held one change that no commit has, which gives the type:
`let mut kept: BTreeSet<usize> = BTreeSet::new();`. It is left there,
uncommitted. It has to be committed, and the head built from a clean tree.

### 2. The conformance suite's status is refused (eleven tests)

Each fails at `crates/sluice-conformance/tests/conformance/after_merge.rs:150`:
"a status of checks reads bolt/x as the host holds it". `checks_status` refuses a
sluice that does not read held. `status_at` calls it on `on(h, "a")`, with no
`.holding()`, which `status` in `asked.rs` of the same suite has. The program is
right and the suite's helper is wrong.

What these examples say of the program is unknown until then:
`a_commit_between_two_runs_of_the_list_reads_passed_over`,
`a_failure_after_a_merge_stands_until_it_passes`,
`a_failure_on_one_system_stands_until_it_passes_there`,
`a_flaky_failure_that_was_cleared_does_not_come_back`,
`a_lost_run_of_the_list_is_tried_again_at_its_commit`,
`a_name_no_task_has_stops_no_other_of_the_list`,
`a_new_lead_writes_the_lists_missing_ask`,
`a_removed_branch_takes_its_waiting_list`,
`no_merge_waits_for_the_list`,
`the_list_is_asked_for_at_each_merged_commit` and
`the_list_runs_next_at_the_newest_merge`.

### 3. An idle pass reads a branch three times

`reader_tick::an_idle_pass_reads_no_branchs_view` (`reader_tick.rs:155`) reads
`(3, 0)` and expects `(1, 0)`. The program is wrong, and the expectation stays.

A pass asks `in_play` twice of each branch (`host_process/pass.rs:202` and
`:263`). `in_play` now asks `owes_list`, and so `owed_list`
(`crates/sluice-core/src/step/after_merge.rs:63`), which reads the branch's
revision with `held` wherever the records have a `merged` commit with no ask of
the list. On a branch with no `after_merge` no ask is ever written, so this holds
for good after its first landing. It holds too for a list whose every name has
no task. Each such branch costs two more reads in every idle pass.

The list is to be looked at only where a merge, a result or an ask is new. The
records' own `base` is the revision that `ask_list_now` reads the list by
already, and takes no read of the branch.

### 4. The fixture of the status test stops its clock a second early

`cli::status_shows_the_checks_after_a_merge` (`cli.rs:15822`) differs in one
value, `failed[0].runs[0].ended_at`: `21:15:50Z` shown, `21:15:51Z` expected.

The page and its example are right, and so is the program. The commands page says
that `ended_at` is "When its result was recorded", and the program gives the time
at which the lead recorded the run's end, by code that is older than this change.
The test's `e2e_ends` stops at `21:15:50Z` a clock that `listed_after_a_merge`
stopped, and signs the results at `21:15:51Z`, a second after the lead reads
them. With a clock that goes on, as `sluice check`'s tests have it, that second
passes by itself.

The mend is in the fixture: the clock stands at `21:15:51Z` when the lead reads
the results. The `asked_at` that the test puts in at `cli.rs:15821` is the lead's
time too, and moves with it. The example and the page stay as they are.

### 5. A new test never ends the run that it holds

`a_failure_stands_while_the_check_runs_once_more`
(`crates/sluice-conformance/tests/conformance/after_merge.rs:1018`) calls
`hold_runs(false)`, settles, and expects a pass. In the fakes that call lets later
runs end and leaves a held one running until `complete_all`
(`crates/sluice-fakes/src/lib.rs:2173`, `:5487`). The check still reads as running
there. `complete_all` is missing before `settle`. This was read, not run. The
test fails at cause 2 before it gets there.

## To run once these are mended

- `sluice-core`: `a_failure_outlives_the_lists_last_asks`,
  `a_second_ask_leaves_the_lists_answer_until_its_run_ends` and `pruning_keeps`.
- `sluice-conformance`: `after_merge::`, then the whole `conformance` once.
- `sluice`: `reader_tick::an_idle_pass_reads_no_branchs_view` and
  `cli::status_shows_the_checks_after_a_merge`, then the whole `in_process` once.
- the whole gate, on a clean tree.

## Requirements

The code meets each by reading, but for the cost of an idle pass above. No Rust
test named here has passed at this head, and the conformance examples among them
have yet to try the program past the refusal of cause 2:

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
