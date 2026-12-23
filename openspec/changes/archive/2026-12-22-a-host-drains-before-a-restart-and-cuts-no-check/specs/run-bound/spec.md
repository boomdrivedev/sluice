# Spec Delta

## MODIFIED Requirements

### Requirement: A check waiting for room says why

A `sluice exec` or `sluice preview` waiting for room SHALL say once why
it waits: `waiting: the host is full`, `waiting: a combination's run
starts first` while the room is owed to a waiting combination, or
`waiting: the host is drained; sluice undrain opens it` while the host is
drained.

#### Scenario: A full host

- **WHEN** the costs the host holds leave no room for an agent's run of
  `sluice exec main`
- **THEN** it prints `waiting: the host is full` once, and starts once
  room frees

#### Scenario: A free run owed to a combination

- **WHEN** the allocation holds two runs of the even share, one is free,
  a combination waits for it and the turn is the combinations', and an
  agent runs `sluice exec main`
- **THEN** it prints `waiting: a combination's run starts first`

#### Scenario: A drained host

- **WHEN** a host with free room is drained, and an agent runs `sluice
  exec main`
- **THEN** it prints `waiting: the host is drained; sluice undrain opens
  it` once, and starts once the host is opened
