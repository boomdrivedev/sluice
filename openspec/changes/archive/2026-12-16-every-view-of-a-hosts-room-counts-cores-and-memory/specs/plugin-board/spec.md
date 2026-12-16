## RENAMED Requirements

- FROM: `### Requirement: The pane shows the host's runs`
- TO: `### Requirement: The pane shows the host's room`

## MODIFIED Requirements

### Requirement: The band says when checks hold the queue back

The band and the status line SHALL add `· held back by 1 agent's
checks`, or `· held back by N agents' checks`, for each branch the
overview gives `held_by_checks`, N that number: the band on that
branch's line, the status line once. They SHALL say nothing of agents'
checks for a branch the overview gives none, SHALL test no room of their
own, and SHALL never show a check as a submission.

#### Scenario: Held back

- **WHEN** `main` has 2 combinations under test of a window of 3 and #14
  waiting, and the overview gives `main` `held_by_checks: 1`
- **THEN** `main`'s band line ends `· held back by 1 agent's checks`, and
  the status line ends with it once

#### Scenario: Held back with runs to spare

- **WHEN** `room` counts two runs of a `max` of 3, a combination's run
  holding eight of twelve cores and an agent's checks one, and the
  overview gives `main` `held_by_checks: 1`
- **THEN** `main`'s band line ends `· held back by 1 agent's checks`

#### Scenario: Room to spare

- **WHEN** an agent's checks are running, `room` counts three runs of a
  `max` of 3, and the overview gives no branch `held_by_checks`
- **THEN** the band and the status line say nothing of checks

### Requirement: The pane shows the host's room

Under CHECKING the pane SHALL show the host line in the words `sluice
status` gives it, from the overview's `room`: `host: C of A cores and M
of N held`, then `Q queue`, `S agent(s)`, `waiting: ...` while runs wait
for room, and `an agent's next` where the next contested run is an
agent's, leaving out a part that is zero, while any run holds room or
waits. It SHALL give no count of runs against `[runs] max`.

#### Scenario: The host line

- **WHEN** `room` counts three runs of the queue holding eight cores and
  12 GiB and one agent's checks holding one core, of an allocation of
  twelve cores and 48 GiB
- **THEN** the pane shows `host: 9 of 12 cores and 12G of 48G held · 3
  queue · 1 agent`

#### Scenario: A wait and an agent's turn

- **WHEN** the same room has one agent's checks waiting and the next
  contested run is an agent's
- **THEN** the pane shows `host: 9 of 12 cores and 12G of 48G held · 3
  queue · 1 agent · waiting: 1 agent · an agent's next`

## ADDED Requirements

### Requirement: The pane counts the hosts' room in cores and memory

The pane's last line SHALL count the hosts serving a remote as `N hosts,
C of A cores and M of T held`: the sums of the `holds` and the
`allocation` of each host that has not lapsed and gives them, then `, L
lapsed` where any has lapsed. Where no such host gives them, it SHALL
give the count of hosts and of lapsed hosts alone. It SHALL read no
host's `room`.

#### Scenario: Two hosts and one lapsed

- **WHEN** host A's last sign of life gives an allocation of twelve cores
  and 48 GiB with eight cores and 12 GiB held, and host B, whose
  allocation is sixteen cores and 64 GiB, has lapsed
- **THEN** the pane's last line ends `2 hosts, 8 of 12 cores and 12G of
  48G held, 1 lapsed`

#### Scenario: Every host lapsed

- **WHEN** both hosts serving the remote have lapsed
- **THEN** the pane's last line ends `2 hosts, 2 lapsed`
