# obsolete-combinations Delta

## MODIFIED Requirements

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
