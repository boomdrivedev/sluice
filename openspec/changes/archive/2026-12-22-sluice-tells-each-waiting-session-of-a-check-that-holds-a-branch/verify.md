# Verify

The change `sluice-tells-each-waiting-session-of-a-check-that-holds-a-branch`,
on `change/sluice-tells-each-waiting-session-of-a-check-that-holds-a-branch`
at `973b7dee2`, read against `bolt/sluice-tells-a-failure-before-a-hold` at
`b45b4b83d`. Verified 2026-12-22.

The checks pass, OpenSpec finds the change valid, and the work meets its
specs, so the change is archived.

## The checks

`sluice exec bolt/sluice-tells-a-failure-before-a-hold`, run once, ended
with exit 0: 18 tasks passed, and sluice recorded 18 results for
`973b7de`. Among them are `core:test` (350 tests), `conformance:test`
(534), `cli:test` (1,706), `store:test` (110), `root:format`,
`root:lint`, `root:changes`, `root:commits` and `plugin-sluice:validate`.
No test failed.

## OpenSpec

Run in the development shell, at the pinned 1.14.3:

- `openspec instructions apply --json` reads 24 of 24 tasks done.
- `openspec validate --strict` says the change is valid, exit 0.

## The requirements

Each is met, by reading the code and by the tests named, which passed in
the run above. Tests with no file named are in
`crates/sluice-conformance/tests/key_hold.rs`.

- "A key naming a file the tree does not hold blames no one and holds the
  branch":
  `a_key_naming_a_file_the_tree_lacks_blames_no_one_and_holds_the_branch`,
  `a_held_entry_is_not_run_again_while_the_branch_holds`,
  `a_forged_key_beside_one_the_tree_lacks_holds`, and
  `a_file_the_tree_does_not_hold_is_named` in
  `crates/sluice/src/profiles/moon.rs`.
- "Work not yet tried is tested while the branch holds":
  `an_entry_that_changes_the_checks_inputs_lands_and_ends_the_hold`,
  `an_entry_refused_alike_joins_the_hold` and
  `an_entry_that_fails_while_the_branch_holds_is_blamed`.
- "A failure is reported before a hold":
  `a_failure_beside_a_key_the_tree_lacks_is_told_and_holds_nothing`,
  `the_work_behind_a_failure_holds_alone`,
  `a_run_past_its_time_limit_holds_nothing`,
  `a_failure_another_host_reports_is_told_before_a_hold` and
  `a_failure_ahead_is_blamed_before_the_work_that_mends_it_holds`.
  `hold_on_lacking` in `step.rs` alone opens or joins a hold, for both
  callers of `finish_run`, after the runs' failures are read.
- "Each waiting submission's session is told once of a hold":
  `a_hold_is_told_once_to_each_waiting_session`,
  `an_entry_that_joins_a_hold_is_told_alone`,
  `an_entry_queued_after_a_held_one_is_told`,
  `a_second_hold_is_told_again`,
  `a_held_submission_by_name_is_told_to_no_one`, and
  `a_holds_notice_is_one_line` in `crates/sluice-core/src/notice.rs`,
  whose words are the spec's.
- "A hold's notice is collected while the hold keeps its submission":
  `a_holds_notice_is_collected_while_it_stands`,
  `an_ended_holds_notice_is_handed_over_no_more`, and
  `a_hold_on_a_key_is_given_by_the_inbox` in `crates/sluice/tests/cli.rs`.
- "The operator is told once of a hold":
  `a_hold_is_said_once_on_the_hosts_log`, which also covers a refused
  write.
- "A pull request's check says that it waits on a hold":
  `a_hold_shows_a_request_waiting` in
  `crates/sluice/src/profiles/github/pulls.rs`.

The site's pages and the `using-sluice` skill's `verdicts.md` say what the
code does.

## What this stage did not run

`vale` on the three site pages (tasks 4.5, 4.6 and 5.2) was not run by
hand here. That they are clear of warnings rests on the apply stage.

## Also seen

Neither holds the change back.

- The scenario "The check profile names the file" cites
  `proven_names_the_file_a_key_names_that_the_tree_does_not_hold` in
  `crates/sluice/tests/profiles/moon.rs`. `97fb01edf` removed that test as
  a duplicate before this change, and the main spec cites it already. The
  unit test that the scenario cites beside it covers the refusal.
- A combination can have several runs, on different hosts or systems.
  Where one ends with a lacking check while another still runs, the hold
  opens then, and a failure the other would report later is not waited
  for. The spec speaks of one run, and design D1 of the runs that ended,
  so this is as designed.
