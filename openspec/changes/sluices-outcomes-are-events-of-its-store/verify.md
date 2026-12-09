# Verify: sluices-outcomes-are-events-of-its-store

The verify stage's report on `change/sluices-outcomes-are-events-of-its-store`
at `5cbb818`, whose base is `bolt/sluices-outcomes-are-events-of-its-store`
(`90dfa33`). Written 2026-12-08.

**Verdict: the work falls short. The change is not archived.** The gate
passes and OpenSpec passes, but four tests that pass on the bolt now fail
on this branch: one deadlocks and three fail their assertions. Each is
named below with its output. The code stage must fix them.

## The whole checks

`sluice exec bolt/sluices-outcomes-are-events-of-its-store`, run once
from the place's root: **passed**, exit 0.

```
running the checks the worktree's own changes affect since 90dfa33 on bolt/sluices-outcomes-are-events-of-its-store
▮▮▮▮ nix:typecheck (4s 726ms, 21b0a390)
▮▮▮▮ root:format (6s 183ms, 10b660c3)
▮▮▮▮ root:lint (25s 833ms, 37c71c07)
passed: 3 tasks
recorded 3 results under their keys for 5cbb818
```

## OpenSpec

- `openspec instructions apply --change sluices-outcomes-are-events-of-its-store --json`:
  state `all_done`, 25 of 25 tasks complete, "All tracked tasks are
  complete."
- `openspec validate sluices-outcomes-are-events-of-its-store --strict`:
  "Change 'sluices-outcomes-are-events-of-its-store' is valid", exit 0.

## The tests the tasks name

Each run went through `sluice exec bolt/sluices-outcomes-are-events-of-its-store -- …`.
The Rust suites ran under `cargo nextest run`, as each crate's moon test
task runs them. Under plain `cargo test`, the CLI suite runs every test
in one process. There, `a_wait_stopped_between_tries_is_a_stopped_wait`
raises SIGINT, which sets sluice's process-wide interrupt flag, and every
later wait in that process exits 130. That run gave 67 failures that come
from the runner, not from the work. They are not counted here.

| Run | Result |
|---|---|
| `cargo nextest run -p sluice-store -p sluice-fakes -p sluice-core`, with the deadlocking test left out | 321 run: 320 passed, **1 failed** (`sluice-store::schema an_event_added_to_the_schema_alone_fails_the_check`) |
| `ops::tests::the_narrowed_collect_hands_over_only_the_one_named` | **never ends** (deadlock, below) |
| `cargo test -p sluice-conformance` | 32 test binaries, 450 passed, 0 failed |
| `cargo nextest run -p sluice --test cli --test outcomes --test requests` | 456 run: 454 passed, **2 failed** (`cli status_lists_the_queue`, `cli status_and_overview_show_a_hold_while_it_lasts`) |
| `cargo test -p sluice --features tools --test end_to_end -- a_landing_is_a_delivery_in_its_drives_store a_drives_deliveries_are_read_after_the_host_starts_again reads::` | 3 passed; `reads::a_read_beside_a_host_changes_nothing` and `reads::a_listing_or_a_wait_starts_no_queue` ran past their 600 s limit. The same hang happens on the bolt (below), so this host causes it, not the work. |
| `moon run plugin-sluice:validate` | passed |
| `vale site/src/content/docs/reference/state.md site/src/content/docs/reference/commands.md` (from the dev environment) | 0 errors, 0 warnings, 60 suggestions |
| `boom show` of each claim that task 7.1 names | each has a version that waits: `a-delivery-in-sluices-store-names-its-repository-and-branch@eca22abc8665`, `an-outcomes-outbox-item-stays-until-its-delivery-stands@39964fa5efea`, `the-round-that-decides-an-outcome-records-its-delivery@9e40cd600675`, `sluice-says-where-a-hand-over-reached-on-the-hosts-log@c40f011c98ba`, `sluices-delivery-events-need-sluice-deliver@ba4fb604b702`, `sluice-outcomes-reads-every-delivery-after-a-position@99b9b079acc5` (amends the accepted `835d1815bb15`) |

