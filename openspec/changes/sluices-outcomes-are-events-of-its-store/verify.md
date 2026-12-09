# Verify: sluices-outcomes-are-events-of-its-store

The verify stage's report on `change/sluices-outcomes-are-events-of-its-store`
at `13411af`, whose base is `bolt/sluices-outcomes-are-events-of-its-store`
(`90dfa33`). Written 2026-12-08.

**Verdict: the work holds. The change is archived.** The gate passes,
OpenSpec passes, and every test the tasks name passes, except two
end-to-end tests that time out on this host. They time out because the
host's file watcher stalls in code this branch does not change. The bolt
has the same stall (below).

## The whole checks

`sluice exec bolt/sluices-outcomes-are-events-of-its-store`, run once
from the place's root: **passed**, exit 0.

```
▮▮▮▮ nix:typecheck (4s 298ms, 9bd8e851)
▮▮▮▮ root:format (4s 950ms, 5f4f2b39)
▮▮▮▮ root:lint (19s 970ms, 5b745715)
Tasks: 3 completed
passed: 3 tasks
recorded 3 results under their keys for 13411af
```

## OpenSpec

- `openspec instructions apply --change sluices-outcomes-are-events-of-its-store --json`:
  state `all_done`, 28 of 28 tasks complete, "All tracked tasks are
  complete."
- `openspec validate sluices-outcomes-are-events-of-its-store --strict`:
  "Change 'sluices-outcomes-are-events-of-its-store' is valid", exit 0.

## The tests the tasks name

Each run went through `sluice exec bolt/sluices-outcomes-are-events-of-its-store -- …`.
The Rust suites ran under `cargo nextest run`, as each crate's moon test
task runs them. The CLI suite can't run under plain `cargo test`, because
`a_wait_stopped_between_tries_is_a_stopped_wait` raises SIGINT. That sets
sluice's process-wide interrupt flag, and each later wait in the same
process exits 130.

