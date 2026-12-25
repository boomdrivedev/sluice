## Purpose

Says when a run is claimed, by whom, and which results of it stand, so
that a run's result counts once and never after its claim lapsed.

## ADDED Requirements

### Requirement: A run's end is one event

The end of a run SHALL be one event with its results and its signed
result. It SHALL read the run's claim alone, so that only a lapse or
another claim passes it over. No result SHALL stand under a claim that
lapsed.

#### Scenario: The lead changes during a run

- **WHEN** another host takes the lead while a run goes on
- **THEN** the run's end stands

#### Scenario: A late end

- **WHEN** the claim lapsed, and its holder then ends the run
- **THEN** nothing of that end stands

### Requirement: No check starts before its claim stands

No check SHALL start before its claim stands. The host that claims a run
SHALL write the run's state, whether or not it leads the branch.

#### Scenario: Two hosts claim one run

- **WHEN** two hosts claim one run at one moment
- **THEN** one claim stands, that host starts the checks, and the other
  starts none

### Requirement: Each host that can take runs shows that it is alive

Each host that can take runs SHALL write a sign of life for the drive,
idle or not, once in each half of its bound, with its room.

#### Scenario: An idle host

- **WHEN** a host has nothing to do
- **THEN** its sign of life is there in each half of its bound, with its
  room
