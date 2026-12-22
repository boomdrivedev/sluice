# Verify

The change `sluice-serves-each-repository-its-hosts-drives-register`, on
`change/sluice-serves-each-repository-its-hosts-drives-register` at
`96b64315f`, read against
`bolt/a-check-runs-only-on-the-machines-set-aside-for-it` at `114cd9345`.
Verified 2026-12-22.

The checks pass and OpenSpec finds the change valid. The work falls
short in one place, so the change is not archived: once a repository
leaves its drive, a preview the cloud asked for there is never released.

## The checks

`sluice exec bolt/a-check-runs-only-on-the-machines-set-aside-for-it` ran
once and ended with exit 0: 10 tasks passed, one of them replayed.
sluice recorded 9 results for `96b6431`. Passed: `nix:typecheck`,
`root:changes`, `root:fence`, `root:commits`, `root:lint`,
`root:format`, `store:test` (replayed), `cli:aws`, `cli:test` (1,652
tests) and `cli:count` (31 tests).

## OpenSpec

Run in the development shell, at the pinned 1.14.3:

- `openspec instructions apply --json` reads 19 of 19 tasks done.
- `openspec validate --strict` says the change is valid, exit 0.

## What falls short

The main spec preview-asks, which this change leaves as it is, holds of
every preview the host made for an ask:

- "An ask's preview ends at its lease's end": "`sluice host` SHALL
  release an ask's preview once its lease's end has passed, within a
  minute of it, and the store SHALL hold its `v2.PreviewEnded` naming
  `released`."
- "A stop ends the preview its ask made": "Once the store holds a
  `v3.PreviewStopAsked` naming a preview that the host made for an ask,
  `sluice host` SHALL release that preview".

The change has the host take the cloud's asks in a repository that only
its drive registers. When that repository leaves its drive while such a
preview is up, and the index does not list it, neither holds. Found by
reading the code, not by a run:

- The drive's asks are read again at each change of them and each minute.
  The read asks `Find` for the repository (`host_process/mod.rs:2452`),
  which renews the registrations and lists the repository no more.
  `Asks::read` (`host_process/asks.rs:241`) then commits a
  `v3.PreviewDeclined` of the ask, though its preview has started, and
  keeps the ask no longer. The open asks are those with no decline, so no
  later read, lease's end or stop finds it.
- A standing preview is not work in play: `asks::todo` gives `Nothing`
  until its lease ends or its stop is asked. So the scheduler ends
  (`Scheduler::leaves`). A lease's end that is still kept wakes the
  repository through `Tasks::event` (`host_process/tasks.rs:654`), which
  returns for a repository the host serves no longer.

The preview's processes, ports and checkout then stay until someone runs
`sluice release` by hand, and the store says that the host declined a
preview that is up.

Before this change the host's list lost a repository only when its
directory was gone, so this case is new with it. No test covers it, and
the design's decision 7 does not name previews.

What would meet it: an ask whose preview the host made is neither
declined nor let go because its repository left the drive, and that
repository is read until the preview is released at its stop or its
lease's end. It must hold for a daemon started again after the
repository left, since `Tasks` keeps what left in memory alone. A new
ask there is still declined. The requirement "A repository no drive
registers any more is no longer served for its drive" and design 7 need
to say so, with a scenario and a test.

## The change's own requirements

Met, by the tests named, which passed in `cli:test` or `store:test`
except where said, and by reading the code:

- "sluice host serves each repository its drives register":
  `a_registered_repository_is_found_at_its_clone` and
  `the_host_lists_its_index_and_what_its_drives_register`. "A machine
  where no command ran" rests on
  `a_daemon_takes_the_checks_of_a_repository_its_drive_registers`.
- "A registered repository is found at the host's one clone of it":
  `a_registered_repository_is_found_at_its_clone`.
- "A host with no clone root says it finds no registered repository":
  `a_host_with_no_clone_root_says_so_once`.
- "A change of what the drives register is taken up with no restart":
  `a_read_takes_up_what_the_drives_register_now` and
  `a_scan_lists_what_the_drives_register_now`. "A repository registered
  while it runs" rests on the same end-to-end test.
- "A repository no drive registers any more is no longer served for its
  drive", its four scenarios as written:
  `a_read_takes_up_what_the_drives_register_now`,
  `a_repository_served_no_longer_ends_what_is_in_play_and_is_read_no_more`,
  `a_watch_of_a_repository_served_no_longer_goes_on_by_looks` and
  `the_host_lists_its_index_and_what_its_drives_register`.
- "A host.toml that does not read takes no repository away":
  `a_file_that_does_not_read_takes_no_repository_away` and
  `a_read_takes_up_what_the_drives_register_now`.
- "Finding a registered repository changes nothing and calls no remote":
  `finding_the_registered_repositories_changes_nothing`.
- host-daemon: the daemon moves what `Index::list` gives, the drives'
  repositories among them; the end-to-end test covers another host's
  submission.
- resident-reads:
  `a_listing_or_a_wait_of_a_repository_with_no_queue_says_so`.

The end-to-end test is in `#check-tools`, which is in no gate. This stage
did not run it: the only evidence that it passes is tasks 3.4 and 3.7,
marked done by the apply stage.

## Also seen

Neither is why the change goes back.

- What left is kept in memory alone, so a daemon that starts again after
  a repository left its drive does not go on with a submission that was
  in play there. No scenario covers a restart.
- The host-daemon delta carries over from the main spec three tests by
  names and files that are not in the tree:
  `an_idle_daemon_keeps_running` and
  `a_daemon_lands_a_submission_with_no_other_host_process` in
  `tests/host_process.rs`, and `a_daemon_lands_what_another_host_submits`
  in `tests/peers.rs`. They were stale before this change.
