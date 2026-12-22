# Spec Delta

## MODIFIED Requirements

### Requirement: A round's releases are one write

A round SHALL release the checkouts it releases together, and SHALL
write what became of all of them, with the runs it closes once their
checkouts are freed, in one write of the branch's records, never one
write for each checkout.

#### Scenario: Six checkouts in one write

- **WHEN** the first of six submissions under test on this host is
  withdrawn, which makes every combination of the chain obsolete
- **THEN** the round's release of their six checkouts is one write of
  `main`'s records, and its log holds `released` for each
  (`a_withdrawals_places_are_released_in_one_write` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: An ended run's checkout and listed ones in one write

- **WHEN** one round of `main` finds a run of this host ended with its
  checkout still made, and two checkouts listed for release
- **THEN** one write of `main`'s records holds the three `released`
  lines and the run closed
  (`a_round_releases_ended_and_listed_places_in_one_write` in
  `crates/sluice-core/src/step.rs`)

### Requirement: A round releases for a bounded time

A round SHALL try releases for ten seconds at most from its first, and
SHALL always try the first. The checkouts it did not try SHALL stay
listed for its next round, and until a round has tried each, the host
SHALL start and claim no run of the branch. So a long release SHALL keep
no change of the repository waiting for more than one round.
(`a-long-release-keeps-no-ask-waiting-past-one-round@8c5938363245`)

#### Scenario: A long release goes on in the next round

- **WHEN** each release takes four seconds, and a withdrawal leaves six
  checkouts to release
- **THEN** the round after it releases some of them, writes them, and
  starts no run; the rounds after it release the rest; and the next
  starts the combinations formed again without the withdrawn submission
  (`a_round_releases_for_its_time_and_the_next_goes_on` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: Ended runs and listed checkouts share one time

- **WHEN** each release takes four seconds, and one round of `main`
  finds three ended runs with their checkouts still made and three
  checkouts listed
- **THEN** that round tries three releases, starts and claims no run,
  and leaves the other three for the next round
  (`a_round_has_one_time_for_every_release` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: An instance that does not lead the branch

- **WHEN** an instance that does not lead `main` finds, in one round,
  ended runs and left checkouts of its own, six in all, and each release
  takes four seconds
- **THEN** it tries three releases in that round, writes them in one
  write, and claims no run until a round has tried the rest
  (`an_instance_that_does_not_lead_has_one_time_for_every_release` in
  `crates/sluice-conformance/tests/peers.rs`)

#### Scenario: A status read while the release runs

- **WHEN** a status read comes after that withdrawal, the repository
  passed at once as `sluice host` passes it after a change
- **THEN** the read is answered before the round that releases ends, as
  current and with the submission withdrawn, and the repository's next
  passes release the rest
  (`a_status_read_is_answered_while_a_withdrawals_places_are_released` in
  `crates/sluice/src/host_process/tasks.rs`)
