# obsolete-combinations Specification

## Purpose
What becomes of a combination whose submission left the queue while it
was under test: its run ended, its checkout released, and no verdict
read from it, at the host's next read of the branch (25, 32, 81; rules
core.10, core.16, core.23).

## Requirements

### Requirement: An obsolete combination's run is ended and its checkout released
For an obsolete combination, the host SHALL end its own run of it with
everything the run started, and SHALL release the checkout it made for
each of its runs not yet closed, or hold the checkout named with what
failed (123), before it starts or claims another run. A closed run's
checkout was released as the run closed, and SHALL NOT be released
again. It SHALL end no run and release no checkout of another host's
(rules core.10, core.16, core.23).

#### Scenario: Its run still going
- **WHEN** `#5` is withdrawn while its run is still going on this host
- **THEN** at the host's next round the run's processes are gone and its checkout is released, before any other run starts

#### Scenario: Its release fails
- **WHEN** the release of the obsolete combination's checkout fails
- **THEN** the checkout is held, named with what failed, and tried again as any failed release is (123)

#### Scenario: Tested many times
- **WHEN** `#5`'s combination was tested forty times on this host, each run closed and its checkout released, and `#5` is withdrawn while its forty-first run goes on
- **THEN** the next round releases that run's checkout alone, its log holds one `released`, and the withdrawal and the round write `main`'s records three times (`a_withdrawal_releases_only_the_places_its_runs_still_hold` in `crates/sluice-core/src/step.rs`)

### Requirement: No verdict is read from an obsolete combination
sluice SHALL read no verdict from an obsolete combination's run, whether
it had finished or not: it SHALL write no result line for the
combination, record no check of the run, blame no submission and tell no
session anything of it (25, 81).

#### Scenario: Its run had finished
- **WHEN** `#5`'s run passed every check and `#5` was withdrawn before any round read it
- **THEN** the next round writes no result for `#5`'s combination, records no check of that run, and lands nothing of `#5`

#### Scenario: Its run had failed
- **WHEN** `#5`'s run failed a check and `#5` was withdrawn before any round read it
- **THEN** no submission is blamed and no session is told of a failure

### Requirement: A combination holding a withdrawn submission is obsolete
A combination under test that holds a submission no longer in the queue,
whoever withdrew it (a session, a planner, the operator, a resubmission,
or intake for a pull request closed, back in draft or on a new head),
SHALL be obsolete. The host's next round of the branch SHALL drop it
before it reads any run of any combination (5, 21, 67).

#### Scenario: Withdrawn while under test
- **WHEN** `#5` is under test on the host and its session withdraws it
- **THEN** the host's next round drops `#5`'s combination before reading any run, and the branch's records hold no combination with `#5` in it

#### Scenario: Closed while under test
- **WHEN** the host keeps main and is testing `pull/12`'s combination, and `#12` is closed
- **THEN** the round whose intake withdraws `pull/12` drops its combination before reading any run, and main's records hold no combination with it

### Requirement: A combination holding a submission that waits for an approval is obsolete

A combination under test on a manual branch that holds a submission
whose head does not have, at that round, as many approvals that the
gate counts as it asks for SHALL be obsolete, as one that holds a
withdrawn submission is. The round SHALL drop it before it reads any
run, and the submission SHALL wait in the queue.

#### Scenario: Its approval no longer counts

- **WHEN** `#5`'s combination is under test on `main`, whose policy is
  `"manual"`, and `#5`'s approver is no longer among `main`'s approvers
- **THEN** the next round drops `#5`'s combination before reading any
  run, reads no verdict from it, and `#5` waits for an approval of its
  head

#### Scenario: The gate asks for more approvals than it has

- **WHEN** `#5`'s combination is under test on `main` with one approval
  of its head, and a landing on `main` sets `approvals = 2`
- **THEN** the next round drops `#5`'s combination before reading any
  run, reads no verdict from it, and `#5` waits for one more approval of
  its head
