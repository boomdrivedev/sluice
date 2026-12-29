# Spec Delta

## ADDED Requirements

### Requirement: The status names each combination that waits for room and why

`sluice status` with no target SHALL print, after the host's line, one
line for each branch whose combination waits for room on the host, of any
repository, in the order in which they start: its place, branch,
repository, since when it waits, and why. `sluice status --json` and
`sluice overview --json` SHALL give the same in the same order as
`room.combinations`, an empty list where none waits or no host process
answers.

#### Scenario: The fewest runs first

- **WHEN** repository `/r/a.git` has two runs under test and `/r/b.git`
  one, the host is full, and `main` of each has a combination that waits
- **THEN** `sluice status` prints `combination 1: main of /r/b.git · since
  <time> · 1 run of its repository under test` and then `combination 2:
  main of /r/a.git · since <time> · 2 runs of its repository under test`
  (`the_status_says_why_each_combination_waits` in
  `crates/sluice/src/overview.rs`)

#### Scenario: A document that a watch follows

- **WHEN** a combination waits, and the overview is read twice with no
  change of the room between
- **THEN** both documents give the same `room.combinations`
  (`the_waiting_combinations_read_the_same_until_the_room_changes` in
  `crates/sluice/src/overview.rs`)

#### Scenario: No host process answers

- **WHEN** no host process answers `sluice status --json`
- **THEN** `room.combinations` is an empty list

### Requirement: The status says when a take that goes last gets its turn

For a run that goes last, the line SHALL name the base that it takes in
and the time until which it goes last, and once that time is past, that
each second part goes to it. For a run whose repository's pass has run for
five minutes, it SHALL say that no room is kept for it.

#### Scenario: A take before its hour

- **WHEN** a take of `main` into `bolt/x` waits, nobody waits for it, and
  the landing that it carries was at 13:40
- **THEN** its line ends `takes main in and nobody waits for it: it goes
  last until 2026-12-29T14:40:00Z`, and its entry gives `why` as
  `goes_last`, `takes` as `main` and `hour_ends_at` as that time
  (`the_status_says_until_when_a_take_goes_last` in
  `crates/sluice/src/overview.rs`)

#### Scenario: A take past its hour

- **WHEN** the same take still waits at 14:41
- **THEN** its line ends `takes main in: each second part goes to it`, and
  its `why` is `second_part`
  (`the_status_says_until_when_a_take_goes_last` in
  `crates/sluice/src/overview.rs`)

#### Scenario: A long pass

- **WHEN** a pass of a repository whose combination waits has run for five
  minutes
- **THEN** its line ends `its repository's pass has run for 5 minutes: no
  room is kept for it`, and its `why` is `long_pass`
  (`the_status_says_that_a_long_pass_keeps_no_room` in
  `crates/sluice/src/overview.rs`)
