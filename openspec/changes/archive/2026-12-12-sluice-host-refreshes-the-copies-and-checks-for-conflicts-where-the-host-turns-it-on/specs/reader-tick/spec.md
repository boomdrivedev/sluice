## MODIFIED Requirements

### Requirement: sluice host asks a remote only for an act

sluice host SHALL ask a repository's remote only for an act: a submit,
a refresh, `sluice step`'s round, and a round that forms a combination,
lands or settles a landing, reads a verdict whose runs ended, waits on a
run another host or system holds, or lacks a head or a combination it
uses. No tick, backstop, wait, watch, look, forecast or read SHALL ask
it, and no timer but the refresh of the copies and the early check
(`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`).

#### Scenario: Ten minutes under load

- **WHEN** `main` is on a remote with one submission under test in a run
  this host holds and one queued behind it, a watch and a wait follow
  the repository, another branch's records cannot be read, and for ten
  minutes a file event comes every 100 milliseconds, and a read, a status
  and a forecast every second
- **THEN** the remote is asked nothing, and once the run ends, the round
  that lands asks it
  (`under_load_a_repository_asks_its_remote_only_for_an_act` in
  `crates/sluice/src/host_process/tasks.rs`)

## ADDED Requirements

### Requirement: The refresh of the copies asks each clone once in each interval, spread across it

Where the host's settings turn on the refresh of the copies, sluice host
SHALL ask each clone under the root one time in each interval, and SHALL
spread the asks across the interval, so they do not start together. A
clone whose last answered fetch an act made within the interval, a
refresh among the acts, SHALL not be asked by the refresh of the copies
in that interval
(`sluice-host-alone-fetches-and-only-when-an-act-asks@8b34f363a28c`,
item 5).

#### Scenario: Four clones in an hour

- **WHEN** the refresh of the copies is on with an interval of 4
  minutes, the root holds four clones, and sluice host runs for an hour
  on a paused clock with no act
- **THEN** each clone's remote is asked 15 times, and no two asks start
  within a minute of each other
  (`the_refresh_asks_each_clone_once_an_interval_spread_across_it` in
  `crates/sluice/src/host_process/clones.rs`)

#### Scenario: A clone an act just fetched

- **WHEN** the refresh of the copies is on with an interval of 5
  minutes, and an act fetches a clone's remote one minute before the
  refresh of the copies would ask it
- **THEN** the refresh of the copies does not ask that clone in that
  interval, and asks it in the next
  (`the_refresh_passes_over_a_clone_an_act_fetched_within_the_interval`
  in `crates/sluice/src/host_process/clones.rs`)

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
  `the_early_check_asks_each_branch_once_an_interval` and
  `with_the_early_check_off_no_worktree_is_checked`, and each passes
