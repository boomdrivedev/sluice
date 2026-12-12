## ADDED Requirements

### Requirement: The refresh asks each clone once in each interval, spread across it

Where the host's settings turn on the refresh of the copies, sluice host
SHALL ask each clone under the root one time in each interval, and SHALL
spread the asks across the interval, so they do not start together. A
clone whose last answered fetch an act made within the interval SHALL
not be asked by the refresh in that interval
(`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
item 5).

#### Scenario: Four clones in an hour

- **WHEN** the refresh is on with an interval of 4 minutes, the root
  holds four clones, and sluice host runs for an hour on a paused clock
  with no act
- **THEN** each clone's remote is asked 15 times, and no two asks start
  within a minute of each other
  (`the_refresh_asks_each_clone_once_an_interval_spread_across_it` in
  `crates/sluice/src/host_process/refresh.rs`)

#### Scenario: A clone an act just fetched

- **WHEN** the refresh is on with an interval of 5 minutes, and a submit
  fetches a clone's remote one minute before the refresh would ask it
- **THEN** the refresh does not ask that clone in that interval, and
  asks it in the next
  (`the_refresh_passes_over_a_clone_an_act_fetched_within_the_interval`
  in `crates/sluice/src/host_process/refresh.rs`)

### Requirement: The early check asks each branch it checks against once in each interval

Where the host's settings turn on the early check for conflicts, sluice
host SHALL ask the remote of each branch that a worktree with work is
checked against one time in each interval, and not where an act's
answered fetch of it began within the interval. A branch in this host's own
refs SHALL need no ask. It SHALL ask nothing for a repository with no
such worktree
(`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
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

### Requirement: The count takes the refresh and the early check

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
  `the_early_check_asks_each_branch_once_an_interval` and
  `with_the_early_check_off_no_worktree_is_checked`, and each passes
