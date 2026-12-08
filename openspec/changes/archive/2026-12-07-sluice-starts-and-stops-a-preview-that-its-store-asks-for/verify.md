# Verify: sluice-starts-and-stops-a-preview-that-its-store-asks-for

The work at `48d37f9fd` on `change/sluice-starts-and-stops-a-preview-that-its-store-asks-for`,
cut from `bolt/sluice-starts-a-preview-its-store-asks-for` at `3233ae80a`,
read on 2026-12-07.

**Verdict: the work holds.** The whole checks pass, every task is done,
the change validates strictly, and each requirement and scenario of its
four specs is met by code and by a test that passed.

## The whole checks

`sluice exec bolt/sluice-starts-a-preview-its-store-asks-for`, the
branch's gate, `#check-static`, run once on the work as it stands:

| Task | Outcome |
|---|---|
| `root:format` (`treefmt --ci`) | passed, 533 files, 0 changed |
| `root:lint` (`cargo clippy --workspace --all-targets -- -D warnings`) | passed |
| `nix:typecheck` | passed, every case holds |

`passed: 3 tasks`, `recorded 3 results under their keys for 48d37f9`,
exit 0.

## OpenSpec

- `openspec instructions apply --change sluice-starts-and-stops-a-preview-that-its-store-asks-for --json`:
  `state` `all_done`, 19 of 19 tasks complete.
- `openspec validate sluice-starts-and-stops-a-preview-that-its-store-asks-for --strict`:
  `Change 'sluice-starts-and-stops-a-preview-that-its-store-asks-for' is valid`, exit 0.

## The tasks' proofs

Each run through `sluice exec bolt/sluice-starts-a-preview-its-store-asks-for -- …`,
each exit 0:

| Proof | Result |
|---|---|
| `cargo test -p sluice-store` | lib 53, `cloud` 0 (1 ignored), `lives` 4, `previews` 11, `schema` 7 passed; 0 failed |
| `cargo test -p sluice-fakes` | 20 passed |
| `cargo test -p sluice-core preview::tests::` | 9 passed |
| `cargo test -p sluice --lib -- checkout_tests::a_preview_for_an_ask checkout_tests::an_earlier_preview_record_reads_with_no_lease preview::tests:: host_process::asks:: host_process::pass:: host_process::tests::an_attached_host_process_does_not_end_when_idle` | 22 passed |
| `cargo test -p sluice --test previews lease` | 5 passed |
| `cargo test -p sluice --features tools --test end_to_end -- previews::an_ask previews::a_stop_in_the_drives_store an_attached_host_process_outlives_its_queue` | 5 passed |
| `moon run plugin-sluice:validate` | validation passed |
| `vale site/src/content/docs/reference/commands.md site/src/content/docs/reference/state.md` | 0 errors, 0 warnings |

By hand:

- `git rev-parse HEAD:schema/v1 HEAD:schema/v2` prints
  `a41c36e56c7c77ff825f05f3a446021bfeb03a55` and
  `6d96207218648150851c435bf378968d3e4cec80`, and no file of `schema/v1/`,
  `schema/v2/`, `events/v1.rs` or `events/v2.rs` changed against the base
  (task 1.1).
- `boom show` names a proposed version of each claim of task 7.1:
  `sluice-host-takes-a-previews-ask-from-its-drives-store` at
  `2f6912dc74d0`, `an-idle-host-process-ends` at `fc53c0340243` (amending
  the accepted `6928bb83d559`), and
  `sluices-store-records-a-preview-by-its-start-its-up-and-its-end` at
  `3e8dbb47d267`, each with the cause
  `a-preview-starts-from-the-drawer-of-landed-work-or-a-bolt` and its
  origin this change's `design.md`.

## Requirements and scenarios

### drive-store

| Requirement / scenario | Met by |
|---|---|
| Version 3 holds the ask, the stop and the decline | `schema/v3/*.schema.json`; `events/v3.rs` |
| — weir reads the three versions | `schema::the_generated_rust_is_what_weir_writes` |
| — each ask event's examples read back | `schema::each_ask_events_examples_read_back` |
| — an ask's fields | `schema::an_asks_fields` |
| sluice host serves each drive a `host.toml` names | `Stores::served`, `Stores::serve`; `serve_asks` at start, at an accounts change (recursive watch) and at the minute |
| — an attached host with nothing queued | `drive::tests::a_served_drive_opens_with_no_commit`; the four end-to-end asks, taken with no submission |
| — a `host.toml` written while sluice host runs | `drive::tests::a_host_toml_written_later_serves_its_drive_with_its_backend`; `previews::an_ask_waits_for_room_and_starts_once` attaches the host while it runs |
| The store keeps each ask with what became of it | `tables::schema()`'s `preview_asks` |
| — an ask taken and stopped | `tables::tests::an_asks_events_make_one_row` |
| — a preview no ask named | `tables::tests::a_preview_no_ask_named_writes_no_ask` |
| — a second stop | `tables::tests::each_fact_of_an_ask_keeps_its_first_write` |
| A preview's events go to the store of its drive (modified) | `Previewed`, unchanged but for the ask it passes on; `take` runs with the ask's drive |
| — an ask's preview | `previews::an_ask_in_the_drives_store_starts_its_preview` |
| — the three earlier scenarios | `sluice-store` `previews` tests, 11 passed |
| A drive's store syncs while a `host.toml` names its drive (modified) | `Stores::serve` opens a store again with its own backend |
| — the host attaches with nothing to commit | `drive::tests::a_host_toml_written_later_serves_its_drive_with_its_backend` |
| A preview let go is an ended event (modified) | a stop and a lease's end release through `Previewed`, `released` |
| — an ask's preview at its lease's end | `pass::tests::asked::the_release_ends_a_preview_at_its_lease` |

