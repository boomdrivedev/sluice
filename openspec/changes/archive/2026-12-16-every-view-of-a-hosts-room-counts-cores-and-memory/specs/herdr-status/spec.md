## MODIFIED Requirements

### Requirement: The tab-bar segment

The plugin SHALL provide a command for herdr's `tab_bar_right` that prints
one line for the focused pane's repository, worded as the board's band,
with a combination's task count and bar and never its tasks, with the
band's clause on each branch its document gives `held_by_checks`, and
prints nothing while no branch there has a queue. It SHALL read only the
documents of the focused pane's repository, so a document of another
repository never changes or blanks its line.

#### Scenario: Queue

- **WHEN** the focused repository's `main` has 3 submissions with
  `#12 + #13` testing for 130 s of 900 s, three of its five tasks ended,
  #12 given `Batch review cards` and #13 given none from `unit/forecast`
- **THEN** the segment prints `sluice main · 3 submissions · testing
  main + #12 Batch review cards + #13 unit/forecast 3/5 ▓▓▓▓▓▓░░░░
  2m10s/15m` followed by what is waiting and the last event

#### Scenario: Held back by checks

- **WHEN** the same queue's document gives `main` `held_by_checks: 1`
- **THEN** the segment's line ends `· held back by 1 agent's checks`

#### Scenario: Held back with runs to spare

- **WHEN** the document's `room` counts two runs of a `max` of 3, and it
  gives `main` `held_by_checks: 1`
- **THEN** the segment's line ends `· held back by 1 agent's checks`

#### Scenario: Every run of max held and no branch held back

- **WHEN** the document's `room` counts three runs of a `max` of 3, one
  of them an agent's checks, and it gives no branch `held_by_checks`
- **THEN** the segment's line says nothing of checks

#### Scenario: Empty

- **WHEN** no branch of the focused repository has a queue
- **THEN** the segment prints nothing

#### Scenario: Another repository's document is unreadable

- **WHEN** the focused repository's `main` has that queue and the
  watcher's state also holds a document of another repository that is
  not JSON
- **THEN** the segment prints the focused repository's line, the same as
  without that document

### Requirement: The popup lists agents' checks

The popup SHALL show, after the branches, a CHECKING section with one row
per entry of `sessions[]` with a `run`, or with a `last_result` that
ended in the last 15 minutes, worded as the board's pane words it, and
under it the host line as the board's pane words it, from the document's
`room`, while any run holds room or waits.
A check SHALL never be listed as a submission or worded as testing.

#### Scenario: A check under way

- **WHEN** worktree `fix-cards` runs its checks against `main`, 3 of 8
  tasks ended, for 70 s, and `room` counts three runs of the queue holding
  eight cores and 12 GiB and one agent's checks holding one core, of an
  allocation of twelve cores and 48 GiB
- **THEN** the popup shows CHECKING with `fix-cards → main 3/8 ▓▓▓░░░░░░░
  1m10s`, then `host: 9 of 12 cores and 12G of 48G held · 3 queue · 1
  agent`

#### Scenario: A wait for room

- **WHEN** the same room has one combination waiting for room
- **THEN** the host line ends `· waiting: 1 combination`
