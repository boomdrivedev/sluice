# Verify

The verify stage checked `change/sluices-early-check-is-on-and-gives-each-places-conflicts`
at `ec3bbd1c4` against its base,
`bolt/sluice-takes-each-landing-into-following-branches`, on 2026-12-14.

## The checks

`sluice exec bolt/sluice-takes-each-landing-into-following-branches`,
with no command, ran the checks for what the head touched since
`f698f84` on the base. Each of the 7 tasks passed, and sluice recorded
the 7 results under their keys for `ec3bbd1`:

| task | outcome |
|---|---|
| `nix:lint` | passed |
| `nix:typecheck` | passed |
| `root:fence` | passed, 8 of 8 cases |
| `root:format` | passed |
| `root:lint` | passed |
| `core:count` | passed, 12 of 12 tests |
| `cli:count` | passed, 31 of 31 tests, with `the_early_check_left_unset_checks_each_worktree_with_work` and `a_worktree_at_a_following_branchs_head_is_passed_over` among them |

## OpenSpec

- `openspec instructions apply --change sluices-early-check-is-on-and-gives-each-places-conflicts --json`
  gives the state `all_done`: 24 tasks, 24 complete, 0 remaining.
- `openspec validate sluices-early-check-is-on-and-gives-each-places-conflicts --strict`
  gives "Change 'sluices-early-check-is-on-and-gives-each-places-conflicts' is valid".

## The requirements against the work

Each test that the delta specs name stands under that name: in
`crates/sluice/src/instance.rs`, `crates/sluice/src/host_process/conflicts.rs`,
`crates/sluice/src/host_process/clones.rs`, `crates/sluice/src/lib.rs`,
`crates/sluice/tests/end_to_end/resident.rs` and `nix/tests/file.nix`.

**conflict-check**

- *The early check is on unless the host turns it off.* `switched` takes
  the switch's default: `true` for `[conflicts] early_check` and `false`
  for `[clones] refresh`. `Instance::early_check` is `None` only where the
  file holds `early_check = false`. The interval stays 5 minutes where
  unset and is refused under `1m` whatever the switch is.
  `the_early_check_is_on_where_unset`, `an_interval_under_a_minute_is_refused`,
  `with_the_early_check_off_no_worktree_is_checked` (settings read from
  text) and `the_early_check_left_unset_checks_each_worktree_with_work`
  cover the three scenarios.
- *The check checks each worktree with work against its branch.*
  `with_work` gives no work for a gone worktree, a head that the branch
  holds, or a head that is the revision of a branch that follows a base.
- *The check merges the head onto the branch as fetched and changes
  nothing else.* It is unchanged apart from the commits it keeps.
- *The listings tell each worktree its check.* `base_check_text` writes
  `, by <short forms>` and `and <n> more`.
  `a_worktree_line_says_it_no_longer_merges`,
  `a_worktree_line_counts_the_commits_it_does_not_name` and
  `the_listings_carry_the_base_check` (with `commits` in both listings)
  cover it.
- *The finding names the branch's commits that contest the files.*
  `BaseCheck` gains `commits` and `more_commits`, each left out of JSON
  where it is empty or 0 and read as empty from an older finding. The
  check calls `Branch::contesting` with `BASE_CHECK_COMMITS` (10) only
  where the head does not merge. Where `onto`, `head` and `paths` match
  the last finding, it keeps the last finding's commits and walks
  nothing. The comparison that keeps `at` takes in the whole finding, the
  commits included. No read of the listings walks the history.
  `a_finding_names_the_commits_that_contest_its_files`,
  `a_finding_names_ten_commits_and_counts_the_rest` and
  `only_a_worktree_with_work_is_checked` cover the scenarios.
- *sluice host's socket gives each place's finding.*
  `a_subscription_is_sent_each_places_new_finding` follows the
  repository's folder on the real socket. It reads `A`'s `base_check`,
  with `paths` and `main`'s commit in `commits`, and gets no document
  for the next check, which finds the same.
- *The check passes over a worktree at a following branch's head.*
  `following_heads` reads, once per repository's check and only where a
  place has work, the held revision of each branch that
  `Sluice::follows` gives a base. It asks no remote. A branch whose
  records or policy cannot be read is left out, so a place at its head
  is checked.
  `a_worktree_at_a_following_branchs_head_is_passed_over`,
  `a_worktree_past_a_following_branchs_head_is_checked` and
  `a_worktree_at_a_branch_that_follows_no_base_is_checked` cover the
  three scenarios.

**reader-tick**

- *No timer but the refresh of the copies and the early check asks a
  remote*, *The early check asks each branch it checks against once in
  each interval* (with "A worktree at a following branch's head alone")
  and *The count takes the refresh of the copies and the early check*.
  `cli:count`'s filter in `crates/sluice/moon.yml` names the 7 tests the
  spec lists, and the gate's `cli:count` passed with each of them.

**host-settings-module**

- *Each clones and conflicts option says its default.* The description
  of `settings.conflicts.early_check` in `nix/modules/options.nix` holds
  `true` and `false`. "The clones and conflicts options say their
  defaults" in `nix/tests/file.nix` asserts both.

**Beyond the specs**

- `LocalRefs::contesting` runs
  `git --literal-pathspecs log --format=%H%x00%s <onto> ^<head> -- <paths>`.
  Each wrapping seam (`branches.rs`, `pushed_refs.rs`, `github/pulls.rs`)
  passes the call on, and the submit's stand-in in
  `sluice-core/src/ops.rs` is unreachable. The fakes walk their own
  commits and pass over a merge that only brought a change in.
- `contesting_names_the_commits_that_change_the_paths` answers the child
  `git log` from a script over a real scratch repository. The existing
  `a_merge_check_gives_the_paths_and_writes_no_commit` tests `merges` in
  the same way. The end-to-end test runs the real call.
- The site's `configuration.md` and `commands.md` give the check's
  default, the pass-over (linked to the take's section), the commits and
  the socket's new document.
- `git grep -n 8b34f363a28c -- crates/sluice/src/instance.rs crates/sluice/src/host_process/conflicts.rs`
  prints nothing.
- Boom: `the-early-checks-finding-names-ten-of-the-branchs-commits-that-contest-it`
  stands proposed at `a9ddb8b1e662`. `a-host-fetches-only-for-an-act-even-under-load`
  has a new version proposed at `63287dfe65c7`, which amends
  `1c42c694370e` and names the early check's calls, while
  `19964faff924` stays accepted. Each waits on a person's acceptance.

## Verdict

The checks pass and the work meets each requirement and scenario of the
change's specs. The change is archived with
`openspec archive sluices-early-check-is-on-and-gives-each-places-conflicts --yes`.
