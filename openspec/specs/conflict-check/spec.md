# conflict-check Specification

## Purpose
Lets a host tell each worktree with work, before it submits, that its
head no longer merges with the branch it checks against, where the
host's settings turn the early check for conflicts on
(`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
item 5).

## Requirements

### Requirement: The early check is on unless the host turns it off

`[conflicts] early_check` SHALL turn the early check on where unset or
`true`, and off where `false`. `[conflicts] early_check_interval` SHALL
give its interval, a duration of one minute or more, 5 minutes where
unset; a shorter one, or no duration, SHALL be refused naming the key.
Where `early_check` is `false`, sluice host SHALL check no worktree and
fetch nothing for it, and a conflict SHALL show at the submit's fetch
(`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`).

#### Scenario: The early check left unset

- **WHEN** the host's settings hold no `[conflicts]` table, sluice holds
  worktree `A`, whose head has a commit `main` lacks, held by
  `sluice exec main`, and sluice host runs for a minute on a paused
  clock with no act
- **THEN** `A` has a `base_check`, and `main`'s remote was asked once
  (`the_early_check_is_on_where_unset` in
  `crates/sluice/src/instance.rs`;
  `the_early_check_left_unset_checks_each_worktree_with_work` in
  `crates/sluice/src/host_process/conflicts.rs`)

#### Scenario: The early check turned off

- **WHEN** the host's settings hold `[conflicts] early_check = false`,
  sluice holds a worktree whose head has a commit `main` lacks, and
  sluice host runs for an hour on a paused clock with no act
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
holds that branch. A worktree whose head the branch holds, whose folder
is gone, or whose head is the head of a branch that follows a base,
SHALL not be checked.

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
only whether it merges and, where it does not, the files contested and
the branch's commits that contest them. It SHALL write no ref, no
commit and no record of any branch, submit nothing and run nothing in
the worktree.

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
`base_check`, `{at, branch, onto, head, merges, paths?, commits?,
more_commits?}`, `onto` the branch's revision it merged onto, `paths`
the files contested and `commits` the commits that contest them.
`sluice status` SHALL say on the worktree's line that it no longer
merges with the branch at `onto`'s short form, naming the files and the
commits' short forms.

#### Scenario: The overview and status agree

- **WHEN** worktree `A`'s last check found it no longer merges with
  `main`
- **THEN** its entry in `sluice overview --json`'s `sessions[]` and in
  `sluice status --json`'s `worktrees[]` carry the same `base_check`,
  and `last_result`, `last_run`, `ports` and `removed` as before
  (`the_listings_carry_the_base_check` in `crates/sluice/src/lib.rs`)

#### Scenario: The text line

- **WHEN** worktree `A`'s last check found it no longer merges with
  `main` at `abc1234`, contesting `src/lib.rs`, by the commit
  `def5678`
- **THEN** `sluice status` shows on `A`'s line that it no longer merges
  with `main` at `abc1234`, naming `src/lib.rs` and `def5678`
  (`a_worktree_line_says_it_no_longer_merges` in
  `crates/sluice/src/lib.rs`)

#### Scenario: More commits than the finding lists

- **WHEN** worktree `A`'s last check lists 10 commits and gives
  `more_commits` 2
- **THEN** `sluice status` names the 10 commits' short forms on `A`'s
  line, and says that 2 more contest the files
  (`a_worktree_line_counts_the_commits_it_does_not_name` in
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

### Requirement: The finding names the branch's commits that contest the files

Where the head does not merge, the finding SHALL name in `commits` each
commit of the branch's revision that the head lacks and that changes a
contested file, newest first, each as `{revision, subject}`. It SHALL
name 10 at most, and give the count of the rest as `more_commits` where
there are more. A finding that merges SHALL name no commit. The check
SHALL read the commits when it merges, so no read of the listings walks
the history.

#### Scenario: Two commits of main contest a file

- **WHEN** worktree `A` changed line 1 of `src/lib.rs`, and `main` as
  fetched holds three commits `A` lacks: two that changed that line and
  one that changed only `README.md`
- **THEN** `A`'s `base_check` has `commits` holding the two that changed
  `src/lib.rs`, newest first, each with its revision and subject, and
  no `more_commits`
  (`a_finding_names_the_commits_that_contest_its_files` in
  `crates/sluice/src/host_process/conflicts.rs`)

#### Scenario: Twelve commits contest a file

- **WHEN** worktree `A` changed line 1 of `src/lib.rs`, and `main` as
  fetched holds twelve commits `A` lacks that each changed that line
- **THEN** `A`'s `base_check` has `commits` holding the newest ten, and
  `more_commits` 2
  (`a_finding_names_ten_commits_and_counts_the_rest` in
  `crates/sluice/src/host_process/conflicts.rs`)

#### Scenario: A finding that merges

- **WHEN** worktree `A` changed only `other`, and `main` as fetched
  changed `src/lib.rs`
- **THEN** `A`'s `base_check` has `merges` true, and no `paths`,
  `commits` or `more_commits`
  (`only_a_worktree_with_work_is_checked` in
  `crates/sluice/src/host_process/conflicts.rs`)

### Requirement: sluice host's socket gives each place's finding

Each held worktree's `base_check` SHALL be in `sessions[]` of the
overview that sluice host's socket sends a subscription to the
repository, and of its answer to the socket's `overview` ask, as
`sluice overview --json` gives it. A finding that changes SHALL send
each subscription that follows the repository a new overview. A check
that finds what the last found SHALL send none.

#### Scenario: A subscription is sent a new finding

- **WHEN** a client subscribes on sluice host's socket to a folder of
  the repository, and a check finds that worktree `A` no longer merges
  with `main`, contesting `src/lib.rs`
- **THEN** the client is sent an overview whose `sessions[]` entry for
  `A` carries that `base_check`, with its `paths` and `commits`, and the
  next interval's check, which finds the same, sends it no overview
  (`a_subscription_is_sent_each_places_new_finding` in
  `crates/sluice/tests/end_to_end/resident.rs`)

### Requirement: The check passes over a worktree at a following branch's head

The check SHALL pass over a held worktree whose head is the revision, as
the host's copy holds it, of a branch that follows a base: one whose
`sluice status <branch> --json` gives `follows`. sluice's take into that
branch checks it. The worktree SHALL get no finding, a kept one SHALL go
at the next interval, and no remote SHALL be asked for it
(`sluice-takes-each-landing-into-each-branch-that-follows-its-base@19c074ecf19a`).

#### Scenario: A bolt's base place

- **WHEN** the early check is on, `bolt/x` follows `main` and holds a
  landing `main` lacks, worktree `B`, whose head is `bolt/x`'s revision,
  is held by `sluice exec main` and has a `base_check` from before, and
  no other worktree with work is held
- **THEN** after one interval `B` has no `base_check`, and `main`'s
  remote is asked nothing
  (`a_worktree_at_a_following_branchs_head_is_passed_over` in
  `crates/sluice/src/host_process/conflicts.rs`)

#### Scenario: Work past the following branch's head

- **WHEN** worktree `B`, held by `sluice exec main`, commits on top of
  `bolt/x`'s revision, and `bolt/x` follows `main`
- **THEN** after the next interval `B` has a `base_check` against `main`
  (`a_worktree_past_a_following_branchs_head_is_checked` in
  `crates/sluice/src/host_process/conflicts.rs`)

#### Scenario: A branch that follows no base

- **WHEN** the policy at `bolt/x`'s revision gives `[branches."bolt/*"]`
  `follow_base = false`, and worktree `B`, whose head is `bolt/x`'s
  revision, is held by `sluice exec main`
- **THEN** after one interval `B` has a `base_check` against `main`
  (`a_worktree_at_a_branch_that_follows_no_base_is_checked` in
  `crates/sluice/src/host_process/conflicts.rs`)
