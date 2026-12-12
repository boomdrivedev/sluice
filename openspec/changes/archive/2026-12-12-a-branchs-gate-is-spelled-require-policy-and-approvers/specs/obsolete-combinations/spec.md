# Spec Delta

## ADDED Requirements

### Requirement: A combination holding a submission that waits for an approval is obsolete

A combination under test on a manual branch that holds a submission
whose head no approval the gate counts names at that round SHALL be
obsolete, as one that holds a withdrawn submission is. The round SHALL
drop it before it reads any run, and the submission SHALL wait in the
queue.

#### Scenario: Its approval no longer counts

- **WHEN** `#5`'s combination is under test on `main`, whose policy is
  `"manual"`, and `#5`'s approver is no longer among `main`'s approvers
- **THEN** the next round drops `#5`'s combination before reading any
  run, reads no verdict from it, and `#5` waits for an approval of its
  head
