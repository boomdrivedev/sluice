# Spec Delta

## MODIFIED Requirements

### Requirement: A combination's run starts first, taking turns with sessions' runs

Where a combination's run and a run a session or a preview asks for wait
for room at once, the combination's SHALL start first. Once a
combination's run has started in room a waiting session's or preview's
run could have taken, the next such room SHALL go to that waiting run,
and the turn SHALL then be the combinations' again. A run that goes last
SHALL take no turn from either
(`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@42f2dbfed30a`).

#### Scenario: Turns on a bound of two (S75)

- **WHEN** the allocation holds two runs of the even share (`max = 2`)
  with none reserved and no cost declared, two agents' checks hold both,
  a third agent's check waits, and a combination falls due on `main`
- **THEN** when the first agent's run ends the combination's run starts
  and the third agent's check still waits, and when the second agent's
  run ends the third agent's check starts, though `main`'s next
  combination waits

### Requirement: A freed part goes to the repository with the fewest runs under test

A part of the bound that frees SHALL go to a repository with a
combination's run ready that has the fewest runs under test on the host,
its runs holding a part of any kind, and among equals to the one whose
ready run has waited longest. A run that goes last SHALL come after these.
Within a branch its own order of runs SHALL stand. No run under test SHALL
be stopped to make room
(`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).

#### Scenario: One waiting beside a busy repository

- **WHEN** the bound is three, repository A has three runs under test
  and four combinations ready, and repository B has one combination ready
  and none under test
- **THEN** when one of A's runs ends, B's combination's run starts in its
  part, and A's next waits
  (`a_freed_part_goes_to_the_repository_with_the_fewest_under_test` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Equals, the longest waiting first

- **WHEN** the bound is two and held, repositories A and B each have one
  run under test, and B's combination came to wait before A's
- **THEN** the next part that frees starts B's combination's run
  (`among_equals_the_longest_waiting_goes_first` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: A repository whose pass takes longer than the others'

- **WHEN** the bound is held, repositories A and B each have as many runs
  under test, A's passes ask for its combination at 0 s and at 40 s, B's
  at 20 s, 35 s and 50 s, and a part frees at 45 s
- **THEN** A's combination's run starts in it, and B's waits
  (`a_repository_whose_pass_is_long_keeps_its_place_in_the_line` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Nothing is stopped

- **WHEN** repository A holds every run of the bound and repository B's
  combination comes to wait
- **THEN** each of A's runs goes on to its end, and B's starts in the
  first part that frees
  (`nothing_under_test_is_stopped_for_the_share` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: Worktrees take turns in the line of sessions' and previews' runs

The runs that sessions and previews ask for SHALL wait in one line on each
host, whatever repository or branch they are for, and the first in the
line SHALL start first. A run SHALL join the end of the line when it first
waits. After a run starts, the other waiting runs of its worktree SHALL go
to the end of the line and keep their order
(`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@42f2dbfed30a`).

#### Scenario: Two agents wait

- **WHEN** the bound is one and held, and an agent's `sluice exec` in
  repository A starts waiting, and then one in repository B
- **THEN** when the run ends, A's check starts and B's goes on waiting

#### Scenario: Six runs of one worktree and one each of two others

- **WHEN** the bound is one and held, and six runs of worktree A wait,
  then one of worktree B, then one of worktree C
- **THEN** as each run ends, the runs start in the order A's first, B's,
  C's, then A's other five in the order they came to wait
  (`worktrees_take_turns_in_the_line` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Two runs end at once

- **WHEN** the allocation holds two runs of the even share, both are free,
  and two runs of worktree A wait before one of worktree B
- **THEN** A's first run and B's run start, and A's second waits, though
  it asks for room before B's
  (`the_line_gives_two_free_runs_to_two_worktrees` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: A worktree that comes to wait after another's turn

- **WHEN** two runs of worktree A wait, A's first starts, and then a run
  of worktree B comes to wait
- **THEN** A's second run starts before B's
  (`the_line_puts_a_later_worktree_behind` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: One worktree waits alone

- **WHEN** three runs of one worktree wait and no other worktree's does
- **THEN** they start one after the other, in the order they came to wait
  (`the_line_keeps_one_worktrees_order` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: A run waits only while it is asked for

A combination's run SHALL count as waiting, by no clock, until it starts,
until a pass of its repository ends without asking room for its branch, or
until its repository's task ends; a step of one branch SHALL end no wait. A
session's or a preview's SHALL count only while the command that asked for
it waits, and SHALL stop counting once that command ends, however it ends
(150; rule core.49;
`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@42f2dbfed30a`).

#### Scenario: An agent's check stopped while it waits

- **WHEN** an agent's `sluice exec` waiting for room is stopped with
  Ctrl-C, and the bound then has a free run
- **THEN** the next agent's check that waits starts in it, and the stopped
  one is counted nowhere

#### Scenario: A queue whose rounds ask no more

- **WHEN** a combination's run waited for room and a pass of its repository
  ends without asking for it
- **THEN** an agent's check that asks for room starts in the next free
  run
  (`a_combinations_wait_ends_with_the_pass_that_does_not_ask` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: A long pass loses the room kept for it, never its place

A combination's wait SHALL keep the moment it began through every pass that
asks again. A pass or a step of a repository that has run for five minutes
SHALL keep no room from another repository, a session or a preview, and the
waits of its branches SHALL keep their moments
(`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@42f2dbfed30a`).

#### Scenario: A pass that has run for five minutes

- **WHEN** a part is free and owed to repository A, whose pass has run for
  five minutes, and repository B's combination waits behind it
- **THEN** B's combination's run starts in the part, and A's, whose wait
  keeps its moment, comes first again at its next ask
  (`a_pass_of_five_minutes_keeps_no_part` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: Among a repository's branches the longest waiting goes first

A part that goes to a repository SHALL go to the branch of it whose ready
run has waited longest, whichever branch its pass asks for first, and to a
run that goes last only after those that do not
(`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).

