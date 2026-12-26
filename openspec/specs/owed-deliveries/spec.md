# owed-deliveries Specification

## Purpose

Keeps each outcome owed to the work that it is about until its reader
confirms it, through a stopped host and a failed commit.

## Requirements

### Requirement: An outcome is owed to its work

An outcome SHALL be owed to the submitted work. Its delivery SHALL be an
event of the store of the submission's drive, once the outcome stands:
none is told while the event that gives it waits for its place in the
store's order. For a submission that names a drive, the host that leads
the branch SHALL record it. For any other, the host that the submission
was made on SHALL record it. Where a lead stopped, the branch's next
lead SHALL record what it owed.

#### Scenario: The host stops first

- **WHEN** a host decides that `#1` landed and stops before it records
  the delivery, and `#1` names a drive
- **THEN** the next lead records one delivery for `#1`

### Requirement: A delivery that fails is tried again

Where the commit of a delivery fails, sluice SHALL try again each minute
and say so on the host's log. No failed commit SHALL lose an outcome.
However many outcomes are owed, none SHALL be dropped. A push of an
outcome to its session that fails SHALL be said and tried again in the
same way, and SHALL hold up neither the branch nor another outcome.

#### Scenario: A store that refuses

- **WHEN** the store refuses the delivery's commit for five minutes
- **THEN** the log says so, and the delivery stands once the store takes
  it

### Requirement: A reader takes an outcome once

A reader MAY get an outcome twice. It SHALL take it once, by its key.
The outcome SHALL end when the reader confirms it.

#### Scenario: A connection breaks

- **WHEN** a reader's connection breaks after it got an outcome and
  before it saved it
- **THEN** it gets the outcome again under the same key, and acts on it
  once

### Requirement: What an old store owes stays owed there

Where a person moves a branch to a store that does not sync with the old
one, what the old store holds SHALL stay owed there.

#### Scenario: A move with an outcome open

- **WHEN** the old store owes the outcome of `#1` when `main` moves
- **THEN** a reader of the old store still gets it, and the new store
  owes nothing for `#1`
