# Spec Delta

## MODIFIED Requirements

### Requirement: Under manual a flaky test waits for an approval

Where the list's policy is `"manual"`, a test found flaky SHALL be
quarantined only once an approval that the gate counts names its entry:
by one of the table's `approvers`, or any member of the drive where it
names none. Its quarantine SHALL keep each approval that the gate
counted whole: its entry, its approver, when, and its signature. Until
then it SHALL wait, and on a host that reads no approvals every such
test SHALL wait.

#### Scenario: An approval quarantines the test

- **WHEN** the list's policy is manual with `approvers = ["member-7f3a"]`, and `member-7f3a` approves the entry of `app:test` `app::cli::a_refund_is_refused`
- **THEN** the next round quarantines the test, keeping `member-7f3a`'s approval with its time and signature

#### Scenario: An approval by someone else

- **WHEN** the same entry is approved by `member-91c2` alone
- **THEN** the test stays found flaky and waits

#### Scenario: Only the approvals the gate counts are kept

- **WHEN** the list's policy is manual with `approvers = ["member-7f3a"]`, and both `member-91c2` and `member-7f3a` approve the entry
- **THEN** the next round quarantines the test, keeping `member-7f3a`'s approval alone
