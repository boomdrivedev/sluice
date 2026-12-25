## Purpose

Answers each read from the host's own copy at once and says how old it
is, so that no read waits for a run, a remote or another host.

## ADDED Requirements

### Requirement: A read shows every change before it

A read of sluice SHALL show every change that stood in the host's copy
before the ask. The asker's own last change SHALL be in the answer. The
read SHALL wait for that state, and for another tool's part within its
bound, and for nothing else.

#### Scenario: A status after a submit

- **WHEN** an agent submits, and asks for the status at once
- **THEN** the answer holds its submission

### Requirement: A read waits for no pass, run or remote

A read SHALL wait on no pass, run or remote, and start none. An act and
a refresh SHALL not be reads. A wait for an outcome SHALL last as an act
does, and fetch nothing. A read that finds no sluice host SHALL say that
none runs, and start none, except in place of an older one that it had
end.

#### Scenario: A long pass

- **WHEN** a pass of `main` takes a minute
- **THEN** a status of `main` answers at once

#### Scenario: None runs

- **WHEN** no sluice host runs
- **THEN** the status says so, and none runs after it

### Requirement: A fact from outside comes with its age

A fact from outside SHALL come with its age: a remote's state, or
another tool's part where that tool does not answer within its bound.

#### Scenario: Another tool is slow

- **WHEN** flume does not answer within its bound
- **THEN** the answer gives the part of flume's that the host last read,
  with its age

### Requirement: A host answers from its copy while others are away

A host SHALL answer from its copy of the store while the cloud or
another host is out of reach, and say so. A status SHALL not fail
because another host is off. Each host that syncs the store SHALL read
every state and result of a branch, as last synced. A change that has
not synced to this host MAY be missing from its answer.

#### Scenario: The cloud is away

- **WHEN** the cloud is out of reach
- **THEN** `sluice status main` answers with what the host holds, and
  says since when it has not synced

#### Scenario: The lead is off

- **WHEN** the host that leads `main` is off
- **THEN** a planner's host reads each submission's state and result

### Requirement: A decision not yet ordered reads as waiting

A read SHALL show a decision that the store has not ordered yet as
waiting, with what it waits for. It SHALL never show it as decided.

#### Scenario: A landing waits for the cloud

- **WHEN** a landing's event waits for the store's order
- **THEN** the status says that `#1`'s landing waits for the store, and
  not that it landed

### Requirement: A read that finds no submission gives the age of its copy

A read that finds no such submission SHALL give the age of the copy that
it read. On a branch with a remote it SHALL name `sluice refresh` as the
next command. The same SHALL hold for a wait and for the overview.

#### Scenario: Another host queued it

- **WHEN** a second host queues `#7`, and the first host has not synced
- **THEN** the first host's `sluice status 7` finds none, gives the age
  and names `sluice refresh`, and finds `#7` after the refresh

### Requirement: Something that lasts says so every ten seconds

For an act, a refresh or a wait that lasts, the client SHALL get a line
every ten seconds. The client SHALL bound its wait for a line, and never
the whole.

#### Scenario: A wait of an hour

- **WHEN** a wait lasts an hour
- **THEN** the client gets a line every ten seconds, and does not end
  the wait

#### Scenario: sluice host hangs

- **WHEN** no line comes within the client's bound
- **THEN** the client ends, and says that sluice host gave no line

### Requirement: A branch that is gone still answers

A branch that is gone and has records SHALL still answer a read.

#### Scenario: After its removal

- **WHEN** `bolt/x` was removed after its last landing
- **THEN** `sluice status bolt/x` gives its submissions and says that
  the branch is gone

### Requirement: An ask joins a read in flight

An ask MAY join the read in flight. It SHALL wait for one more read
where a change came after that read began.

#### Scenario: A change in between

- **WHEN** a read is in flight, a submission is made, and its submitter
  asks
- **THEN** the submitter's answer comes from a read that began after the
  submission

### Requirement: History is read only when asked for

A read, a round and a wait SHALL take the live rows and the recent rows
alone. No round SHALL read the history of a finished submission. Only an
ask for history, such as `sluice status <branch> --all`, SHALL read
history. A status of one submission SHALL read at most its own.

#### Scenario: A long history

- **WHEN** a branch has ten thousand finished submissions
- **THEN** a status reads as many rows as on a branch with ten, by count

#### Scenario: The whole

- **WHEN** `sluice status main --all` is asked
- **THEN** it gives every submission of `main`
