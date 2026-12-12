# branch-gate Specification

## Purpose
A branch's gate as `.config/sluice.toml` spells it, with `require`,
`policy` and `approvers`, and the wait of each submission to a branch
whose policy is manual for an approval of its head.

## Requirements

### Requirement: A branch's table names its required checks with require

A `[branches."<pattern>"]` table SHALL name the checks that must pass
before work lands on its branches with `require`, a list of checks as
the task runner names them. A table with no `require` SHALL require no
check.

#### Scenario: Two checks on main

- **WHEN** `.config/sluice.toml` holds `[branches.main]` with
  `require = ["#check-static", "headwater:check"]`
- **THEN** a combination on `main` lands only once both checks pass, as
  a branch whose table listed them under `required` did

#### Scenario: The line of a check

- **WHEN** a submission to `main` is refused for a check that `require`
  lists on line 12
- **THEN** the refusal names line 12 of `.config/sluice.toml`

### Requirement: A branch's policy is auto or manual

A branch's table SHALL name its promotion policy with `policy`, either
`"auto"` or `"manual"`. A table that writes no `policy` SHALL read as
`"auto"`. A table whose `policy` is any other value SHALL be refused,
naming the table, the value and the two values it may take.

#### Scenario: No policy written

- **WHEN** `[branches."bolt/*"]` writes `require` and no `policy`
- **THEN** a combination on `bolt/a` lands once its required checks
  pass, and no submission to it waits for an approval

#### Scenario: A value it may not take

- **WHEN** `[branches.main]` writes `policy = "held"`
- **THEN** sluice refuses the policy, saying that `[branches."main"]
  policy` is `"held"` and may be `"auto"` or `"manual"`

### Requirement: A branch names its approvers with approvers

A branch's table SHALL name who may approve its manual promotions with
`approvers`, a list of member ids. A table with no `approvers`, or an
empty list, SHALL let any member of the drive approve. An empty member
id SHALL be refused, naming the table. `approvers` under an auto policy
SHALL be read and SHALL change nothing of the branch's landings.

#### Scenario: Approvers named

- **WHEN** `[branches.main]` writes `policy = "manual"` and
  `approvers = ["member-7f3a"]`
- **THEN** only an approval by `member-7f3a` lets a submission to `main`
  land

#### Scenario: Approvers under auto

- **WHEN** `[branches.main]` writes `policy = "auto"` and
  `approvers = ["member-7f3a"]`
- **THEN** sluice reads the policy with no warning, and a combination
  on `main` lands once its required checks pass

#### Scenario: An empty member id

- **WHEN** `[branches.main]` writes `approvers = [""]`
- **THEN** sluice refuses the policy, naming `[branches."main"]
  approvers` and the empty member id

### Requirement: A table that writes required is read as require

A branch's table that writes `required` and no `require` SHALL be read
as if it wrote `require` with the same list, and `sluice status` SHALL
warn that the table spells its required checks `required` and that the
gate's word is `require`. A table that writes both SHALL be refused,
naming the table and both keys.

#### Scenario: A repository's file that writes required

- **WHEN** `[branches.main]` writes `required = ["#check-static"]`
- **THEN** `main` is gated by `#check-static`, and `sluice status main`
  warns that `[branches."main"]` spells its required checks `required`
  and that the gate's word is `require`

#### Scenario: Both keys

- **WHEN** `[branches.main]` writes `require = ["#a"]` and
  `required = ["#b"]`
- **THEN** sluice refuses the policy, naming `[branches."main"]`,
  `require` and `required`

### Requirement: A submission to a manual branch waits for an approval of its head

A submission to a branch whose policy is `"manual"` SHALL be tested and
landed only once an approval that the gate counts names its head. Until
then it SHALL wait untested, and its wait SHALL hold no other
submission. Once approved, it SHALL take its place in the queue by
priority, then by submission, and land once its required checks pass.

#### Scenario: Approved after it was submitted

- **WHEN** `main`'s policy is `"manual"`, `#4` is submitted with no
  approval, then `#5`, and an approval of `#5`'s head comes
- **THEN** `#5` is tested and lands, `#4` waits untested, and no
  combination holds `#4`

#### Scenario: Its approval comes