Every test name the tasks give is defined in the crates, except the
names the tasks say are removed, which are gone.

## What fails

The bolt's own revision (`90dfa33`) was checked out in a scratch worktree
and the same tests were run through `sluice exec` there. Items 2 and 3
pass on the bolt. The test of item 1 is on the bolt unchanged.

1. **`sluice-core` `ops::tests::the_narrowed_collect_hands_over_only_the_one_named`
   deadlocks.** The test binary was still on this one test after more
   than 10 minutes. A stack sample shows the test thread waiting forever:
   `found` → `Sluice::owed` → `FakeDeliveries::hold` → `Condvar::wait`.
   In `crates/sluice-core/src/ops.rs`, the test keeps
   `let owed = s.owed(&me("unit-a"), Collect::New)` alive, and that
   `Owed` holds the drive `local`'s hold. It then calls
   `found(&h, "unit-a")`, which calls `owed` again and waits for that same
   hold. `Owed` now holds each store's hold until it is dropped
   (design.md, decision 6), so the test must let go of its first `Owed`
   before it reads again. Task 5.1's command does not run this test.
   Because it never ends, `cargo nextest run -p sluice-core`, the crate's
   test task, never ends either.

2. **`sluice-store::schema an_event_added_to_the_schema_alone_fails_the_check`
   fails.**
   ```
   panicked at crates/sluice-store/tests/schema.rs:83:5:
     left: [("mod.rs", Differs), ("v1.rs", Differs)]
    right: [("v1.rs", Differs)]
   ```
   At weir `47487cc3`, the generator writes each version's event list
   into `events/mod.rs`. So an event added to `schema/v1/` alone now makes
   `mod.rs` differ as well as `v1.rs`. Task 3.1 moved weir but left this
   test's expectation unchanged. It passes on the bolt (weir `184d9747`).

3. **`sluice::cli status_lists_the_queue` and
   `sluice::cli status_and_overview_show_a_hold_while_it_lasts` fail.**
   `sluice status <branch>`'s `OWED` section prints other times than the
   tests expect. In `status_lists_the_queue` (cli.rs:1541):
   ```
   expected: 2:failed #2  owed until 2026-10-18T09:00:10Z · handed over by notice at 2026-10-11T09:00:19Z
   printed:  2:failed #2  owed until 2026-10-18T09:00:15Z · handed over by notice at 2026-10-11T09:00:16Z
   ```
   `status_and_overview_show_a_hold_while_it_lasts` (cli.rs:7110) fails
   the same way in its `OWED` lines. This branch doesn't change
   `crates/sluice/tests/cli.rs`. Its expected times are the fake clock's
   times when the delivery was recorded at the decision. A delivery is
   now recorded later, when the round performs its outbox (design.md,
   decision 4), so its `recorded_at`, its expiry and the hand-over's time
   move. Both tests pass on the bolt. The code stage must settle what
   `sluice status` prints here: update the expected lines to the order
   that decision 4 gives, or change the order.

4. **Not the work's: end-to-end tests with a host process hang on this
   host.** `reads::a_read_beside_a_host_changes_nothing` (task 5.6) and
   `reads::a_listing_or_a_wait_starts_no_queue` hang until their 600 s
   limit, under `cargo test` and under nextest. Under nextest,
   `resident::a_landing_is_a_delivery_in_its_drives_store` and
   `resident::a_drives_deliveries_are_read_after_the_host_starts_again`
   (task 3.7) fail too: they passed under `cargo test`. A stack sample of
   the test's `sluice host` shows its upkeep stuck in the file watcher:
   `Watch::repository` → `Stream::add` → `notify`'s `FsEventWatcher::watch`
   → `stop` → `pthread_join`. In the resident tests, the host took 60 s
   to end when a new host took its place ("takes the host's place" at
   02:01:57, "ends" at 02:02:57), so the next read found no host. On the
   bolt, `reads::a_read_beside_a_host_changes_nothing`,
   `reads::a_listing_or_a_wait_starts_no_queue` and
   `resident::the_host_process_hands_over` hang the same way past 600 s.
   This branch does not change `host_process/watch.rs` or upkeep.
   deneb's own sluice host (0.116.8) also stopped answering for about
   50 s, 01:25:57 to 01:26:49 UTC, and refused three `sluice exec` calls
   in that time. Those runs were made again. This hang is the host's
   FSEvents, and it is reported here, not for the code stage.

