## Purpose

Keeps each decision of a branch as one event in the store of the drive,
with what it was decided on, so that two decisions from one state never
both stand.

## ADDED Requirements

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

### Requirement: One event holds a whole decision

A decision's event SHALL hold the branch, what the decision read and a
list of named changes in closed forms. It SHALL name each thing read by
the last event of it that the decision saw, pending or standing. Such
things are a branch's queue and lead, a repository's number count, a
piece of work, a submission, a combination, a run, a run's claim and an
act (`each-decision-of-a-branch-is-one-event@034eacc11e84`).

#### Scenario: A submission replaced

- **WHEN** a submitter replaces a blamed submission
- **THEN** one event holds the withdrawal and the new submission, or
  neither stands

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
the lead ref, and the refs of submitted heads and combinations. A failed
check's output and a long list of test names SHALL be in the drive's
registry, named by digest. With no registry they SHALL be on the disk of
the host that made them, which the event names.

#### Scenario: No registry

- **WHEN** a check fails on `studio`, and the drive has no registry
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

### Requirement: A person's ask is an event of its own

A decision's event SHALL have the permission of a host's report. What a
member asks on the page SHALL be an event of its own, with its own
permission, and the branch's queue SHALL decide on it.

#### Scenario: A withdrawal on the page

- **WHEN** a member asks on the page to withdraw `#1`
- **THEN** the ask is one event, and the queue's decision on it is
  another

### Requirement: The decisions of a day are counted

sluice SHALL write no event while nothing happens but the signs of life
of the hosts that can take runs. A test SHALL count the events of a
quiet day and of a day of work.

#### Scenario: A quiet day

- **WHEN** two hosts serve a drive for a day, and nothing is submitted
- **THEN** the store gains their signs of life alone