- **WHEN** `#4` waits on `main` and an approval of its head by one of
  `main`'s approvers comes, with nothing under test
- **THEN** the next round tests `#4`, and `#4` lands once its required
  checks pass

#### Scenario: A submission that sets the policy to auto

- **WHEN** `main`'s policy is `"manual"` and `#6` changes
  `.config/sluice.toml` to `policy = "auto"`
- **THEN** `#6` still waits for an approval of its head, since the gate
  is read from `main`'s current revision

### Requirement: An approval counts only for the head it names and an approver of the gate

The gate SHALL count an approval for a submission only where it names
the submission's head and its approver is one of the branch's
`approvers`, or any member where the branch names none. A submission
on a new head SHALL wait for an approval of that head, whatever an
earlier head's approval says.

#### Scenario: An approval of an earlier head

- **WHEN** `main`'s policy is `"manual"`, an approval names `abc1234`,
  and the work is submitted again at `def5678`
- **THEN** the submission at `def5678` waits for an approval of
  `def5678`

#### Scenario: An approver the gate does not name

- **WHEN** `main` names `approvers = ["member-7f3a"]` and an approval of
  `#4`'s head by `member-91c2` comes
- **THEN** `#4` still waits

#### Scenario: No approvers named

- **WHEN** `main`'s policy is `"manual"`, it names no `approvers`, and
  an approval of `#4`'s head by `member-91c2` comes
- **THEN** `#4` is tested and lands once its required checks pass

### Requirement: The gate counts the approvals at each round

Each round of a manual branch SHALL read the approvals of the heads of
its queued submissions. A submission whose approval no longer counts,
such as one whose approver the branch's current revision no longer
names, SHALL wait again, untested, and SHALL land nothing.

#### Scenario: An approver removed

- **WHEN** `#4` was approved by `member-7f3a` and is under test, and a
  landing on `main` removes `member-7f3a` from `approvers`
- **THEN** the next round drops `#4`'s combination, and `#4` waits for
  an approval by an approver that `main` names

### Requirement: Approvals that cannot be read hold the manual branch's round

When the host cannot read the approvals of a manual branch's queued
heads, that round SHALL start, drop and land nothing on the branch, and
`sluice status` SHALL say why the approvals could not be read. No other
branch's round SHALL be held by it.

#### Scenario: A read that fails

- **WHEN** `main`'s policy is `"manual"`, `#4`'s combination passed,
  and the host's read of the approvals fails
- **THEN** that round lands nothing on `main`, `sluice status main`
  says the approvals could not be read and why, and `bolt/a`'s round
  lands as before

### Requirement: A host that reads no approvals says so

A host whose binding reads no approvals SHALL count none, and every
submission to a manual branch on it SHALL wait. `sluice status` SHALL
say that this host reads no approvals.

#### Scenario: The host reads no approvals

- **WHEN** `main`'s policy is `"manual"`, `#4` is queued, and the host
  reads no approvals
- **THEN** `#4` waits untested, and `sluice status main` says that this
  host reads no approvals

### Requirement: The status says which head waits for an approval and by whom

`sluice status` SHALL say of each submission that waits for an approval
`waits for an approval of <short head> by one of <approvers>`, or `by a
member of the drive` where the branch names none. Its JSON SHALL list
each such submission under `awaiting_approval` with `submission`,
`artifact`, the full head, and `approvers`.

#### Scenario: A waiting submission's row

- **WHEN** `#4` waits on `main` at head `abc1234…` and `main` names
  `approvers = ["member-7f3a", "member-91c2"]`
- **THEN** `sluice status main` says `#4 waits for an approval of
  abc1234 by one of member-7f3a, member-91c2`, and its JSON holds
  `{"submission": 4, "artifact": "abc1234…", "approvers":
  ["member-7f3a", "member-91c2"]}` under `awaiting_approval`

### Requirement: An auto branch reads no approval

A branch whose policy is `"auto"` SHALL land each combination once its
required checks pass, and its rounds SHALL read no approval.

#### Scenario: An auto branch on a host that reads no approvals

- **WHEN** `bolt/a`'s policy is `"auto"` and the host reads no
  approvals
- **THEN** `bolt/a`'s combinations are tested and land as before, and
  `sluice status bolt/a` says nothing of approvals
