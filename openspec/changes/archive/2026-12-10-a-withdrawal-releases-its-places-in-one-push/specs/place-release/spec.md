# Spec Delta

## ADDED Requirements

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

### Requirement: A round releases for a bounded time

A round SHALL try releases for ten seconds at most from its first, and
SHALL always try the first. The checkouts it did not try SHALL stay
listed for its next round, and until a round has tried each, the host
SHALL start and claim no run of the branch
(`a-host-claims-no-run-while-a-place-it-left-stands`). So a long release
SHALL keep no read or change of the repository waiting for more than
one round.

#### Scenario: A long release goes on in the next round

- **WHEN** each release takes four seconds, and a withdrawal leaves six
  checkouts to release
- **THEN** the round after it releases some of them, writes them, and
  starts no run; the rounds after it release the rest; and the next
  starts the combinations formed again without the withdrawn submission
  (`a_round_releases_for_its_time_and_the_next_goes_on` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: A status read while the release runs

- **WHEN** a status read comes after that withdrawal, the repository
  passed at once as `sluice host` passes it after a change
- **THEN** the read is answered once the round that took the withdrawal
  in ends, with checkouts still to release, and the repository's next
  passes release the rest
  (`a_status_read_is_answered_while_a_withdrawals_places_are_released` in
  `crates/sluice/src/host_process/tasks.rs`)
