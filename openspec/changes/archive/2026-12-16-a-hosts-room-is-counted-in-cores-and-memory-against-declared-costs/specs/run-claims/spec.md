# Spec Delta

## MODIFIED Requirements

### Requirement: Each host shows it is alive and how much room it has
Each host running sluice for a repository whose branch's records are on
its remote SHALL rewrite `refs/sluice/hosts/<host>` on that remote at
the cadence of its sign-of-life bound, with the checks running on the
host, every repository's, the gate's allocation of cores and memory,
the cores and memory those checks hold, and the even share a check with
no declared cost takes there, whether or not it leads any branch. Only
that host SHALL write its ref.

#### Scenario: A host's sign of life
- **WHEN** `sluice run` is running on host A, whose allocation is twelve cores and 48 GiB with `max = 4`, and one run costing eight cores and 12 GiB is under test
- **THEN** `refs/sluice/hosts/A` is rewritten at least once per sign-of-life bound and says one run held, eight of twelve cores and 12 of 48 GiB held, and an even share of three cores

#### Scenario: Another repository's runs leave less room
- **WHEN** host A's allocation is twelve cores with `max = 4` and no cost declared, one run of `main` is under test, and one run of another repository on host A is running
- **THEN** `refs/sluice/hosts/A` says two runs held and six of twelve cores held

#### Scenario: The lead shows it is alive
- **WHEN** host A leads `main` and holds a claim on one of its runs
- **THEN** `refs/sluice/hosts/A` is rewritten at least once per
  sign-of-life bound, as every other host's is
  (`a_lead_shows_its_sign_of_life_as_any_claim_holder` in
  `crates/sluice-conformance/tests/run_life.rs`)

## ADDED Requirements

### Requirement: The lead reads a host's room against the run's cost on that host

The lead SHALL read a live host's room from its last sign of life, its
allocation less the cores and memory it holds, and SHALL count the host
as having room for a run only where the run's cost on that host, its
declared cost or that host's even share, fits in both. Its own room it
SHALL read from its own count. A sign of life that gives no allocation
SHALL count as no room
(`a-pool-gets-a-run-only-when-no-live-host-has-room@1ae7e9f4251b`).

#### Scenario: Room for the cores but not the build

- **WHEN** a run of `main` costs eight cores, and the box, which can
  take it, holds six of its twelve cores by its last sign of life
- **THEN** the lead counts the box as having no room for the run

#### Scenario: Room for the build

- **WHEN** the same run is open and the box holds four of its twelve
  cores and none of its memory
- **THEN** the box claims the run, and no job starts on a pool

#### Scenario: An older host's sign of life

- **WHEN** a live host that can take a run shows a sign of life that
  gives no allocation
- **THEN** the lead counts that host as having no room for the run

### Requirement: A run waits a pool's usual start before the pool takes it

While a live host that can take a run is full, the lead SHALL give the
run to the pool it would take only once no such host has had room for
it for longer than that pool's usual start, on the lead's own clock
from its last round that found room, or else from its first round that
saw the run open. A run no live host can take, or bound for a pool with
no usual start, SHALL go at once.

#### Scenario: The box frees within the pool's start

- **WHEN** `main`'s pool's usual start is 90 seconds, the box, which can
  take a run, is full when the run opens, and a run on the box ends 40
  seconds later
- **THEN** no job starts on the pool, and the box claims the run

#### Scenario: The box stays full

- **WHEN** the pool's usual start is 90 seconds and the box stays full
- **THEN** the lead starts the run on the pool at its first round more
  than 90 seconds after it first saw the run open

#### Scenario: A pool with no recorded start

- **WHEN** the box is full and `main`'s records hold no start of the pool
- **THEN** the lead starts the run on the pool at once

#### Scenario: No host of the run's system

- **WHEN** a run needs `linux-x64` and no live host that can take it is
  `linux-x64` or lists it among its systems
- **THEN** the lead starts the run on the pool at once, whatever the
  pool's usual start

#### Scenario: A new lead

- **WHEN** host B takes `main` from host A while a run waits for the
  pool's usual start
- **THEN** host B measures the wait from its own first round that saw
  the run open, and gives the run to the pool no sooner than that

### Requirement: A pool's usual start is the median of its last twenty starts

A branch's records SHALL keep, for each pool, the time from dispatch to
start of its last twenty runs on that branch, written as the lead writes
each pool's run running. The pool's usual start SHALL be their median,
the lower of the two middle times where they are even in number. A pool
none of whose runs the branch recorded starting SHALL have none.

#### Scenario: Three starts

- **WHEN** `main`'s records hold three runs of the pool `forge` that
  started 60, 300 and 90 seconds after their dispatch
- **THEN** the pool `forge`'s usual start on `main` is 90 seconds

#### Scenario: The twenty-first start

- **WHEN** `main`'s records hold twenty starts of the pool `forge` and
  the lead writes another of its runs running
- **THEN** the records hold the newest twenty, the oldest gone
