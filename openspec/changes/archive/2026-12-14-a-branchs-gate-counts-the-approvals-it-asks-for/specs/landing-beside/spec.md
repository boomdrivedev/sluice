# landing-beside Delta

## MODIFIED Requirements

### Requirement: Work lands beside a manual branch only once approved

On a branch whose policy is `"manual"`, a submission whose work no
required check reads SHALL land beside the queue only once as many
approvals that the gate counts as it asks for name its head. Until then
it SHALL wait, as every submission to that branch waits, and land
nothing.

#### Scenario: Docs on a manual branch with no approval

- **WHEN** `main`'s policy is `"manual"` and a session submits a change
  to a file no required check reads, with no approval of its head
- **THEN** the next round lands nothing of it, starts no run, and
  `sluice status main` says it waits for an approval of its head

#### Scenario: Docs on a manual branch once approved

- **WHEN** that submission's head is approved by one of `main`'s
  approvers
- **THEN** the next round lands it beside the queue, with nothing run

#### Scenario: Docs on a branch that asks for two approvals

- **WHEN** `main` writes `approvals = 2` and the head of a submission
  that no required check reads is approved by one of `main`'s approvers
- **THEN** the next round lands nothing of it, and once a second of
  `main`'s approvers approves its head, the round after lands it beside
  the queue, with nothing run
