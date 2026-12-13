# conflict-check Specification

## Purpose
Lets a host tell each worktree with work, before it submits, that its
head no longer merges with the branch it checks against, where the
host's settings turn the early check for conflicts on
(`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
item 5).

## Requirements

### Requirement: The early check is off unless the host turns it on

`[conflicts] early_check = true` SHALL turn on the early check for
conflicts, and `[conflicts] early_check_interval` SHALL give its
interval, a duration of one minute or more, 5 minutes where unset; a
shorter one, or no duration, SHALL be refused naming the key. Where
`early_check` is unset or false, sluice host SHALL check no worktree and
fetch nothing for it, and a conflict SHALL show at the submit's fetch.

#### Scenario: The early check left unset

- **WHEN** sluice holds a worktree whose head has a commit `main` lacks,
  and sluice host runs for an hour on a paused clock with no act
- **THEN** `main`'s remote is asked nothing, and the worktree has no
  `base_check`
  (`with_the_early_check_off_no_worktree_is_checked` in
  `crates/sluice/src/host_process/conflicts.rs`)

#### Scenario: An interval of thirty seconds

- **WHEN** the host's settings hold
  `[conflicts] early_check_interval = "30s"`
- **THEN** sluice refuses the settings, naming
  `[conflicts] early_check_interval` and `1m`
  (`an_interval_under_a_minute_is_refused` in
  `crates/sluice/src/instance.rs`)

### Requirement: The early check checks each worktree with work against its branch

With the early check on, at each interval sluice host SHALL check each
worktree it holds that exists and whose head has a commit missing from
the branch its last `sluice exec <branch>` named, as the host's copy
holds that branch. A worktree whose head the branch holds, or whose
folder is gone, SHALL not be checked.

#### Scenario: Work and no work

- **WHEN** the early check is on, sluice holds worktree `A`, whose head
  has a commit `main` lacks, and worktree `B`, whose head `main` holds,
  each held by `sluice exec main`
- **THEN** after one interval `A` has a `base_check` and `B` has none
  (`only_a_worktree_with_work_is_checked` in
  `crates/sluice/src/host_process/conflicts.rs`)

### Requirement: The check merges the head onto the branch as fetched and changes nothing else

The check SHALL merge the worktree's head onto the branch's revision
after the interval's fetch, as sluice forms a combination, and keep
only whether it merges and, where it does not, the files contested. It
SHALL write no ref, no commit and no record of any branch, submit
nothing and run nothing in the worktree.

#### Scenario: A head that no longer merges

- **WHEN** the early check is on, worktree `A` was cut from `main` and
  changed line 1 of `src/lib.rs`, and `main` as fetched changed the same
  line
- **THEN** `A`'s `base_check` has `merges` false and `paths` holding
  `src/lib.rs`, and the repository's refs, `main`'s records and `A`'s
  files are as they were
  (`a_head_that_no_longer_merges_is_told_and_nothing_else_changes` in
  `crates/sluice/src/host_process/conflicts.rs`)

### Requirement: The listings tell each worktree its check

`sluice status --json`'s `worktrees[]` and `sluice overview --json`'s
`sessions[]` SHALL give each held worktree its last check as
`base_check`, `{at, branch, onto, head, merges, paths?}`, `onto` the
branch's revision it merged onto and `paths` the files contested where
it does not merge. `sluice status` SHALL say on the worktree's line that
it no longer merges with the branch at `onto`'s short form, naming the
files.

#### Scenario: The overview and status agree

- **WHEN** worktree `A`'s last check found it no longer merges with
  `main`
- **THEN** its entry in `sluice overview --json`'s `sessions[]` and in
  `sluice status --json`'s `worktrees[]` carry the same `base_check`,
  and `last_result`, `last_run`, `ports` and `removed` as before
  (`the_listings_carry_the_base_check` in `crates/sluice/src/lib.rs`)

#### Scenario: The text line

- **WHEN** worktree `A`'s last check found it no longer merges with
  `main` at `abc1234`, contesting `src/lib.rs`
- **THEN** `sluice status` shows on `A`'s line that it no longer merges
  with `main` at `abc1234`, naming `src/lib.rs`
  (`a_worktree_line_says_it_no_longer_merges` in
  `crates/sluice/src/lib.rs`)

#### Scenario: The watch prints a new check

- **WHEN** `sluice overview --json --watch` runs and a check finds that
  worktree `A` no longer merges with `main`
- **THEN** the watch prints the document again, with `A`'s new
  `base_check`
  (`a_new_base_check_wakes_the_watch` in
  `crates/sluice/src/host_process/conflicts.rs`)

### Requirement: A later check replaces the last, and a release removes it

Each check of a worktree SHALL replace its last `base_check`; a check
that finds what the last found SHALL keep the last as it was, its `at`
with it. A worktree that no longer has work, or whose folder is gone,
SHALL lose its `base_check` at the next interval, and its release SHALL
remove it.

#### Scenario: The branch taken in

- **WHEN** worktree `A`'s `base_check` says it no longer merges with
  `main`, and `A` merges `main` and resolves `src/lib.rs`
- **THEN** after the next interval `A`'s `base_check` has `merges` true
  (`a_check_that_merges_again_replaces_the_conflict` in
  `crates/sluice/src/host_process/conflicts.rs`)

#### Scenario: The worktree released

- **WHEN** worktree `A` has a `base_check` and `sluice release` releases
  it
- **THEN** `sluice status --json` no longer lists `A`
  (`a_places_base_check_is_kept_until_its_release` in
  `crates/sluice/src/profiles/places.rs`)

### Requirement: The check decides nothing

No round, gate, submission, replay or forecast SHALL read a worktree's
`base_check`. A submit SHALL find a conflict at its own fetch whatever
the check said.

#### Scenario: A check that merged, then a submit that conflicts

- **WHEN** worktree `A`'s `base_check` has `merges` true, then `main`
  takes a change to the same line before the next interval, and `A` is
  submitted to `main`
- **THEN** the submission is found in conflict at its forming, as it
  would be with no check
  (`the_check_decides_no_submission` in
  `crates/sluice/src/host_process/conflicts.rs`)
