# Verify

The change `sluice-host-refreshes-the-copies-and-checks-for-conflicts-where-the-host-turns-it-on`,
on `change/sluice-host-refreshes-the-copies-and-checks-for-conflicts-where-the-host-turns-it-on`
at `7b3b4a46e`, cut from `bolt/sluice-host-answers-heads-and-refreshes-on-request`
at `dcf902d41`. Verified 2026-12-12.

The work does not hold yet. The checks pass, every task is done, the
change is valid, and every requirement and scenario is met on the branch
as cut. But the branch no longer merges with its base: the bolt is now
at `087a1e50e`, and three files conflict. The change is not archived.

## The base moved, and the branch conflicts with it

Since the cut, the bolt took in #44,
`change/sluice-host-answers-the-head-of-a-branch-as-the-remote-holds-it-now`
(`087a1e50e`): `sluice refresh`, which asks sluice host to fetch on
request (`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
items 2 and 7). `sluice exec` said so first:

```
would conflict: crates/sluice/moon.yml, crates/sluice/src/host_process/refresh.rs, crates/sluice/src/profiles/mod.rs with bolt/sluice-host-answers-heads-and-refreshes-on-request
```

`git merge-tree --write-tree HEAD bolt/sluice-host-answers-heads-and-refreshes-on-request`
gives the same three:

- `crates/sluice/src/host_process/refresh.rs`, add/add. The bolt's file
  is sluice host's answer to `sluice refresh` (items 2 and 7). This
  branch's file is the scheduled refresh of the clones (item 5). Both
  ask each remote through its one fetcher, so the two are one thing done
  twice under one name. The family's rule is one owner that the other
  calls.
- `crates/sluice/moon.yml`, `cli:count`'s filter. The bolt added
  `refreshes_within_a_floor_make_one_fetch`. This branch added the five
  tests of the refresh and the early check.
- `crates/sluice/src/profiles/mod.rs`.

The bolt also changed `openspec/specs/reader-tick/spec.md`: "a refresh"
now heads the acts that ask a remote. It added the capability
`remote-refresh`. This change's reader-tick delta adds its two
requirements beside that text. It still applies, but the merge must
show that the scheduled refresh and the early check agree with the
bolt's list of the acts that ask a remote.

## The checks

`sluice exec bolt/sluice-host-answers-heads-and-refreshes-on-request`
ran once on `7b3b4a4` and passed. It ran the gate `#check-static` for
the projects that the branch affects since `dcf902d`, against the bolt
at `087a1e5`:

- `cli:count` passed, 12 tests of 12. This includes
  `the_refresh_asks_each_clone_once_an_interval_spread_across_it`,
  `the_refresh_passes_over_a_clone_an_act_fetched_within_the_interval`,
  `with_the_refresh_off_no_clone_is_fetched`,
  `the_early_check_asks_each_branch_once_an_interval` and
  `with_the_early_check_off_no_worktree_is_checked`. A replay had no
  result recorded, so sluice ran it again, and it passed again.
- `root:format` passed, with 566 files and none changed.
- `root:lint` passed.
- `nix:lint` passed.
- `nix:typecheck` passed: "every case holds".

sluice recorded 5 results under their keys for `7b3b4a4`. These results
are for the branch alone. They are not for the branch merged onto the
bolt as it is now.

## OpenSpec

- `openspec instructions apply --change sluice-host-refreshes-the-copies-and-checks-for-conflicts-where-the-host-turns-it-on --json`
  gives `all_done`: tasks 1.1 to 4.1 are done, 30 of 30.
- `openspec validate sluice-host-refreshes-the-copies-and-checks-for-conflicts-where-the-host-turns-it-on --strict`
  says the change is valid.
- Each test that the delta specs name is in the file that they name.
- The rule of task 1.4,
  `the-refresh-and-the-early-checks-intervals-are-a-minute-at-least`,
  stands in Boom as accepted at `4a31ca7598d5`.

## Requirements

All of these are met on the branch as cut.

- copy-refresh, "The host's settings name the clone root":
  `the_clone_root_is_read_at_the_home` and
  `a_clone_root_that_is_no_absolute_path_is_refused`. `clone_root` in
  `instance.rs` reads `~` and `~/…` at the home, and an absolute path as
  written. It refuses every other value, naming `[clones] root` and the
  forms it takes.
- copy-refresh, "A clone is a bare repository under the root":
  `the_clones_under_the_root_are_its_bare_repositories`. `clones()`
  reads the root and writes nothing.
- copy-refresh, "The refresh of the copies is off unless the host turns
  it on": `with_the_refresh_off_no_clone_is_fetched` and
  `a_refresh_with_no_root_is_refused`.
- copy-refresh, "An interval is a minute or more", and conflict-check's
  "An interval of thirty seconds": `an_interval_under_a_minute_is_refused`.
  `switched` refuses an interval under `LEAST_INTERVAL`, and a value
  that is no duration, naming the key and `1m`.
- copy-refresh, "A refresh fetches as an act's ask does":
  `a_refused_refresh_holds_back_the_clone_as_an_act_does` and
  `a_refresh_moves_the_age_of_the_copy`. Each ask is
  `PushedRefs::open_as` and then `ask`, through the repository's one
  fetcher.
- copy-refresh, "A change of the refresh is taken up between passes":
  `the_refresh_turned_on_is_taken_up`. The `Settings::changes` watch
  wakes the timer, and a change starts the next interval.
- host-settings-module, "The settings are the host's own file under its
  own names" and "Each clones and conflicts option says its default":
  "Every key" and "The clones and conflicts options say their defaults"
  in `nix/tests/file.nix`. `nix/modules/options.nix` declares both
  tables, with each key unset. "sluice reads the module's file as
  written": `the_modules_file_is_read_as_written`.
- reader-tick, "The refresh asks each clone once in each interval,
  spread across it": `the_refresh_asks_each_clone_once_an_interval_spread_across_it`
  and `the_refresh_passes_over_a_clone_an_act_fetched_within_the_interval`.
  Clone `k` is asked at `start + I·k/n`.
- reader-tick, "The early check asks each branch it checks against once
  in each interval": `the_early_check_asks_each_branch_once_an_interval`.
  There is no ask for a branch in the host's own refs, nor for a
  repository with no worktree with work.
- reader-tick, "The count takes the refresh and the early check":
  `cli:count`'s filter in `crates/sluice/moon.yml` names the five tests,
  and the gate ran them.
- conflict-check, "The early check is off unless the host turns it on":
  `with_the_early_check_off_no_worktree_is_checked`.
- conflict-check, "The early check checks each worktree with work
  against its branch": `only_a_worktree_with_work_is_checked`.
  `with_work` passes over a gone place and a head that its branch holds.
- conflict-check, "The check merges the head onto the branch as fetched
  and changes nothing else":
  `a_head_that_no_longer_merges_is_told_and_nothing_else_changes` and
  `a_merge_check_gives_the_paths_and_writes_no_commit`. `Branch::merges`
  runs the `git merge-tree --write-tree` call that `form` runs, and
  writes no commit and no ref.
- conflict-check, "The listings tell each worktree its check":
  `the_listings_carry_the_base_check`, `a_worktree_line_says_it_no_longer_merges`
  and `a_new_base_check_wakes_the_watch`. `sluice status --json` and the
  overview both build their lists from `sessions_json`, which uses
  `worktree_json`.
- conflict-check, "A later check replaces the last, and a release
  removes it": `a_check_that_merges_again_replaces_the_conflict` and
  `a_places_base_check_is_kept_until_its_release`. A finding the same
  as the last keeps its `at`.
- conflict-check, "The check decides nothing":
  `the_check_decides_no_submission`. Outside `conflicts.rs`, only
  `write_worktrees` and `worktree_json` in `crates/sluice/src/lib.rs`,
  the store and the fakes read `base_check`.

The site's `reference/configuration.md` gives `[clones]` and
`[conflicts]`, and `reference/commands.md` gives `base_check`. Tasks 2.9,
3.13 and 3.14 ask for these. The gate's five tasks did not include
Vale on the site, and this stage ran no other check.

## What is owed

The apply stage must merge the bolt at `087a1e50e` into the branch and
resolve the three conflicts. The two refreshes in
`host_process/refresh.rs` must become one owner that the other calls, or
two parts with distinct names. Then `cli:count` must keep the tests of
both sides, and the reader-tick delta must agree with the bolt's spec.
After that, the gate must run again on the merged head.
