# Verify

The change `sluice-host-refreshes-the-copies-and-checks-for-conflicts-where-the-host-turns-it-on`,
on `change/sluice-host-refreshes-the-copies-and-checks-for-conflicts-where-the-host-turns-it-on`
at `4aba521f3`, cut from `bolt/sluice-host-answers-heads-and-refreshes-on-request`
and holding it at `087a1e50e`, its head. Verified 2026-12-12.

The work holds. The checks pass, every task is done, the change is
valid, and every requirement and scenario of its specs is met. The
branch merges onto the bolt with no conflict
(`git merge-tree --write-tree HEAD bolt/sluice-host-answers-heads-and-refreshes-on-request`).

## The checks

`sluice exec bolt/sluice-host-answers-heads-and-refreshes-on-request`
ran once on `4aba521` and passed, exit 0. It ran the gate
`#check-static` for the projects the branch affects since `087a1e5` on
the bolt:

- `cli:count` passed, 13 tests of 13. These include the bolt's
  `refreshes_within_a_floor_make_one_fetch` and this change's
  `the_refresh_asks_each_clone_once_an_interval_spread_across_it`,
  `the_refresh_passes_over_a_clone_an_act_fetched_within_the_interval`,
  `with_the_refresh_off_no_clone_is_fetched`,
  `the_early_check_asks_each_branch_once_an_interval` and
  `with_the_early_check_off_no_worktree_is_checked`. A replay had no
  result recorded, so sluice ran it again, and it passed again.
- `root:format` passed, with 569 files and none changed.
- `root:lint` passed.
- `nix:lint` passed, from its cache.
- `nix:typecheck` passed: "every case holds".

sluice said "passed: 5 tasks (1 replayed)" and recorded 4 results under
their keys for `4aba521`.

## OpenSpec

- `openspec instructions apply --change sluice-host-refreshes-the-copies-and-checks-for-conflicts-where-the-host-turns-it-on --json`
  gives `all_done`: 33 tasks of 33 done, 1.1 to 4.2.
- `openspec validate sluice-host-refreshes-the-copies-and-checks-for-conflicts-where-the-host-turns-it-on --strict`
  says the change is valid.
- Each test that the delta specs name is a function in the file that
  they name.
- The rule of task 1.4,
  `the-refresh-and-the-early-checks-intervals-are-a-minute-at-least`,
  stands in Boom as accepted at `4a31ca7598d5`.

## The refresh of the copies and `sluice refresh`

The bolt's `sluice refresh` and this change's refresh of the copies are
two parts, each with its own name (design D3, tasks 2.10 and 2.11):

- `crates/sluice/src/host_process/refresh.rs` and
  `crates/sluice/src/profiles/mod.rs` are as the bolt holds them. The
  first answers `sluice refresh`, an act.
- `crates/sluice/src/host_process/clones.rs` holds the timer of the
  refresh of the copies. It reaches each remote with
  `crate::profiles::forge_app` and `PushedRefs::open_as`, and asks
  through the one fetcher, as a round does. It has no identity helper
  of its own.
- `crates/sluice/src/host_process/conflicts.rs` takes its timer's parts
  from `clones`, and `host_process/mod.rs` starts both timers and
  answers `Request::Refresh` as the bolt does.
- `cli:count`'s filter in `crates/sluice/moon.yml` holds the bolt's
  `refreshes_within_a_floor_make_one_fetch` and this change's five
  tests. Its comment names the refreshes among the acts, and the asks of
  the refresh of the copies and the early check.

## Requirements

All of these are met on `4aba521`.

- copy-refresh, "The host's settings name the clone root":
  `the_clone_root_is_read_at_the_home` and
  `a_clone_root_that_is_no_absolute_path_is_refused`. `clone_root` in
  `instance.rs` reads `~` and `~/…` at the home, and an absolute path as
  written. It refuses every other value, naming `[clones] root` and the
  forms it takes.
- copy-refresh, "A clone is a bare repository under the root":
  `the_clones_under_the_root_are_its_bare_repositories` in
  `host_process/clones.rs`. The list reads the root and writes nothing.
- copy-refresh, "The refresh of the copies is off unless the host turns
  it on": `with_the_refresh_off_no_clone_is_fetched` and
  `a_refresh_with_no_root_is_refused`.
- copy-refresh, "An interval is a minute or more", and conflict-check's
  "An interval of thirty seconds": `an_interval_under_a_minute_is_refused`.
  An interval under `LEAST_INTERVAL`, or a value that is no duration, is
  refused, naming the key and `1m`.
- copy-refresh, "The refresh of the copies fetches as an act's ask
  does": `a_refused_refresh_holds_back_the_clone_as_an_act_does` and
  `a_refresh_moves_the_age_of_the_copy`. Each ask is `PushedRefs::open_as`
  and then `ask`, through the repository's one fetcher.
- copy-refresh, "A change of the refresh of the copies is taken up
  between passes": `the_refresh_turned_on_is_taken_up`.
- host-settings-module, "The settings are the host's own file under its
  own names" and "Each clones and conflicts option says its default":
  "Every key" and "The clones and conflicts options say their defaults"
  in `nix/tests/file.nix`. `nix/modules/options.nix` declares both
  tables, with each key unset. "sluice reads the module's file as
  written": `the_modules_file_is_read_as_written`.
- reader-tick, "sluice host asks a remote only for an act": the
  modified text keeps the bolt's acts, a refresh among them, and names
  the refresh of the copies and the early check as the only timers that
  ask a remote. `under_load_a_repository_asks_its_remote_only_for_an_act`
  passed in the count.
- reader-tick, "The refresh of the copies asks each clone once in each
  interval, spread across it":
  `the_refresh_asks_each_clone_once_an_interval_spread_across_it` and
  `the_refresh_passes_over_a_clone_an_act_fetched_within_the_interval`.
- reader-tick, "The early check asks each branch it checks against once
  in each interval": `the_early_check_asks_each_branch_once_an_interval`.
- reader-tick, "The count takes the refresh of the copies and the early
  check": `cli:count`'s filter names the five tests, and the gate ran
  them.
- conflict-check, "The early check is off unless the host turns it on":
  `with_the_early_check_off_no_worktree_is_checked`.
- conflict-check, "The early check checks each worktree with work
  against its branch": `only_a_worktree_with_work_is_checked`.
- conflict-check, "The check merges the head onto the branch as fetched
  and changes nothing else":
  `a_head_that_no_longer_merges_is_told_and_nothing_else_changes` and
  `a_merge_check_gives_the_paths_and_writes_no_commit`.
- conflict-check, "The listings tell each worktree its check":
  `the_listings_carry_the_base_check`, `a_worktree_line_says_it_no_longer_merges`
  and `a_new_base_check_wakes_the_watch`.
- conflict-check, "A later check replaces the last, and a release
  removes it": `a_check_that_merges_again_replaces_the_conflict` and
  `a_places_base_check_is_kept_until_its_release`.
- conflict-check, "The check decides nothing":
  `the_check_decides_no_submission`.

The site's `reference/configuration.md` gives `[clones]` and
`[conflicts]`, and `reference/commands.md` gives `base_check` beside the
bolt's `sluice refresh`. Tasks 2.9, 3.13 and 3.14 ask for these. The
gate's tasks do not include Vale on the site, and this stage ran no
other check.