### host-process

| Requirement / scenario | Met by |
|---|---|
| The host process ends once nothing is in play and nothing follows it, unless a `host.toml` attaches it | `idle()` and `attached()` in `host_process/mod.rs` |
| — an attached host's queues empty | `host_process::tests::an_attached_host_process_does_not_end_when_idle`; `resident::an_attached_host_process_outlives_its_queue` |

### preview-asks

| Requirement / scenario | Met by |
|---|---|
| sluice host reads the asks that name its host | `Stores::open_asks` (query by host, no decline, no end), `asks::follow` |
| — an ask for this host | `asks::tests::an_ask_for_this_host_wakes_its_repository`; `drive::tests::the_watch_of_open_asks_wakes_on_an_ask_for_its_host` |
| — an ask for another host | `asks::tests::an_ask_for_another_host_is_left`; `drive::tests::an_ask_for_another_host_is_not_watched` |
| An ask is taken as a preview of its branch and revision | `commands::take_ask` runs `preview::Ask` with the ask's drive and `Asked` |
| — the ask's preview starts | `previews::an_ask_in_the_drives_store_starts_its_preview` (lease listed, `v2.PreviewStarted` under the ask's id); `asks::tests::a_repository_is_found_without_regard_to_case` |
| — the ask's preview comes up | the same test reads `v2.PreviewUp` after `v2.PreviewStarted` |
| An ask's preview waits for room as any preview | the call waits in the host's bound apart from the passes |
| — the bound is full | `previews::an_ask_waits_for_room_and_starts_once` |
| An ask makes one preview | the asks' `taking` set; a record with a run asks nothing |
| — the host starts again while the preview waits | `previews::an_ask_waits_for_room_and_starts_once` (one `v2.PreviewStarted` under the ask's id) |
| — an ask read again | `pass::tests::asked::the_release_takes_an_ask`; `sluice-store` `previews::asked_again_starts_once` |
| A host declines an ask it cannot run | `Asks::answered` commits the refusal's words; `Stores::decline` cuts them to 500 |
| — a repository the host does not hold | `asks::tests::an_ask_of_a_repository_the_host_does_not_hold_is_declined` |
| — a revision the branch has not landed | `previews::an_ask_of_an_unlanded_revision_is_declined` |
| — a revision with no preview table | `preview::tests::an_asks_refusal_is_given_back_with_its_words`; `pass::tests::asked::the_release_declines_a_refused_ask` |
| An ask of a revision whose preview stands is declined | `PreviewRefusal::Standing` |
| — a caller's preview of the same revision | `sluice-core` `preview::tests::an_ask_of_a_revision_whose_preview_stands_is_refused` |
| A failure to take an ask that is no refusal is tried again | `Asks::answered` logs it with the ask's id and commits nothing |
| — a checkout that cannot be made | `pass::tests::asked::a_failure_that_is_no_refusal_is_taken_again` |
| A stop ends the preview its ask made | `todo` gives `Release`; `Sluice::release_asked` |
| — a stop of an up preview | `previews::a_stop_in_the_drives_store_ends_its_preview`; `pass::tests::asked::the_release_stops_an_asked_preview` |
| A stop of a preview that never started ends its ask | `todo` gives `End`; `Stores::end_unstarted` |
| — a stop before the ask is taken; a stop while the preview waits | `pass::tests::asked::the_release_ends_a_stop_of_a_preview_never_started`; `drive::tests::an_unstarted_asks_end_closes_its_row` |
| A stop ends only a preview made for an ask | a record with no lease asks `Nothing` |
| — a stop that names a caller's preview | `pass::tests::asked::a_stop_of_a_callers_preview_ends_nothing` |
| An ask's preview ends at its lease's end | the lease timer in `asks::follow`; `todo` gives `Release` or `LetGo` |
| — a lease that ends while the preview is up | `asks::tests::a_lease_timer_wakes_its_repository`; `pass::tests::asked::the_release_ends_a_preview_at_its_lease` |
| — a lease that ended before the ask was taken | `pass::tests::asked::a_lease_ended_before_the_ask_was_taken_makes_nothing` |
| A stop or a lease's end whose release fails holds the preview | a record with a failed release asks `Nothing`, said once |
| — a release command that fails at a stop | `pass::tests::asked::a_failed_release_at_a_stop_is_not_run_again` |

### preview-release

| Requirement / scenario | Met by |
|---|---|
| sluice never ends a usable preview on its own (modified) | only `release_asked` of a record with a lease, at a stop or its lease's end |
| — a caller's preview has no lease | `previews::a_callers_preview_lists_no_lease`; `pass::tests::asked::a_stop_of_a_callers_preview_ends_nothing` |
| The host's previews are listed (modified) | `preview_json` gives `lease`; `write_preview` prints `until <time>` |
| — an ask's preview lists its lease | `previews::an_asks_preview_lists_its_lease` |

## Observation

Not a failure of any scenario: the follow loop takes a snapshot of the
open asks before it reads them on the pool, so a read of a snapshot
taken just before a decline's commit can keep a declined ask again until
the watch's next read, which that commit wakes at once. A pass would
have to finish its remote ask inside that window to take the ask a second
time. No test reaches it.
