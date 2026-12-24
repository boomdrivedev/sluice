# Spec Delta

## ADDED Requirements

### Requirement: A run job hands over the step its start failed at

Where a run job's run could not start, its directory SHALL hold `why`,
which says so with the step's words, and `step`, one line that names the
step: `equip`, `runner`, `executor`, `checkout`, `room`, `setup` or
`start`. Whoever records the run SHALL read both. With no `step`, or one
that is not in the list, sluice SHALL take the step as `start`.

#### Scenario: Equipping fails in the run job

- **WHEN** `sluice job run --claim pool/forge/4-4f2c9e1b7a30 --branch
  main` runs, and `proto install` could not be run
- **THEN** its directory holds `why`, "could not start: proto install:
  could not be run: No such file or directory", and `step`, `equip`, and
  it exits 3

#### Scenario: The checkout cannot be made

- **WHEN** the claimed run's checkout cannot be made on the pool's
  machine
- **THEN** `step` holds `checkout`, and `why` holds the error's words

#### Scenario: The setup of the tree cannot be read

- **WHEN** `sluice job run` starts the run of a tree that names `setup =
  "bun"` for the pool, which sluice does not list
- **THEN** `step` holds `setup`, `why` begins "could not start: " and
  names `bun`, and it exits 3

#### Scenario: A run job of an older sluice

- **WHEN** a run job hands over `why` alone, saying that it could not
  start
- **THEN** the record keeps the pool's fault with the step `start` and
  those words

#### Scenario: A run that was lost

- **WHEN** `why` says that the run's executor stopped before it reported
- **THEN** no fault is kept, any fault of that pool on that system ends,
  and the run counts toward the runs in a row

### Requirement: A setup that could not be installed is a run that could not start

A run job whose directory holds no report, a `why` and the step `setup`
SHALL be recorded as a run that could not start: a setup of the pool's
machine could not be installed, or `sluice job setup` failed. It SHALL
be kept as the pool's fault with the step `setup` and the words of
`why`, blame no submission and count toward no runs in a row. A job that
leaves no `why` SHALL stay a lapsed claim.

#### Scenario: A setup's archive has another digest

- **WHEN** a run job hands over `step`, `setup`, and `why`, "could not
  start: the archive of proto 0.64.2 has another SHA-256", four times in
  a row
- **THEN** `sluice status main` names `pool/forge`, `setup` and those
  words, no submission is blamed, and the runs in a row stay at 0

#### Scenario: A job that stopped before it could say why

- **WHEN** the run job hands over neither a report nor a `why`
- **THEN** the run ends as a lapsed claim, with "the run job kept no
  report", and counts toward the runs in a row
