# Verify: sluices-store-syncs-a-landing-live

Verified on deneb, 2026-12-01, on `change/sluices-store-syncs-a-landing-live`,
cut from `main`.

## The whole checks

`sluice exec main`, main's gate (`#check-fast`, `#check-tools`,
`#check-e2e`, `.config/sluice.toml`), ran once at `766d19d0b` and passed:
34 tasks, 12 of them replayed, exit 0.

| Task | Outcome |
|---|---|
| `cli:test` | 1239 tests run, 1239 passed, 11 skipped |
| `cli:tools` | 378 tests run, 378 passed, 70 skipped |
| `cli:e2e` | every step `ok` |
| `conformance:test` | 435 tests run, 435 passed |
| `core:test` | 186 tests run, 186 passed |
| `store:test` | 43 tests run, 43 passed, 1 skipped (`a_landing_reaches_a_second_host`, ignored unless named) |
| `fakes:test`, `seams:test` | 18 and 5 passed |
| `root:specs` | 96 passed, 0 failed |
| `root:lint`, `root:format`, `nix:*`, `plugin-*`, `models:typecheck`, the rest | passed |

While it ran, the place's head moved to `08b9bc32e`, a commit that changes
three comments in `crates/sluice-store/cloud.sh` and
`crates/sluice-store/moon.yml`, at the operator's word, so that they name
the cloud's local stage and no hosting product. sluice therefore said
"not recorded: the worktree moved from 766d19d to 08b9bc3 while the run
ran": the pass holds for `766d19d0b`, and no result is recorded for the
head that this report's commit sits on. The landing's own gate runs it.

By hand, as tasks 2.3 and 4.6 say: `vale` over
`site/src/content/docs/reference/commands.md` and
`site/src/content/docs/reference/state.md` gives 0 errors and 0 warnings
(59 suggestions).

## OpenSpec

- `openspec instructions apply --change sluices-store-syncs-a-landing-live --json`:
  state `all_done`, 16 of 16 tasks complete.
- `openspec validate sluices-store-syncs-a-landing-live --strict`: valid.

## Tasks against the work

Each test that a task names exists where the task says, and ran in the gate
above, save the one outside it.

| Task | Where it stands |
|---|---|
| 1.1 | `Cargo.toml` takes weir's crates, `weir-resident` and `weir-attach` among them, at weir's landing of `fix--weir-resident-keeps-its-rules`, and LiveStore's at `afterthought/livestore-contrib` `cf7fd4cb`; `root:lint` passed. |
| 1.2 | `flake.nix` names both hashes (`43f25731a`). |
| 2.1 | `sluice-core` `ops.rs`: `a_submission_keeps_the_drive_its_submit_names`, `a_submission_with_no_drive_names_none`; `records.rs` keeps `drive` optional, format `sluice/submission@1`; a carry clones the record (`home.rs`), so it keeps the drive. |
| 2.2 | `--drive` with `value_parser = drive_id` over `DriveId::new`, conflicting with `--check` and `--status`; `cli.rs` `a_drive_is_of_a_drives_form`, `a_submit_keeps_its_drive`; `usage.rs` `a_drive_with_check_or_status_is_refused` and the help test; `protocol.rs` `the_changes_read_back`. Pull requests' submissions carry none (`pulls.rs`). |
| 2.3 | `reference/commands.md` and the plugin's `submit.md` name `--drive`; `plugin-sluice:validate` passed. |
| 3.1 | `written.rs` `each_event_names_its_submissions`, `a_result_names_its_candidates_submissions`. |
| 3.2 | `recorded.rs` routes each event to each drive once, says once for records that do not read, and commits drive by drive; its five tests exist and passed. |
| 3.3 | `tests/lives.rs` `two_submissions_of_one_drive_land_in_its_store`, `a_combination_of_two_drives_lands_in_both_stores`. |
| 4.1 | `drive.rs` opens through `weir_resident::store::open` with one tracker and stop token; `open.rs` is gone; its three tests exist. |
| 4.2 | `Stores::attaching` reads `accounts/<account>/host.toml` in order, skips `local`, fails naming the unread files; its five tests exist. |
| 4.3 | `Stores::store` compares backends at each commit and reopens; `a_store_takes_its_new_backend_at_its_next_commit`. |
| 4.4 | `host_process/mod.rs` gives `flume_accounts_in` and `HostCredentials`; `drive_store_keeps_each_drives_landings_apart`. |
| 4.5 | `drive_store_with_a_host_toml_that_does_not_read_holds_up_no_landing`. |
| 4.6 | `reference/state.md` names `host/stores/sluice_<drive>/` and when a store syncs; Vale as above. |
| 5.1 | `tests/cloud.rs` `a_landing_reaches_a_second_host` (ignored), `cloud.sh`, and `store:cloud` with `cache: false`, `runInCI: false`. Outside every gate; commit `743732eaf` records it passing by hand against the cloud's main at `e783802c`. Not run again here: it needs a checkout of a private repository. |
| 6.1 | On deneb, `~/.local/state/sluice/host/stores/` does not exist, so nothing is written. |

## Requirements and scenarios

| Requirement | Scenarios | Met by |
|---|---|---|
| A submission's drive is the one its submit names | A submit that names a drive; names no drive; several worktrees as one act | `a_submit_keeps_its_drive`, the core's two unit tests; the carry clones the record |
| A drive that is not of a drive's form is refused | A drive with a slash; a drive with a status | `a_drive_is_of_a_drives_form` (exit 64, words name the drive, nothing queued); `a_drive_with_check_or_status_is_refused` |
| Each event goes to the store of each drive its submissions carry | One drive; two drives in one combination | `lives.rs`' two tests; `recorded.rs`' unit tests |
| A drive's store syncs while an account's host.toml names its drive | A landing reaches the cloud; a drive that no host.toml names; the host attaches while sluice host runs | `a_landing_reaches_a_second_host` (by hand); `drive_store_keeps_each_drives_landings_apart` and `a_drive_that_no_host_toml_names_has_no_backend`; `a_store_takes_its_new_backend_at_its_next_commit` |
| A host.toml that does not read holds a drive's store closed | A later format | `drive_store_with_a_host_toml_that_does_not_read_holds_up_no_landing`; `a_host_toml_that_does_not_read_opens_no_store`; `local_reads_no_host_toml` |
| sluice host is the one process that opens the store (modified) | A hand-over keeps every event; a second host process opens no store | `Stores::shut` and the reopen in `Stores::store`; `drive_store_keeps_a_landing_across_a_hand_over` and `drive_store_is_opened_by_no_second_host_process` |
| A submission with no drive goes to the drive local (renamed, modified) | Two repositories, one store; a drive's own folder | `Drive::local`, `Stores::folder`; `drive_store_holds_two_repositories_landings` and `drive_store_keeps_each_drives_landings_apart` |

## Outcome

The whole checks pass, OpenSpec's checks pass, and the work meets every
task, requirement and scenario of the change. The change is archived.
