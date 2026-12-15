# Spec Delta

## ADDED Requirements

### Requirement: Work lands beside a manual branch only once approved

On a branch whose policy is `"manual"`, a submission whose work no
required check reads SHALL land beside the queue only once an approval
that the gate counts names its head. Until then it SHALL wait, as every
submission to that branch waits, and land nothing.

#### Scenario: Docs on a manual branch with no approval

- **WHEN** `main`'s policy is `"manual"` and a session submits a change
  to a file no required check reads, with no approval of its head
- **THEN** the next round lands nothing of it, starts no run, and
  `sluice status main` says it waits for an approval of its head

#### Scenario: Docs on a manual branch once approved

- **WHEN** that submission's head is approved by one of `main`'s
  approvers
- **THEN** the next round lands it beside the queue, with nothing run
