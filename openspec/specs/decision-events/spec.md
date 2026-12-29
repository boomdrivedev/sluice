# decision-events Specification

## Purpose

Keeps what happens on a branch as events in the store of the drive, one
for each thing that happened, so that two decisions from one state never
both stand.

## Requirements

### Requirement: The store's events are the one record

The events of sluice's store SHALL be the one record of what sluice
decides, in one form for one host, several hosts and a pool. sluice
SHALL convert no earlier record
(`a-branchs-records-are-events-in-sluices-store@863b834af166`).

#### Scenario: One host and three

- **WHEN** the same submission is made on a drive of one host and on a
  drive of three
- **THEN** both stores hold the same events, but for ids, times and
  hosts

### Requirement: Each thing that happens is one event

A decision SHALL be one event for each thing that it makes happen, each
named for that thing and none with a list of changes
(`each-thing-that-happens-on-a-branch-is-one-event@3c31686ac9bd`). Each
decision of the lead SHALL name its lead's term. Where sluice stops
between two events of a decision, the next lead SHALL write those that
lack, from the branch's state alone.

#### Scenario: A submission replaced

- **WHEN** newer work of a branch is submitted while its older submission
  waits
- **THEN** the store holds the newer `v8.WorkSubmitted`, and then the
  lead's `v8.SubmissionWithdrawn` of the older one, its reason `replaced`

#### Scenario: A stop after the first event

- **WHEN** a combination fails for the work of `#6`, and the lead stops
  once its `v8.CombinationFailed` stands
- **THEN** the next lead writes the `v8.SubmissionRejected` of `#6` once

### Requirement: A decision stands only on what still holds

On a branch with a remote, an event that read something SHALL stand once
the store's order has it with each thing that it read still the last. An
event SHALL advance only what it changes. One that does not stand SHALL
change nothing and say nothing about the work. Its maker SHALL read
again and decide again
(`a-decision-stands-only-if-nothing-that-it-read-has-changed@9321e3199972`).

#### Scenario: A landing against a withdrawal

- **WHEN** two hosts decide a landing and a withdrawal of `#1` from one
  state
- **THEN** one stands, and the other is decided again on what the first
  made

#### Scenario: Two runs claimed

- **WHEN** two hosts claim two different runs at one moment
- **THEN** both claims stand

### Requirement: Which events stand at their commit

An event that read nothing, and each event of a branch with no remote,
SHALL stand at its commit on every store. In a store that does not sync,
every event SHALL stand at its commit. Where the drive syncs, the events
of a branch with no remote SHALL reach the cloud afterwards, for the
page.

#### Scenario: No network

- **WHEN** a branch has no remote, and the host has no network
- **THEN** a submission is decided and lands

### Requirement: An event never changes and is never lost apart from its disk

An event SHALL never change
(`what-an-event-of-sluices-store-says-never-changes@53d03144f634`). One
that the store's order passes over SHALL stay in each copy, with why.
None SHALL go because a person set its result aside. A store SHALL go
only whole, or start over where the old one stays readable. Events that
never reached the cloud SHALL be lost only with the disk that held them.

#### Scenario: An event passed over

- **WHEN** a host's claim loses to another's
- **THEN** each copy holds both events, and says why the second was
  passed over

### Requirement: sluice writes only what it decided

sluice SHALL write no event that a newer one replaces, and no field that
another reader of the published schema cannot read. What other events
give SHALL be worked out at the read. A reader SHALL read a store whole,
in its settled order, the page the older events too.

#### Scenario: A state that follows

- **WHEN** a submission's combination passes
- **THEN** no event says that the submission is tested, and a read says
  so

### Requirement: What one host alone needs stays there

What one host alone needs SHALL be in sluice's store of that host, which
never syncs: paths, processes, ports, sessions, trace contexts and a
task's output. Nothing that decides on a branch with a remote SHALL be
in one host's own store.

#### Scenario: A run's process

- **WHEN** a host starts a run
- **THEN** its path, process and port are in the host's store, and no
  event of the drive's store holds them

### Requirement: Where commits and long texts are

Git SHALL hold the commits that the decisions made with their trailers,
the lead ref, and the refs of submitted heads and combinations. A run's
output and a list too long for its event SHALL be on the disk of the
host that made them, under their digest, and the event SHALL name the
digest and the host. The signed result of a pool's run SHALL be in the
event of the run's end, with all that proves its signature.

#### Scenario: A failed check

- **WHEN** a check fails on `studio`
- **THEN** the event names the output's digest and `studio`

### Requirement: Every list of an event has a bound

Each list of a decision SHALL have a bound in the schema, and sluice
SHALL check it before the commit. The largest decision that the bounds
allow SHALL fit the store's limit. A new kind of change SHALL be a new
version of the store. A sluice that does not know a version SHALL stop
before it, and say so.

#### Scenario: The largest decision

- **WHEN** every list of a decision is at its bound
- **THEN** the event fits the store's limit

#### Scenario: A newer version

- **WHEN** the store holds an event of a version that this sluice does
  not know
- **THEN** sluice stops before it, and names the version that reads it

### Requirement: A quiet store gains no event

While nothing happens, sluice SHALL write no event. That a host is there
is said by its live connection to the store, and by no event.

#### Scenario: A quiet day

- **WHEN** two hosts serve a drive for a day, and nothing is submitted
- **THEN** the store gains no event
