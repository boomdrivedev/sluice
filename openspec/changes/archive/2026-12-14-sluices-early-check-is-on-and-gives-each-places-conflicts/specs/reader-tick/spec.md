## MODIFIED Requirements

### Requirement: No timer but the refresh of the copies and the early check asks a remote

The refresh of the copies, where the host's settings turn it on, and
the early check for conflicts, unless the host's settings turn it off,
SHALL each ask a remote on its timer, as copy-refresh and conflict-check
say, and no other timer SHALL ask one
(`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`,
item 5).

#### Scenario: The two timers left unset

- **WHEN** the host's settings leave the refresh of the copies and the
  early check unset, sluice holds no worktree with work, and sluice host
  runs for an hour on a paused clock with no act
- **THEN** no remote is asked
  (`with_the_refresh_off_no_clone_is_fetched` in
  `crates/sluice/src/host_process/clones.rs`;
  `the_early_check_asks_each_branch_once_an_interval`, its third
  repository, in `crates/sluice/src/host_process/conflicts.rs`)

#### Scenario: The two timers turned off

- **WHEN** the host's settings leave the refresh of the copies unset and
  hold `[conflicts] early_check = false`, and sluice host runs for an
  hour on a paused clock with no act
- **THEN** no remote is asked
  (`with_the_refresh_off_no_clone_is_fetched` in
  `crates/sluice/src/host_process/clones.rs`;
  `with_the_early_check_off_no_worktree_is_checked` in
  `crates/sluice/src/host_process/conflicts.rs`)

### Requirement: The early check asks each branch it checks against once in each interval

While the early check for conflicts is on, sluice host SHALL ask the
remote of each branch that a worktree with work is checked against one
time in each interval, and not where an act's answered fetch of it began
within the interval. A branch in this host's own refs SHALL need no ask.
It SHALL ask nothing for a repository with no such worktree
(`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`,
item 5).

#### Scenario: Two worktrees against one branch for an hour

- **WHEN** the early check is on with an interval of 5 minutes, two
  worktrees with work are held against `main` on `origin`, a third
  repository holds no worktree with work, and sluice host runs for an
  hour on a paused clock with no act
- **THEN** `origin` is asked 12 times, and the third repository's
  remote is asked nothing
  (`the_early_check_asks_each_branch_once_an_interval` in
  `crates/sluice/src/host_process/conflicts.rs`)

#### Scenario: A worktree at a following branch's head alone

- **WHEN** the early check is on, and the only worktree with work held
  against `main` is at the head of `bolt/x`, which follows `main`
- **THEN** `main`'s remote is asked nothing
  (`a_worktree_at_a_following_branchs_head_is_passed_over` in
  `crates/sluice/src/host_process/conflicts.rs`)

### Requirement: The count takes the refresh of the copies and the early check

The count of the calls to a remote under load, `cli:count`, SHALL run
the tests that this spec names for the refresh of the copies and the
early check for conflicts, each on a paused clock, beside the tests it
runs already
(`a-host-fetches-only-for-an-act-even-under-load@19964faff924`).

#### Scenario: The count's filter

- **WHEN** `cli:count` runs
- **THEN** it runs
  `the_refresh_asks_each_clone_once_an_interval_spread_across_it`,
  `the_refresh_passes_over_a_clone_an_act_fetched_within_the_interval`,
  `with_the_refresh_off_no_clone_is_fetched`,
  `the_early_check_asks_each_branch_once_an_interval`,
  `with_the_early_check_off_no_worktree_is_checked`,
  `the_early_check_left_unset_checks_each_worktree_with_work` and
  `a_worktree_at_a_following_branchs_head_is_passed_over`, and each
  passes
  (`cli:count` in `crates/sluice/moon.yml`)
