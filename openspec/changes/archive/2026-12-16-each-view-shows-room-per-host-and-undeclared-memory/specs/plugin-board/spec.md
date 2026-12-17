## MODIFIED Requirements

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

#### Scenario: Memory not declared

- **WHEN** `room` counts two agents' checks holding two of twelve cores
  and no memory, of an allocation of 48 GiB
- **THEN** the pane shows `host: 2 of 12 cores held, memory not declared
  · 2 agents`, and no `0B of 48G`

## ADDED Requirements

### Requirement: The pane shows each host's room alone

The pane SHALL give each host serving a remote a line of its own, in the
overview's order: `host <name> · C of A cores and M of N held` from its
`holds` and `allocation` in the host line's words, `host <name> ·
lapsed` for a host that has lapsed, and `host <name>` alone where its
sign of life gives no allocation. It SHALL sum no host's room with
another's, since a run fits on one host or waits, and SHALL read no
host's `room`.

#### Scenario: Two hosts and one lapsed

- **WHEN** host A's last sign of life gives an allocation of twelve cores
  and 48 GiB with eight cores and 12 GiB held, and host B, whose
  allocation is sixteen cores and 64 GiB, has lapsed
- **THEN** the pane shows `host A · 8 of 12 cores and 12G of 48G held`
  and `host B · lapsed`

#### Scenario: Two live hosts, never summed

- **WHEN** host A gives eight of twelve cores and 12 GiB of 48 GiB held,
  and host C four of sixteen cores and 8 GiB of 64 GiB
- **THEN** the pane shows `host A · 8 of 12 cores and 12G of 48G held`
  and `host C · 4 of 16 cores and 8G of 64G held`, and no line counts 12
  of 28 cores

#### Scenario: A host whose runs declare no memory

- **WHEN** host A's runs hold four of its twelve cores and no memory
- **THEN** the pane shows `host A · 4 of 12 cores held, memory not
  declared`

#### Scenario: Every host lapsed

- **WHEN** both hosts serving the remote have lapsed
- **THEN** the pane shows `host A · lapsed` and `host B · lapsed`

## REMOVED Requirements

### Requirement: The pane counts the hosts' room in cores and memory

**Reason**: It summed the held and the allocation of every live host on
one line. A run fits on one host or waits, so room summed across hosts is
room no run can take. boomdrive-design's ruling on batch 263, under
`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`,
has the board show room for each host and never sum it.

**Migration**: See "The pane shows each host's room alone".
