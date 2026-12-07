# Verify: a-preview-is-recorded-in-sluices-store

Branch `change/a-preview-is-recorded-in-sluices-store` at `475e24abe`,
cut from `bolt/sluice-records-each-preview-in-its-store`.

**Verdict: the whole checks pass and the work holds. The change is
archived.**

## The whole checks

`sluice exec bolt/sluice-records-each-preview-in-its-store`, run once:
**passed**, 3 tasks (`root:format`, `root:lint`, `nix:typecheck`). sluice
recorded the 3 results under their keys for `475e24a`. This gate is
`#check-static` alone, so it runs no test.

## OpenSpec

- `openspec instructions apply --change a-preview-is-recorded-in-sluices-store --json`:
  15 of 15 tasks done, 0 remaining.
- `openspec validate a-preview-is-recorded-in-sluices-store --strict`:
  `Change 'a-preview-is-recorded-in-sluices-store' is valid`.

## The tasks' own checks

Each was run through `sluice exec bolt/sluice-records-each-preview-in-its-store --`:

| Check | Tasks | Result |
|---|---|---|
| `cargo test -p sluice-store -p sluice-core -p sluice-fakes` | 1.1, 1.2, 2.1, 2.2, 2.3, 3.2, 3.3, 5.1 | passed: 281 passed, 0 failed, 1 ignored (`cloud.rs`'s live test, which needs the cloud's local stage and is not this change's) |
| `cargo test -p sluice --lib checkout_tests::a_preview_`, and `an_earlier_preview_record_reads_with_no_id` apart, since the task's filter does not reach it | 3.1 | passed: 5 and 1, 0 failed |
| `cargo test -p sluice --lib the_release_records_a_preview_up` | 3.4 | passed: 1 |
| `cargo test -p sluice --lib the_changes_read_back` | 4.1 | passed: 1 |
| `cargo test -p sluice --test previews` | 3.4, 4.1 | passed: 17, 0 failed |
| `cargo test -p sluice --test usage` | 4.1 | passed: 13, 0 failed |
| `cargo test -p sluice-conformance` | 3.1, 3.2 (each caller of `Checkout::preview`) | passed: 442, 0 failed |
| `cargo test -p sluice --features tools --test end_to_end previews` | 5.2 | passed: 3, 0 failed, `a_previews_life_reaches_its_drives_store` among them |
| `vale` on `reference/commands.md` and `reference/state.md` | 4.2, 5.3 | 0 errors, 0 warnings, 61 suggestions |
| `moon run plugin-sluice:validate` | 4.2 | passed |

Each test that a task names exists where the task names it, and ran and
passed.

Task 1.1: `git rev-parse HEAD:schema/v1` prints
`a41c36e56c7c77ff825f05f3a446021bfeb03a55`, the tree the cloud's pin
names, and the branch changes no file of `schema/v1/` and no line of
`crates/sluice-store/src/events/v1.rs`. Each of the three events of
`schema/v2/` is closed (`additionalProperties: false`), names
`x-permission` `sluice.preview`, has a title and two examples or more
(`PreviewEnded` four). `shared.schema.json` gives `preview` as a version 4
UUID by its pattern.

Task 6.1: `boom show` lists `a-previews-drive-is-the-one-its-caller-names`
at `7be99aafb19d` and
`sluices-store-records-a-preview-by-its-start-its-up-and-its-end` at
`ea29591b350d`, each proposed, each with the cause
`a-preview-starts-from-the-drawer-of-landed-work-or-a-bolt` and this
change's `design.md` as its origin. The second changes
`each-event-of-sluices-store-is-one-kind-of-line-of-a-branchs-log@fea4cc0ec8c3`.

## Requirements and scenarios

### drive-store

- **Version 2 of the store's schema holds a preview's events.** weir
  reads both versions: `the_generated_rust_is_what_weir_writes` holds
  `v1.rs`, `v2.rs` and `mod.rs` to what weir at `184d9747` writes. Each
  example reads back as the same JSON value
  (`each_preview_events_examples_read_back`).
- **Each preview started is a started event.** `Previewed::preview_run`
  commits `v2.PreviewStarted` only where the record held no run, so a
  second asking starts nothing (`a_previews_life_is_three_events_in_its_drives_store`,
  `asked_again_starts_once`). The event names the repository, the branch,
  the revision, the id, the filled-in addresses and the time.
- **A preview read up is an up event.** `Sluice::record_previews_up`
  records up a preview whose run ended with every check passed and none
  timed out, once, under its branch's lock taken with no wait. `sluice
  preview` records ups in each view, `sluice previews` before it lists,
  and the host's `pass::release` after its releases; `previews_in_play`
  counts a preview up and not recorded, so the idle tick takes the pass
  (`a_preview_up_and_not_recorded_is_in_play`,
  `the_release_records_a_preview_up`,
  `a_preview_up_is_recorded_by_the_next_listing`, which reads twice and
  records once). A failed command is never up
  (`a_failed_preview_is_never_recorded_up`,
  `a_failed_command_ends_failed_and_is_never_up`).
- **A preview let go is an ended event.** `released` for `sluice release`
  (`a_previews_life_is_three_events_in_its_drives_store`, and end to end
  in `a_previews_life_reaches_its_drives_store`); `failed` for a release
  given the command's output, once, a later release by its caller ending
  nothing more (`a_failed_preview_released_by_its_caller_ends_once`);
  `gone` for `release_gone`, which frees the place whatever its command
  did (`a_gone_checkout_ends_gone`); `accepted` for `free`. A release
  that fails returns its error before any end, and the record keeps no
  failed output, so the accept ends it
  (`a_failed_release_ends_nothing_until_accepted`).
- **A preview's events go to the store of its drive.** `commit` takes
  the record's drive, or `local` with none
  (`a_preview_with_no_drive_goes_to_local`; end to end, `sluice_d1` holds
  the three events in order and `sluice_local` none). A preview that never
  started has no run, and one with no id commits nothing
  (`a_preview_that_never_started_has_no_event`,
  `a_preview_with_no_id_has_no_event`).
- **A store that fails holds up no preview.** A failed commit is said
  through `Stores::say`, naming the store and the preview, and the call's
  answer stands (`a_store_that_cannot_be_written_holds_up_no_preview`:
  the preview is recorded up and released, and three lines name
  `sluice_local` and the preview).
- **The store holds only what its events name.** The events of version 2
  hold no path, port, name or output by their closed schemas
  (`no_preview_event_holds_a_path_or_output`); the submission scenario is
  version 1's and unchanged.

### preview

- **A preview's drive is the one its asking names.** `--drive` is passed
  from `Command::Preview` through `Request::Preview` and `preview::Ask` to
  `Sluice::make_preview` and the seam's record
  (`a_preview_keeps_the_drive_it_names` with the UUID of the scenario,
  `a_preview_with_no_drive_names_none`); asking again with `d2` gives
  back the same preview, still naming `d1`, with its id
  (`asking_again_keeps_the_first_drive`,
  `a_preview_asked_again_keeps_its_first_drive`).
- **A preview's drive not of a drive's form is refused.** `--drive` takes
  the parser `drive_id` that `sluice submit --drive` takes, so `a/b` and
  the empty drive fail to parse with words naming the drive, before any
  request is sent, and the binary maps an unreadable line to `USAGE`, 64
  (`a_preview_drive_not_of_a_drives_form_is_refused`: no preview made, no
  request sent).

## Findings

None that holds the change back.
