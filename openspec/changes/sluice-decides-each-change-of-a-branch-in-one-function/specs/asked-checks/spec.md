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

## REMOVED Requirements

### Requirement: The ask is written to the branch's records

**Reason**: "An ask is a part of the branch's records" states it for a
branch's records as they are, without the scenarios that they made
untrue.

**Migration**: Read "An ask is a part of the branch's records" in this
spec.
