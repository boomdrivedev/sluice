# Verify

The change `sluice-serves-each-repository-its-hosts-drives-register`, on
`change/sluice-serves-each-repository-its-hosts-drives-register` at
`dc90ef44c`, read against
`bolt/a-check-runs-only-on-the-machines-set-aside-for-it` at `114cd93`.
Verified 2026-12-22.

The work falls short in two places, so the change is not archived: the
check `root:fence` fails, and a repository that no drive registers any
more is still looked at and served.

## The checks

`sluice exec bolt/a-check-runs-only-on-the-machines-set-aside-for-it` ran
once and ended with exit 1: 9 tasks completed, 1 failed. sluice recorded
10 results for `dc90ef4`.

`root:fence` failed:

```text
error[git-remote-calls-rust]: git's fetch, ls-remote, pull or remote update runs outside the files the fence lists
     ┌─ crates/sluice/tests/end_to_end/resident.rs:2009:22
2009 │         d.repo.git(&["fetch", "-q", "origin"]);
     = Only sluice host calls a remote, through crates/sluice/src/profiles/pushed_refs/transport.rs
       (sluice-host-alone-fetches-and-only-when-an-act-asks). A file that must
       make such a call is added to this rule's ignores in
       .config/ast-grep/rules/git-remote-calls.yml, saying what it calls the remote for.
```

The call is in the new test
`a_daemon_takes_the_checks_of_a_repository_its_drive_registers`.

These passed: `nix:typecheck`, `root:changes`, `root:format`,
`root:commits`, `root:lint`, `store:test`, `cli:aws`, `cli:test`
(1,650 tests) and `cli:count` (31 tests).

## OpenSpec

- `openspec instructions apply --json` reads 16 of 16 tasks done.
- `openspec validate --strict` says the change is valid, exit 0.

## What falls short

registered-repositories, "A repository no drive registers any more is no
longer served for its drive": "sluice host SHALL serve it only where its
index lists it. What is in play there then SHALL go on to its end, and
once nothing is, the host SHALL look at it no more."

Found by reading the code, not by a run. The scan lists the repository no
longer, but nothing ends its scheduler or tells it so:

- `Tasks` holds a scheduler for each repository the scan ever listed.
  `Scheduler::run` (`crates/sluice/src/host_process/tasks.rs`) ends only
  at a stop or where the repository is gone.
- `Scheduler::backstop_at` makes a reading due a minute after the last
  wherever nothing is in play. It asks nothing of whether the host still
  serves the repository.
- A look that finds work in play sets `wants_worker`, which binds a
  worker that runs the checks and lands.

So a daemon goes on looking at the repository each minute until it ends.
With `[clones] refresh` on, which fetches every clone under the root, it
also takes the new work that another host submits there. Design 7 rests
on the scheduler ending after a queue empties, which it does not.

No test covers this. `a_scan_lists_what_the_drives_register_now` and
`a_read_takes_up_what_the_drives_register_now` prove only that the
repository leaves the list.

## The other requirements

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
did not run it: the only evidence that it passes is task 3.4, marked done
by the apply stage.

## Also seen

The host-daemon delta carries over from the main spec three tests by
names and files that are not in the tree: `an_idle_daemon_keeps_running`
and `a_daemon_lands_a_submission_with_no_other_host_process` in
`tests/host_process.rs`, and `a_daemon_lands_what_another_host_submits`
in `tests/peers.rs`. They were stale before this change, and are not why
it goes back.
