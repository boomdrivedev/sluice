# Verify: sluices-inbox-is-each-readers-own-position

Branch `change/sluices-inbox-is-each-readers-own-position` at `a7185b47f`,
cut from `bolt/sluices-readers-keep-their-own-positions`.

**Verdict: the whole checks pass and the work holds. The change is
archived.**

## The whole checks

`sluice exec bolt/sluices-readers-keep-their-own-positions`, run once:
**passed**, 3 tasks (`root:format`, `root:lint`, `nix:typecheck`). sluice
recorded the 3 results under their keys for `a7185b4`. This gate is
`#check-static` alone, so it runs no test.

## OpenSpec

- `openspec instructions apply --change sluices-inbox-is-each-readers-own-position --json`:
  24 of 24 tasks done, state `all_done`.
- `openspec validate sluices-inbox-is-each-readers-own-position --strict`:
  `Change 'sluices-inbox-is-each-readers-own-position' is valid`.

## The tasks' own checks

Each was run through `sluice exec bolt/sluices-readers-keep-their-own-positions --`:

| Check | Tasks | Result |
|---|---|---|
| `cargo test -p sluice-core -p sluice-conformance --no-fail-fast` | 2.2, 2.3, 2.5, 3.1, 3.4, 3.5, 4.1, 4.3, 4.4, 5.1 | passed: 637 passed, 0 failed (`sluice-core` 195, `sluice-conformance` 442) |
| `cargo test -p sluice --test outcomes --test plugin_docs --no-fail-fast` | 2.4, 3.2, 3.3, 4.3, 6.1–6.5 | passed: `outcomes` 38, `plugin_docs` 2, 0 failed |
| `vale` on `reference/commands.md`, `guides/claude-code.md`, `reference/state.md` | 3.6, 4.2, 6.6 | 0 errors, 0 warnings, 64 suggestions. The same three pages on the base give 67 suggestions, so the change adds none |
| `moon run plugin-sluice:validate` | 3.7 | passed |

Each test that a task names ran and passed, including
`a_branchs_history_skips_its_finished_deliveries`,
`a_delivery_moves_to_the_finished_records_with_its_submission`,
`a_carry_takes_the_feed_its_positions_and_its_next_number`,
`every_way_that_confirms_moves_the_readers_position`,
`outcomes_gives_every_delivery_past_a_position` and
`every_command_is_named_in_the_skills`.

Task 1.1: `boom show an-outcome-is-owed-to-the-entrys-work-until-its-reader-confirms`
lists the new version `cd728315b503` as proposed. It amends
`7aafe19c8a43`, and this change's design is its origin.

Task 2.1: every weir crate in `Cargo.toml` is at `184d9747`. That
revision is weir's main landing `bolt/weirs-readers-keep-their-own-positions`,
which lands `weirs-deliveries-are-owed-past-each-readers-position`, and
the comment above the crates names that change.

## Requirements and scenarios

- **outcome-positions.** One numbered feed for each branch
  (`a_delivery_takes_the_next_number_in_its_branchs_feed`). `sluice
  outcomes` in all its forms, all passing: with and without `--after`,
  in branch then number order, in text with its `position:` line, as a
  read that moves nothing, refusing `--after` with exit 2, keeping an
  unreadable branch's number with exit 3, and with no host. Positions
  for readers with no storage are held apart on each branch, and a later
  confirmation passes an earlier delivery
  (`a_reader_is_owed_each_delivery_past_its_position`,
  `confirming_a_later_delivery_confirms_the_earlier`).
- **outcome-confirm.** A confirmation moves the position. A key at or
  before the position writes nothing and says where the position stands
  (`a_confirmation_at_or_before_the_position_says_where_it_stands`). The
  operator confirms for the reader (`every_way_that_confirms_moves_the_readers_position`).
- **outcome-deliveries.** A delivery moves whole to the finished records
  with its submission, and a blame stays live
  (`a_delivery_moves_to_the_finished_records_with_its_submission`, and
  `a_delivery_moves_to_the_finished_records_whole` in conformance). A
  status still reads it: `Sluice::history` reads only the finished
  submissions (`records::finished_id`) and is the only reader of every
  finished record (`a_branchs_history_skips_its_finished_deliveries`,
  `status_shows_an_expired_blame_with_its_reader_never_confirmed`,
  `a_branch_is_removed_only_once_its_work_has_landed_into_another`). A
  resubmission moves the position. A line that does not read names
  `deliveries.jsonl` and `format` (`deliveries_that_do_not_read_name_the_file`,
  with `weir-delivery/99`).
- **owed-outcomes.** The `OWED` section lists what lies past each
  reader's position. Each `delivery` gives `number`, and a finished one
  is given whole
  (`status_json_gives_a_decided_submissions_delivery_and_none_before`).
- **inbox and outcome-delivery.** The inbox hands over what lies past
  its readers' positions, and `--confirm` moves to the last delivery it
  hands over. The round pushes nothing a confirmation passed. A wait, a
  request's post, a resubmission and `wt submit` move the position
  (`every_way_that_confirms_moves_the_readers_position`,
  `the_round_pushes_no_outcome_a_confirmation_passed`, and the
  conformance `inbox`, `confirm` and `delivered` suites).
- **queue-home.** A carry writes the whole feed, live and finished, under
  its numbers, with the positions and the next number
  (`a_carry_takes_the_feed_its_positions_and_its_next_number`, and the
  conformance `homes` suite).
- **resident-reads.** `sluice host` answers `Request::Outcomes` as a read
  (`host_process/reads.rs`).
