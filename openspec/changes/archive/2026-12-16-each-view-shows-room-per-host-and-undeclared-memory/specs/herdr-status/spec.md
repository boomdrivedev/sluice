## MODIFIED Requirements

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

#### Scenario: Memory not declared

- **WHEN** `room` counts two agents' checks holding two of twelve cores
  and no memory, of an allocation of 48 GiB
- **THEN** the host line reads `host: 2 of 12 cores held, memory not
  declared · 2 agents`
