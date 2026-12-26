## ADDED Requirements

### Requirement: An ask is a part of the branch's records

Any machine that can submit to the branch SHALL be able to ask. The ask
SHALL be written to the branch's records as a submission is, and the
host that leads the branch SHALL start its runs. Where no host leads the
branch, the ask SHALL stand, and the answer SHALL show each check as
waiting and say that no host leads the branch.

#### Scenario: Asked on one host, led by another

- **WHEN** host B leads `main`, and `sluice check 4f1c9ae --check
  app:tools` runs on host A
- **THEN** the ask is in `main`'s records, and B's next round that reads
  it opens the run

#### Scenario: No host up

- **WHEN** the host that led `main` has stopped, no other may lead it,
  and a check is asked for from a machine that may not
- **THEN** the check is shown as waiting, saying that no host leads
  `main`, and it starts once a host leads `main` again

### Requirement: A check that no ask runs any more does not wait

A check with no result on a system that no ask runs it on any more,
since it passed on each system that it ran on, SHALL not wait. It SHALL
be shown as failed there, with no result, saying that a submission runs
it.

#### Scenario: A system that the policy added

- **WHEN** `app:tools` passed at the commit on `linux-x64`, and the
  policy asks it on `macos-arm64` too since
- **THEN** its status on `macos-arm64` is failed with the cause
  `no_result`, and no command waits for it

## MODIFIED Requirements

### Requirement: Each result is signed under the asked revision

Each result of an asked run SHALL be recorded and signed as a
combination's is, in the same form and by the same signer, naming the
asked revision as what was tested. No list of quarantined tests SHALL
change how it reads.

#### Scenario: A pool's pass

- **WHEN** `app:tools` passes in the pool `forge` at `4f1c9ae`
- **THEN** `main`'s records hold the result of `4f1c9ae`, with the
  digest of the bundle that `forge` signed, which names `app:tools`, its
  key, its system and its pass

#### Scenario: A quarantined test fails

- **WHEN** a test on the list of quarantined tests fails in `app:tools`
  at `4f1c9ae`
- **THEN** the check is shown as failed, as its signed record says

### Requirement: A waited ask exits by its checks

With `--wait`, `sluice check` SHALL follow its checks and exit `0` once every
one passed, and `1` once every one ended and one or more failed. With
`--timeout` it SHALL exit `5` when the time runs out, the checks going on. A
check that fails while it waits SHALL not run again for that ask. While a check
waits for a machine it SHALL say so and why. `--timeout` without `--wait` SHALL
exit `64`.

#### Scenario: Both pass

- **WHEN** `app:tools` and `#check-e2e` are asked for with `--wait`, and both pass
- **THEN** the command prints both as passed, with their system, their machine and their time, and exits `0`

#### Scenario: One fails first

- **WHEN** `app:tools` fails while `#check-e2e` still runs, and `#check-e2e` then passes
- **THEN** the command exits `1` once both ended, and `app:tools` ran once

#### Scenario: The policy adds a system since

- **WHEN** `app:tools` passed at the commit on `linux-x64`, the policy asks it on `macos-arm64` too since, and it is asked for again with `--wait`
- **THEN** no run is opened for it, the answer says that it has no result on `macos-arm64` and that a submission runs it, with the cause `no_result`, and the command exits `1`

#### Scenario: Waiting for a machine

- **WHEN** no machine may run `app:tools`, and it is asked for with `--wait --timeout 1m`
- **THEN** the command says that `app:tools` waits and why, and exits `5` after a minute

## REMOVED Requirements

### Requirement: The ask is written to the branch's records

**Reason**: "An ask is a part of the branch's records" states it for a
branch's records as they are, without the scenarios that they made
untrue.

**Migration**: Read "An ask is a part of the branch's records" in this
spec.