#### Scenario: Two branches of one repository

- **WHEN** `bolt/a` and `main` of one repository each have a combination
  waiting, `main`'s for longer, a part frees, and the repository's pass
  asks for `bolt/a` first
- **THEN** `main`'s combination's run starts in it, and `bolt/a`'s waits
  (`among_a_repositorys_branches_the_longest_waiting_goes_first` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: The turns of worktrees change no combination's order

The turns that worktrees take SHALL change neither when a combination's
run starts beside sessions' runs nor the order of a branch's combinations
(`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).

#### Scenario: Combinations wait beside two worktrees

- **WHEN** the bound is one and held, a repository always has a
  combination waiting, and two runs of worktree A wait before one of
  worktree B
- **THEN** as each run ends, a combination's run starts, then A's first, a
  combination's, then B's, a combination's, then A's second
  (`combinations_take_turns_with_the_line_as_before` in
  `crates/sluice/src/host_process/room.rs`)

## ADDED Requirements

### Requirement: A take that nobody waits for goes last

A run that holds only takes that sluice made, on a branch whose queue
holds nothing else, SHALL go last on the whole host. It SHALL start only in
room that no other combination, session or preview that waits, of any
repository, could start in. Among such runs the repository with the fewest
runs under test SHALL come first, then the longest wait
(`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@8aa62d48b80f`).

#### Scenario: A landing on main waits beside older branches' takes

- **WHEN** the bound is one and held, takes of `main` into `bolt/a` and
  `bolt/b` wait, and then `main`'s combination of another repository, with
  more runs under test, comes to wait
- **THEN** the part that frees starts `main`'s combination
  (`a_take_nobody_waits_for_goes_last` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: An agent's check waits

- **WHEN** such a take waits first, then an agent's `sluice exec`, and a
  part frees that either could start in
- **THEN** the agent's check starts, and the take waits
  (`a_waiting_check_starts_before_a_take_that_goes_last` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Two branches of one repository wait before a take

- **WHEN** two parts are free, two branches of repository A each have a
  submission's combination waiting, and a take of repository B asks first
- **THEN** both of A's start, and the take waits
  (`a_take_leaves_room_for_each_branch_that_waits` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Only sessions wait and the reserve is free

- **WHEN** the reserve is free, agents' checks hold the rest and more of
  them wait, and such a take asks for room
- **THEN** the take starts in the reserve, and the next room that the
  agents may take is theirs as before
  (`a_take_that_goes_last_starts_in_the_reserve` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Room to spare

- **WHEN** nothing else waits and the host has room
- **THEN** the take starts at once
  (`a_take_starts_at_once_with_room_to_spare` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: Work that waits on the branch gives its take a turn

Where a submission that is no take of sluice's own is in the branch's
queue, a run that holds the take SHALL take its turn as any combination's
does, against sessions' runs too. It SHALL keep the moment at which it came
to wait. A take that a person or an agent asked for SHALL be such a
submission.

#### Scenario: A submission joins the branch

- **WHEN** a take of `main` into `bolt/x` waits last, and work is then
  submitted to `bolt/x`
- **THEN** at the next round of `bolt/x` the take's run waits for its
  ordinary turn, from the moment at which it first waited
  (`a_take_keeps_its_moment_as_it_gets_its_turn` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: A caller's take

- **WHEN** `sluice submit bolt/x --head main` runs, and nothing else is in
  `bolt/x`'s queue
- **THEN** its run takes its turn as any combination's does
  (`only_a_take_that_sluice_made_goes_last` in
  `crates/sluice-core/src/takes.rs`)

### Requirement: A take past its hour gets each second part

Once a take that goes last has waited for over an hour, each second part
that frees SHALL go to such a take, whoever has the next turn, and the
part between SHALL go to another run that waits. Among such takes the one
that waited longest SHALL come first. The turn between combinations and
sessions SHALL stay as it was.

#### Scenario: A busy host

- **WHEN** the bound is one, a take has waited for over an hour, and
  combinations and agents' checks wait all the time
- **THEN** the parts go to a combination, the take, an agent's check and a
  combination, in that order
  (`a_take_past_its_hour_gets_each_second_part` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Two takes past their hour

- **WHEN** two takes have waited for over an hour, the one into `bolt/b`
  for longer, and other runs wait
- **THEN** `bolt/b`'s take gets its part first, another run the next one,
  and then the other take
  (`of_two_takes_past_their_hour_the_longest_waiting_goes_first` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: The hour counts from the first landing that the branch lacks

The hour of a take SHALL count from the first landing on the base after
the last take of that branch that ran. A newer landing SHALL never start
it again. A take that ran and failed SHALL, for the takes after it. sluice
SHALL read it from the branches' records, so a restart of sluice's host
process SHALL not change it.

#### Scenario: Landings one after the other

- **WHEN** a take of `main` ran on `bolt/x`, and `main` then lands at
  12:00, 12:30 and 12:50, each replacing the take that waits
- **THEN** the take that waits is past its hour at 13:00
  (`a_newer_landing_never_starts_the_hour_again` in
  `crates/sluice-core/src/takes.rs`)

#### Scenario: A take that fails

- **WHEN** a take of the landing at 12:00 runs at 12:40 and is blamed, and
  `main` lands again at 12:45
- **THEN** the hour of the new take counts from 12:45
  (`a_take_that_ran_and_failed_starts_the_hour_again` in
  `crates/sluice-core/src/takes.rs`)

### Requirement: The order is measured over a recorded day

The tests SHALL replay a recorded day's runs of six repositories through
the order with takes as ordinary combinations and through the order with
takes last, and SHALL print the waiting times of each for `main`, other
submissions and takes.

#### Scenario: The recorded day

- **WHEN** the day is replayed with one run at once and with two
- **THEN** `main`'s mean and longest wait with takes last are no longer
  than with takes as ordinary combinations, and each run starts
  (`a_recorded_day_waits_less_for_main_with_takes_last` in
  `crates/sluice/src/host_process/room.rs`)
