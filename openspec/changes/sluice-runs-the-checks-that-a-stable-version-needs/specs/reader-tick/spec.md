# Spec Delta

## MODIFIED Requirements

### Requirement: No timer but the refresh of the copies and the early check asks a remote

The refresh of the copies, where the host's settings turn it on, and
the early check for conflicts, unless the host's settings turn it off,
SHALL each ask a remote on its timer, as copy-refresh and conflict-check
say, and no other timer SHALL ask one
(`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`,
item 5). The night's test of a version SHALL itself ask none.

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

#### Scenario: A night with nothing new to test

- **WHEN** both timers are off, the version at the head of `beta` was
  tested already, and sluice host passes 02:00 on a paused clock with no act
- **THEN** no remote is asked, and no run is opened
