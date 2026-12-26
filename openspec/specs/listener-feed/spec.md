# listener-feed Specification

## Purpose

Tells each listener the whole state of what it names and then every
change, so that no listener asks again on a clock.

## Requirements

### Requirement: Each connection gives the whole, then each change

At each connection a subscriber SHALL get the whole state of what it
names, finished things too. Then it SHALL get each change, and each
outcome after the position that it gives, in the store's order. No
change SHALL be sent before its event stands
(`a-reader-keeps-its-own-position@7cb11001277a`).

#### Scenario: A connection made again

- **WHEN** a subscriber was away while `#1` landed and `#2` was blamed
- **THEN** on its next connection it gets the state with both, and each
  outcome after its position, in order

#### Scenario: A pending decision

- **WHEN** a landing's event is pending
- **THEN** the subscriber gets the landing once the event stands

### Requirement: The subscriber keeps its own position

A subscriber SHALL save its position in one commit with its act, and ask
for nothing that the subscription sends. sluice host SHALL keep no
position, no count and no list of what it sent. What it works out on
demand, such as the forecast of a conflict, SHALL stay an ask.

#### Scenario: sluice host starts again

- **WHEN** sluice host stops and starts while a subscriber is connected
- **THEN** the subscriber connects with its position, and gets nothing
  twice and misses nothing

#### Scenario: A quiet hour

- **WHEN** nothing happens on any branch for an hour
- **THEN** the subscriber asks sluice host nothing, by the count of its
  requests