| Run | Result |
|---|---|
| `cargo nextest run -p sluice-store -p sluice-fakes -p sluice-core --no-fail-fast` | 322 run, **322 passed**, 1 skipped (`cloud.rs`'s test, ignored by design: "needs the cloud in its local stage"). Among them, `ops::tests::the_narrowed_collect_hands_over_only_the_one_named` (task 5.7) and `sluice-store::schema an_event_added_to_the_schema_alone_fails_the_check` (task 3.9). |
| `cargo nextest run -p sluice --test cli --test outcomes --test requests --no-fail-fast` | 456 run, **456 passed**. Among them, `cli status_lists_the_queue` and `cli status_and_overview_show_a_hold_while_it_lasts` (task 5.8). |
| `cargo test -p sluice-conformance` | 33 test binaries, **450 passed**, 0 failed |
| `cargo test -p sluice --features tools --test end_to_end -- a_landing_is_a_delivery_in_its_drives_store a_drives_deliveries_are_read_after_the_host_starts_again reads::` | 3 passed: `resident::a_landing_is_a_delivery_in_its_drives_store` and `resident::a_drives_deliveries_are_read_after_the_host_starts_again` (task 3.7), and `reads::a_read_with_no_host_starts_none_and_changes_nothing` (task 5.6). 2 failed: `reads::a_read_beside_a_host_changes_nothing` (task 5.6) and `reads::a_listing_or_a_wait_starts_no_queue`, each with "the test was still running at its limit of 600s". This host causes these two (below). |
| `moon run plugin-sluice:validate` | passed |
| `vale site/src/content/docs/reference/state.md site/src/content/docs/reference/commands.md` (from the dev environment) | 0 errors, 0 warnings, 60 suggestions |
| `boom show` of each claim that task 7.1 names | each has a version that waits: `a-delivery-in-sluices-store-names-its-repository-and-branch@eca22abc8665`, `an-outcomes-outbox-item-stays-until-its-delivery-stands@39964fa5efea`, `the-round-that-decides-an-outcome-records-its-delivery@9e40cd600675`, `sluice-says-where-a-hand-over-reached-on-the-hosts-log@c40f011c98ba`, `sluices-delivery-events-need-sluice-deliver@ba4fb604b702`, `sluice-outcomes-reads-every-delivery-after-a-position@99b9b079acc5` (amends the accepted `835d1815bb15`) |

Every test name the tasks give is defined in the crates, except the
names the tasks say are removed, which are gone.

## The host's watcher stall

`reads::a_read_beside_a_host_changes_nothing` and
`reads::a_listing_or_a_wait_starts_no_queue` start a `sluice host` and
then read beside it. While they ran, a stack sample of one of the test's
hosts (`sample`, 3 s) showed its upkeep thread waiting the whole time
for the file watcher to stop. The stack was upkeep →
`host_process::watch::Stream::add` → `notify_debouncer_full` →
`notify::fsevent::FsEventWatcher::watch_inner` → `stop` →
`_pthread_join`. So the host never answers the read, and the test runs
to its limit.

This branch doesn't change `crates/sluice/src/host_process/watch.rs`,
`upkeep.rs` or `mod.rs`. Their diff from the bolt is empty. On the bolt's
own revision (`90dfa33`), the verify stage ran the same tests earlier
today in a scratch worktree. There, these two tests and
`resident::the_host_process_hands_over` hung the same way past 600 s.
The stall is in sluice's file watcher on this host's FSEvents, not in
this change. It is reported here for whoever owns the host process's
watcher, not for this change's code stage. `READS` holds
`outcomes --drive local --json`, as task 5.6 gives it, and the one
`reads::` test that starts no host passes with that entry.

## Requirements and scenarios

Each scenario of the change's specs, and what holds it. Every test named
here passed in the runs above.

### drive-store

- The branch's records stay the queue's records / A store that cannot be
  written: `recorded::tests::a_failing_store_leaves_the_write_standing`; the
  delivery's retry: `deliveries::a_store_that_cannot_be_written_then_can_records_the_delivery`.
- Version 4 holds a delivery's four events / weir reads the four
  versions: `schema the_generated_rust_is_what_weir_writes`, and
  `an_event_added_to_the_schema_alone_fails_the_check` with `mod.rs` and
  `v1.rs` both differing (decision 10). The events of versions 1 to 3
  are unchanged. The generator's new `SCHEMA` constant is added to
  `v1.rs`, `v2.rs` and `v3.rs`.
- Each delivery event's examples read as its schema gives them:
  `schema each_delivery_events_examples_read_back` (generated type and
  `weir_delivery::json`).
- A delivery event's fields: `schema a_delivery_events_fields`.
- sluice host reads the deliveries of each store it keeps / A drive's
  deliveries after a restart:
  `resident::a_drives_deliveries_are_read_after_the_host_starts_again`;
  `deliveries::tests::each_kept_store_is_read_after_the_stores_open_again`.

### outcome-deliveries

- A decided outcome is recorded once: `deliveries::a_landing_from_a_worktree_is_recorded_as_its_delivery`,
  `a_round_stopped_after_its_write_records_one_delivery`,
  `a_submission_naming_a_drive_is_delivered_in_its_store`;
  `step::tests::a_delivery_is_recorded_in_its_drives_store`,
  `a_round_run_again_records_its_delivery_once`.
- A pull request's outcome is owed to the request: `deliveries::a_requests_outcome_is_owed_to_the_request`.
- A submission by name and a withdrawal record no delivery:
  `a_blame_by_name_records_no_delivery`, `a_withdrawal_records_no_delivery`.
- A resubmission confirms the outcome it withdraws:
  `deliveries::a_resubmission_confirms_the_outcome_it_withdraws`;
  `ops::tests::a_resubmission_confirms_the_blame_it_withdraws`,
  `a_resubmissions_confirmation_that_fails_leaves_the_blame_owed`.
- An outcome's outbox item stays until its delivery stands:
  `a_store_that_cannot_be_written_then_can_records_the_delivery`;
  `step::tests::a_delivery_that_fails_to_commit_keeps_its_outbox_item`.
- No delivery is kept in a branch's records: `line::tests::a_branchs_records_hold_no_delivery`,
  `an_earlier_deliveries_file_is_neither_read_nor_refused`,
  `an_earlier_logs_handed_and_confirmed_lines_read`. No `deliveries.jsonl`,
  `feed` or `DELIVERIES_FILE` is left in the crates.
- A delivery stays in its store: `a_delivery_stays_in_its_store_after_its_submission_finishes`,
  `a_blame_stays_owed_while_later_rounds_run`.
- One act at a time / Two confirmations at once:
  `two_confirmations_at_once_leave_neither_owed`.
- A store's deliveries pass weir's pack: `deliveries::tests::a_drives_store_passes_weirs_pack`
  (sluice-store) and `deliveries::tests::a_drives_deliveries_pass_weirs_pack`
  (sluice-core, the fakes' store).

### outcome-positions

- sluice outcomes gives every delivery past a position, and its five
  scenarios: `outcomes_gives_every_delivery_past_a_position`,
  `a_read_past_a_position_moves_nothing`, `outcomes_gives_nothing_of_another_repository`,
  `outcomes_reads_the_store_of_the_drive_it_names`.
- Without --json: `outcomes_prints_each_notice_then_the_position`.
- A branch that cannot be read keeps its place: `an_unreadable_branch_keeps_its_place_in_the_position`.
- One position in each store: `confirming_a_later_delivery_confirms_the_earlier`,
  `ops::tests::a_confirmation_passes_an_earlier_delivery_of_another_branch`,
  `positions_are_held_apart_in_each_store`, `a_reader_is_owed_each_delivery_past_its_position`.
  "A later delivery of another branch stays owed" has no test of its
  own. weir's `pending` gives it, and weir's pack tests `pending`.
- A position that is not a number is refused: `a_position_that_does_not_read_is_refused`
  (a number, and the earlier list form). `--drive` is refused with exit 2
  in `crates/sluice/src/lib.rs`.
- A delivery's number is its place in its store's order:
  `two_outcomes_of_two_branches_are_numbered_in_their_stores_order`;
  `resident::a_landing_is_a_delivery_in_its_drives_store`.
- A drive with no store here reads as empty: `a_drive_with_no_store_here_reads_as_empty`.

### outcome-confirm

- `confirm.rs`'s eight tests, `another_repositorys_key_is_not_found`
  among them, and `outcomes.rs`'s `confirming_a_later_delivery_confirms_the_earlier`,
  `a_confirmation_at_or_before_the_position_says_where_it_stands`,
  `confirm_confirms_a_landing_by_its_key_and_says_when_again`,
  `confirm_json_gives_a_first_confirmation_and_the_worst_of_its_exits`;
  the operator: `the_operator_confirms_for_the_outcomes_own_reader`.

### owed-outcomes

- `status_shows_an_expired_blame_with_its_reader_never_confirmed`,
  `status_owes_nothing_a_later_confirmation_on_another_branch_passed`,
  `landing::a_held_landing_is_owed_to_its_submitter`. The `OWED`
  section prints each delivery as owed from when the round recorded it,
  as it ran its outbox (decision 4): `cli status_lists_the_queue` and
  `status_and_overview_show_a_hold_while_it_lasts`.

### inbox

- The scenarios of collecting a worktree's outcomes: `inbox.rs`'s suite
  (`one_collect_finds_the_outcomes_of_every_branch`,
  `one_collect_finds_the_outcomes_of_two_drives`,
  `a_failure_withdrawn_by_a_resubmission_is_not_found`,
  `a_request_from_the_worktrees_branch_is_collected`, …),
  `outcomes.rs`'s inbox tests, and `ops::tests::another_repositorys_outcome_on_the_same_branch_is_not_found`.
- The command and the round never both deliver one outcome:
  `inbox_delivers_what_a_refused_push_left_and_no_round_pushes_it`,
  `an_outcome_collected_is_not_pushed_by_the_next_round`, and the
  narrowed collect's `ops::tests::the_narrowed_collect_hands_over_only_the_one_named`.
- A folder with no files checked out: its log line, reaching the agent,
  in `inbox_json_holds_the_contracts_fields_for_each_outcome`. This
  branch doesn't change how sluice reads `HEAD`'s branch.
- --confirm: `confirm_confirms_what_the_collect_hands_over`.
- A store that cannot be read stops no other: `inbox::a_store_that_cannot_be_read_stops_no_other`,
  `ops::tests::an_unreadable_store_is_named_and_the_others_read`.

### outcome-delivery

- Hand-overs on the carrier's word: `delivered.rs`'s suite
  (`a_notice_taken_into_the_pane_is_a_hand_over_that_confirms_nothing`,
  `a_refused_push_records_nothing_and_is_not_pushed_again`, …).
- The log says where each hand-over reached: `the_log_says_where_each_hand_over_reached`.
- A pull request's post confirms on receipt: `requests a_requests_post_confirms_its_outcome_on_receipt`.
- A wait hands over its own submission's outcome: `outcomes.rs`'s wait
  tests and `cli a_waiting_submit_confirms_its_landing_on_receipt_and_leaves_a_blame_owed`.
  `wt submit` passes `--confirm-landing` on that same path.

### queue-home

- A carry leaves each delivery in its store: `home::tests::a_carry_leaves_each_delivery_in_its_store`
  (a blame stays owed under its number, a confirmed landing stays
  confirmed). The racing submit: `homes::a_submit_racing_the_carry_is_written_in_the_new_home`.

### submit-by-name

- `delivered::a_submission_by_name_is_delivered_by_nothing`.

### The site and the plugin (task 6.1)

`reference/state.md` and `reference/commands.md` name no
`deliveries.jsonl` and give `sluice outcomes --drive <id> --after <number>`.
The plugin's `using-sluice` skill gives the same read. It also says that
a confirmation covers each earlier outcome of the worktree in its store,
whatever its branch.
