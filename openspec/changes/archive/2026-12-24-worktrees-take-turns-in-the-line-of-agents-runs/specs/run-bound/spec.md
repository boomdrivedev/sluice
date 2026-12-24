# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: Sessions' and previews' runs start in the order they came to wait`
- TO: `### Requirement: Worktrees take turns in the line of sessions' and previews' runs`

## MODIFIED Requirements

### Requirement: Worktrees take turns in the line of sessions' and previews' runs

The runs that sessions and previews ask for SHALL wait in one line on each
host, whatever repository or branch they are for, and the first in the
line SHALL start first. A run SHALL join the end of the line when it first
waits. After a run starts, the other waiting runs of its worktree SHALL go
to the end of the line and keep their order
(`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@4a62f61f7359`).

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

### Requirement: No run passes the one room is owed to

Where the run that the turn, the share between repositories and the line
of sessions' and previews' runs put first does not fit the room left, no
run behind it SHALL start in that room. It SHALL start once runs that end
leave room for its cost, and no run under test SHALL be stopped to make
room.

#### Scenario: A release build waits first

- **WHEN** the allocation is twelve cores, runs holding six cores are
  under test, `main`'s combination costing eight cores waits first, and
  an agent's check costing one core asks for room
- **THEN** the agent's check waits, and once runs holding two more cores
  end, the combination's run starts before it

## ADDED Requirements

### Requirement: A run counts for the worktree whose folder it is asked from

A run that `sluice exec` asks for in any folder of a worktree SHALL count
in the host's line as a run of that worktree. Each preview SHALL count as
a worktree of its own.

#### Scenario: Two folders of one worktree

- **WHEN** the bound is one and held, a `sluice exec` in folder `app` of
  worktree A waits, then one in folder `lib` of A, then one in worktree B
- **THEN** the run asked from `app` starts first, B's second and the run
  asked from `lib` third
  (`execs_of_two_folders_of_a_worktree_count_as_one` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: Two previews of one repository

- **WHEN** the bound is one and held, two runs of worktree A wait, then
  the commands of two previews of A's repository
- **THEN** A's first run starts, then each preview's, then A's second
  (`the_line_gives_each_preview_a_turn` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: A run whose start is refused keeps its place in the line

Where the host gives a session's or a preview's run its room and then
refuses its start at the bound, the run SHALL wait again in the place it
had in the line, before each run that stood behind it. Once its command
ends, the run SHALL stand in the line no longer.

#### Scenario: A start refused at the bound

- **WHEN** a run of worktree A stands first in the line, another of A and
  one of worktree B stand behind it, and the host refuses the start of
  A's first run
- **THEN** A's first run starts next, before B's, and A's other run after
  B's
  (`a_refused_start_keeps_its_place_in_the_line` in
  `crates/sluice/src/host_process/room.rs`)

#### Scenario: Its command stopped after the refusal

- **WHEN** the host refuses the start of a run, and its `sluice exec` is
  stopped with Ctrl-C before it asks again
- **THEN** the next run in the line starts, and the stopped one is counted
  nowhere
  (`a_refused_start_whose_command_ends_leaves_the_line` in
  `crates/sluice/src/host_process/room.rs`)

### Requirement: The turns of worktrees change no combination's order

The turns that worktrees take SHALL change neither when a combination's
run starts beside sessions' runs nor the order of a branch's combinations
(`a-freed-part-goes-to-the-repository-with-the-fewest-runs-under-test@71463377c673`).

#### Scenario: Combinations wait beside two worktrees

- **WHEN** the bound is one and held, a repository always has a
  combination waiting, and two runs of worktree A wait before one of
  worktree B
- **THEN** as each run ends, a combination's run starts, then A's first, a
  combination's, then B's, a combination's, then A's second
  (`combinations_take_turns_with_the_line_as_before` in
  `crates/sluice/src/host_process/room.rs`)
