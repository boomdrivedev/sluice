# Verify

The change `sluice-serves-each-repository-its-hosts-drives-register`, on
`change/sluice-serves-each-repository-its-hosts-drives-register` at
`a933858f3`, read against
`bolt/a-check-runs-only-on-the-machines-set-aside-for-it` at `114cd9345`.
Verified 2026-12-22.

The checks pass, OpenSpec finds the change valid, and the work meets its
specs, so the change is archived.

## The checks

`sluice exec bolt/a-check-runs-only-on-the-machines-set-aside-for-it` ran
the checks once and ended with exit 0: 10 tasks passed, one of them
replayed. sluice recorded 9 results for `a933858`. Passed:
`nix:typecheck`, `root:changes`, `root:fence`, `root:commits`,
`root:lint`, `root:format`, `store:test` (replayed), `cli:aws`,
`cli:test` (1,655 tests) and `cli:count` (31 tests).

The command was started twice. The first start, from the change's own
folder by mistake, was refused with exit 3 as "does not appear to be a
git repository", and ran no check.

## OpenSpec

Run in the development shell, at the pinned 1.14.3:

- `openspec instructions apply --json` reads 23 of 23 tasks done.
- `openspec validate --strict` says the change is valid, exit 0.

## A preview the cloud asked for outlives its repository's drive

An earlier verify, at `96b64315f`, found that such a preview was declined
and never released. `4fb65e054` meets it, by reading the code and by
these tests, which passed in `cli:test`:

- An ask is kept, marked as left, while its call runs or its preview's
  record stands in the clone, in a host process started afterwards too,
  and a new ask there is declined:
  `an_ask_whose_preview_stands_is_kept_as_its_repository_leaves_the_drive`.
- Such a repository's asks are acted on by a call that runs no round, and
  the preview is released at its stop or its lease's end:
  `the_release_of_a_repository_that_left_ends_its_asked_preview_alone`.
- One such call runs at a time:
  `one_call_apart_acts_on_a_repositorys_asks`.

## The other requirements

Met, by the tests named, which passed in `cli:test` or `store:test`, and
by reading the code:

- "sluice host serves each repository its drives register" and "A
  registered repository is found at the host's one clone of it":
  `a_registered_repository_is_found_at_its_clone`,
  `the_host_lists_its_index_and_what_its_drives_register` and
  `each_registration_of_the_hosts_drives_is_given`.
- "A host with no clone root says it finds no registered repository":
  `a_host_with_no_clone_root_says_so_once`.
- "A change of what the drives register is taken up with no restart":
  `a_read_takes_up_what_the_drives_register_now` and
  `a_scan_lists_what_the_drives_register_now`.
- "A repository no drive registers any more is no longer served for its
  drive": `a_read_takes_up_what_the_drives_register_now`,
  `a_repository_served_no_longer_ends_what_is_in_play_and_is_read_no_more`,
  `a_watch_of_a_repository_served_no_longer_goes_on_by_looks` and
  `the_host_lists_its_index_and_what_its_drives_register`.
- "A host.toml that does not read takes no repository away":
  `a_file_that_does_not_read_takes_no_repository_away` and
  `a_read_takes_up_what_the_drives_register_now`.
- "Finding a registered repository changes nothing and calls no remote":
  `finding_the_registered_repositories_changes_nothing`.
- host-daemon: the daemon moves what `Index::list` gives, the drives'
  repositories among them.
- resident-reads:
  `a_listing_or_a_wait_of_a_repository_with_no_queue_says_so` and
  `an_index_that_cannot_be_read_starts_no_queue`.

## What this stage did not run

The end-to-end tests are in `#check-tools`, which is in no gate. That
they pass rests on the apply stage, which marked their tasks done:

- `a_daemon_takes_the_checks_of_a_repository_its_drive_registers` (3.4
  and 3.7), the whole path of "A machine where no command ran" and "A
  repository registered while it runs".
- `an_asked_preview_ends_at_its_lease_though_its_repository_left_the_drive`
  and
  `an_asked_preview_ends_at_its_stop_though_its_repository_left_the_drive`
  (3.10), the whole path in a real daemon of the two scenarios that end an
  asked preview.
- `a_listing_or_a_wait_starts_no_queue`, which resident-reads names and
  this change leaves as it was.

## Also seen

None of these holds the change back.

- A host process follows on the store of a drive that no `host.toml`
  names any more, but one started afterwards does not open that store.
  So where the drive itself is gone from the host, not only the
  repository's registration, and the host process then starts again, an
  asked preview still up is ended by no lease or stop. This is so of any
  asked preview, in a repository of the index too, and was before this
  change. The scenarios here cover a registration taken away.
- What left is kept in memory alone, so a daemon that starts again after
  a repository left its drive does not go on with a submission that was
  in play there. No scenario covers a restart.
- The host-daemon delta carries over from the main spec three tests by
  names and files that are not in the tree:
  `an_idle_daemon_keeps_running` and
  `a_daemon_lands_a_submission_with_no_other_host_process` in
  `tests/host_process.rs`, and `a_daemon_lands_what_another_host_submits`
  in `tests/peers.rs`. They were stale before this change.
