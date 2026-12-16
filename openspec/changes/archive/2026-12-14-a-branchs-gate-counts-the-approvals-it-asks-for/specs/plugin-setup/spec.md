# plugin-setup Delta

## MODIFIED Requirements

### Requirement: The read-back says when a branch waits for an approval

For a branch whose `policy` is `"manual"`, the read-back SHALL say that
each submission there waits, untested, for an approval of its head by
one of its approvers, naming them, or by any member of the drive where
the table names none; where the table sets `approvals` above one, for
that many approvals of its head. For a table that writes `required`, it
SHALL say that the gate's word is `require` and offer to rename the
key.

#### Scenario: A manual branch

- **WHEN** the policy has `[branches.main]` with `policy = "manual"`
  and `approvers = ["member-7f3a"]`
- **THEN** the read-back says each submission to `main` waits for an
  approval of its head by `member-7f3a` before it is tested and lands

#### Scenario: A manual branch that asks for two approvals

- **WHEN** the policy has `[branches.main]` with `policy = "manual"`,
  `approvers = ["member-7f3a", "member-91c2", "member-c044"]` and
  `approvals = 2`
- **THEN** the read-back says each submission to `main` waits for
  approvals of its head by two of `member-7f3a`, `member-91c2` and
  `member-c044` before it is tested and lands

#### Scenario: The old word

- **WHEN** the policy's `[branches.main]` writes `required`
- **THEN** the read-back says the gate's word is `require` and offers
  to rename the key before committing