## Requirements and scenarios

Each scenario of the change's specs, and what holds it. Where a test
named here fails above, the scenario is not shown to hold.

### drive-store

- The branch's records stay the queue's records / A store that cannot be
  written: `recorded::tests::a_failing_store_leaves_the_write_standing`; the
  delivery's retry: `deliveries::a_store_that_cannot_be_written_then_can_records_the_delivery`.
- Version 4 holds a delivery's four events / weir reads the four
  versions: `schema the_generated_rust_is_what_weir_writes` passes;
  versions 1–3's events are unchanged, and the generator's new `SCHEMA`
  constant is added to `v1.rs`–`v3.rs` (decision 10). The check that an
  event added alone fails is item 2.
- Each delivery event's examples read as its schema gives them:
  `schema each_delivery_events_examples_read_back` (generated type and
  `weir_delivery::json`).
- A delivery event's fields: `schema a_delivery_events_fields`.
- sluice host reads the deliveries of each store it keeps / A drive's
  deliveries after a restart:
  `resident::a_drives_deliveries_are_read_after_the_host_starts_again`
  (passed under `cargo test`; item 4 under nextest);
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
  `an_earlier_logs_handed_and_confirmed_lines_read`; no `deliveries.jsonl`,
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
  "A later delivery of another branch stays owed" has no test of its own.
  weir's `pending`, which weir's pack holds, gives it.
- A position that is not a number is refused: `a_position_that_does_not_read_is_refused`
  (a number, and the earlier list form); `--drive` is refused with exit 2
  in `crates/sluice/src/lib.rs`.
- A delivery's number is its place in its store's order:
  `two_outcomes_of_two_branches_are_numbered_in_their_stores_order`;
  `resident::a_landing_is_a_delivery_in_its_drives_store` (passed under
  `cargo test`; item 4 under nextest).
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
  `landing::a_held_landing_is_owed_to_its_submitter`. The `OWED` section's
  printed times are item 3.

### inbox

- The scenarios of collecting a worktree's outcomes: `inbox.rs`'s suite
  (`one_collect_finds_the_outcomes_of_every_branch`,
  `one_collect_finds_the_outcomes_of_two_drives`,
  `a_failure_withdrawn_by_a_resubmission_is_not_found`,
  `a_request_from_the_worktrees_branch_is_collected`, …),
  `outcomes.rs`'s inbox tests, and `ops::tests::another_repositorys_outcome_on_the_same_branch_is_not_found`.
- The command and the round never both deliver one outcome:
  `inbox_delivers_what_a_refused_push_left_and_no_round_pushes_it`,
  `an_outcome_collected_is_not_pushed_by_the_next_round`. The narrowed
  collect's own test is item 1.
- A folder with no files checked out: its log line, reaching the agent,
  in `inbox_json_holds_the_contracts_fields_for_each_outcome`. The
  reading of `HEAD`'s branch is unchanged and was not run again here.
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
  tests and `cli a_waiting_submit_confirms_its_landing_on_receipt_and_leaves_a_blame_owed`
  (passed under nextest). `wt submit` passes `--confirm-landing` on that
  same path.

### queue-home

- A carry leaves each delivery in its store: `home::tests::a_carry_leaves_each_delivery_in_its_store`
  (a blame stays owed under its number, a confirmed landing stays
  confirmed); the racing submit: `homes::a_submit_racing_the_carry_is_written_in_the_new_home`.

### submit-by-name

- `delivered::a_submission_by_name_is_delivered_by_nothing`.

### The site and the plugin (task 6.1)

`reference/state.md` and `reference/commands.md` name no
`deliveries.jsonl` and give `sluice outcomes --drive <id> --after <number>`.
The plugin's `using-sluice` skill gives the same read and says that a
confirmation covers the worktree's earlier outcomes in its store,
whatever their branch.
