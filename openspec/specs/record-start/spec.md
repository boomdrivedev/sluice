# record-start Specification

## Purpose

Starts the record of a repository in its drive's store with nothing
carried over, and keeps an older sluice from writing beside it.

## Requirements

### Requirement: No record is in a ref or a file

No copy of the record SHALL be a Git ref, a file of a tree or a database
that only a server reads. So no record SHALL be pushed with a branch,
and no signed run SHALL be in a ref. sluice SHALL write submitted heads,
combinations, leads and the mark for older versions in `refs/sluice`,
and nothing else.

#### Scenario: After a day of work

- **WHEN** a repository's branches have had submissions, runs and
  landings
- **THEN** the remote's `refs/sluice` holds those kinds alone, and the
  clone holds no file of sluice's records

### Requirement: The old signed runs stay as history

sluice SHALL neither read nor write `refs/sluice/runs`. What an older
sluice left there SHALL stay on the remote as history.

#### Scenario: A remote with old runs

- **WHEN** the remote holds `refs/sluice/runs/box`
- **THEN** sluice fetches, reads and changes nothing of it

### Requirement: The first start finds no earlier state

A sluice of this form SHALL start with no state, and hold no code that
reads or converts an earlier one. Where it finds an earlier record of a
repository, it SHALL say so in the host's log, name each branch, and give
the address of the page with the reset by hand
(`an-upgrade-of-flume-or-sluice-starts-with-no-state@0c7fb686e0dc`). A
command that starts the host process SHALL say it at the terminal too,
until the record holds the mark.

#### Scenario: An earlier record

- **WHEN** the clone holds an older sluice's record of `main`
- **THEN** sluice says that it reads none of it, and names the page

### Requirement: An older sluice stops at the mark

The reset SHALL leave a mark in each place where an older sluice kept a
branch's record. An older sluice SHALL refuse the branch there, and say to
take a newer version. `sluice mark-earlier` SHALL ask each remote that any
table of the default branch's policy names, or that the clone fetched a
record from, for its records, go on past one that refuses, and name it. It
SHALL leave every other remote unless it is given its name, and say so.

#### Scenario: A policy that cannot be read

- **WHEN** the default branch's policy cannot be read, and `sluice
  mark-earlier` runs
- **THEN** it counts as one that names no remote, and sluice says so

#### Scenario: A remote that a pattern names

- **WHEN** the default branch's policy names `origin` for `bolt/*` alone, the
  clone holds no bolt, and `sluice mark-earlier` runs
- **THEN** the record of `bolt/x` on `origin` holds the mark

#### Scenario: Another team's remote

- **WHEN** the policy does not name the remote `upstream`, which holds a record of
  `main`, and `sluice mark-earlier` runs
- **THEN** that record stays, and sluice names `upstream` and the command
  that marks it

#### Scenario: A clone made after the record

- **WHEN** a clone never fetched the record of `main` that its remote
  holds, and `sluice mark-earlier` runs there
- **THEN** the remote's record holds the mark

#### Scenario: An older sluice on another host

- **WHEN** the reset was made, and a host still runs an older sluice
- **THEN** its commands on `main` are refused, and it writes nothing

### Requirement: A repository moves drives only with empty queues

A repository SHALL move to another drive only with empty queues, and no
record SHALL move with it. After a move, a wait on an older number SHALL
say that this drive holds no such submission
(`a-repository-moves-to-another-drive-only-with-empty-queues@4d604cbacd3e`).

#### Scenario: A submission is open

- **WHEN** `#7` is open, and a person moves the repository to another
  drive
- **THEN** the move is refused, and names `#7`

#### Scenario: An older number

- **WHEN** the repository moved, and an agent waits on `#7`
- **THEN** the wait ends, and says that this drive holds no such
  submission
