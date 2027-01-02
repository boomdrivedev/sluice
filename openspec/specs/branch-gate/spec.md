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
check. A check that the work's own policy drops, and that no task of its
tree gives, asks for no result.

#### Scenario: Two checks on main

- **WHEN** `.config/sluice.toml` holds `[branches.main]` with
  `require = ["#check-static", "headwater:check"]`
- **THEN** a combination on `main` lands only once both checks pass, as
  a branch whose table listed them under `required` did

#### Scenario: The line of a check

- **WHEN** a submission to `main` is refused for a check that `require`
  lists on line 12
- **THEN** the refusal names line 12 of `.config/sluice.toml`

#### Scenario: A check leaves with its task

- **WHEN** `main` requires `a:test` and `old:test`, and a submission
  removes `old:test` from `require` and from the task runner
- **THEN** it lands once `a:test` passes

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
landed only once as many approvals that the gate counts as it asks for
name its head. Until then it SHALL wait untested, and its wait SHALL
hold no other submission. Once approved, it SHALL take its place in the
queue by priority, then by submission, and land once its required
checks pass.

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

#### Scenario: Its second approval comes

- **WHEN** `main` writes `approvals = 2`, `#4` waits with an approval
  of its head by `member-7f3a`, and an approval of its head by
  `member-91c2`, another of `main`'s approvers, comes
- **THEN** the next round tests `#4`, and `#4` lands once its required
  checks pass

#### Scenario: A submission that sets the policy to auto

- **WHEN** `main`'s policy is `"manual"` and `#6` changes
  `.config/sluice.toml` to `policy = "auto"`
- **THEN** `#6` still waits for an approval of its head, since the gate
  is read from `main`'s current revision

#### Scenario: A submission that lowers the number

- **WHEN** `main` writes `approvals = 2` and `#7`, with one approval of
  its head, changes `.config/sluice.toml` to `approvals = 1`
- **THEN** `#7` still waits for a second approval of its head, since
  the gate is read from `main`'s current revision

### Requirement: An approval counts only for the head it names and an approver of the gate

The gate SHALL count an approval for a submission only where it names
the submission's head and its approver is one of the branch's
`approvers`, or any member where the branch names none. It SHALL count
each approver once, however many approvals of the head they give. A
submission on a new head SHALL wait for approvals of that head,
whatever an earlier head's approvals say.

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

#### Scenario: One approver twice

- **WHEN** `main` writes `approvals = 2`, and two approvals of `#4`'s
  head by `member-7f3a` come
- **THEN** `#4` still waits, having one approval of the two it waits
  for

### Requirement: The gate counts the approvals at each round

Each round of a manual branch SHALL read the approvals of the heads of
its queued submissions and count them against the number of approvals
that the branch's current revision asks for. A submission that no
longer has that many approvals that count, such as one whose approver
the branch's current revision no longer names, SHALL wait again,
untested, and SHALL land nothing.

#### Scenario: An approver removed

- **WHEN** `#4` was approved by `member-7f3a` and is under test, and a
  landing on `main` removes `member-7f3a` from `approvers`
- **THEN** the next round drops `#4`'s combination, and `#4` waits for
  an approval by an approver that `main` names

#### Scenario: The number raised

- **WHEN** `#4` has one approval of its head and is under test, and a
  landing on `main` sets `approvals = 2`
- **THEN** the next round drops `#4`'s combination, and `#4` waits for
  one more approval of its head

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

### Requirement: A submission that nothing could approve is refused

Where nothing reads approvals on a host, a submission to a branch whose
policy is `"manual"` SHALL be refused, by a worktree, by a branch's name
and by a pull request alike, before anything is pushed or opened. The
refusal SHALL say `nothing reads approvals yet, so nothing can land
here`, and name the branch, the line of `.config/sluice.toml` that
`policy` is written on, and who may move the branch past its queue to a
policy that mends it.

#### Scenario: A submission that nothing could approve

- **WHEN** `main`'s policy is `"manual"`, written on line 3, nothing
  reads approvals, and a worktree submits to `main`
- **THEN** the submit exits 2 and says `nothing reads approvals yet, so
  nothing can land here: main's policy is "manual"
  (.config/sluice.toml line 3)` and the way out, and nothing is queued

#### Scenario: A manual branch that takes pull requests

- **WHEN** `main` takes pull requests too
- **THEN** the submit is refused in the same words, the worktree's
  branch is not pushed, and no pull request is opened

### Requirement: The status of a branch that nothing can land on says so

Where nothing reads approvals on a host, `sluice status` of a branch
whose policy is `"manual"` SHALL warn, in the words of the refused
submission, whether or not anything is submitted to it. A submission
that was queued before SHALL wait, and the status SHALL say that this
host reads no approvals.

#### Scenario: The status of a branch that nothing can land on

- **WHEN** `main`'s policy is `"manual"`, nothing is queued on it, and
  nothing reads approvals
- **THEN** `sluice status main` warns that nothing can land there, with
  the policy's line, and its JSON holds the same words under `warnings`

#### Scenario: A submission queued before

- **WHEN** `#4` is queued on `main`, a move past the queue sets its
  policy to `"manual"`, and nothing reads approvals
- **THEN** `#4` waits untested, and `sluice status main` warns that
  nothing can land there and says that this host reads no approvals

### Requirement: The status says which head waits for an approval and by whom

`sluice status` SHALL say of each submission that waits on a branch
that asks for one approval `waits for an approval of <short head> by
one of <approvers>`, or `by a member of the drive` where the branch
names none. Its JSON SHALL list each waiting submission under
`awaiting_approval` with `submission`, `artifact`, the full head,
`approvers`, `approvals`, the number the gate asks for, and
`approved_by`, the approvers it counted.

#### Scenario: A waiting submission's row

- **WHEN** `#4` waits on `main` at head `abc1234…` and `main` names
  `approvers = ["member-7f3a", "member-91c2"]`
- **THEN** `sluice status main` says `#4 waits for an approval of
  abc1234 by one of member-7f3a, member-91c2`, and its JSON holds
  `{"submission": 4, "artifact": "abc1234…", "approvers":
  ["member-7f3a", "member-91c2"], "approvals": 1, "approved_by": []}`
  under `awaiting_approval`

#### Scenario: A waiting submission's JSON with one of two

- **WHEN** `main` names the same approvers and `approvals = 2`, and
  `#4` has an approval by `member-91c2`
- **THEN** the JSON of `sluice status main` holds `"approvals": 2` and
  `"approved_by": ["member-91c2"]` for `#4`

### Requirement: An auto branch reads no approval

A branch whose policy is `"auto"` SHALL land each combination once its
required checks pass, and its rounds SHALL read no approval.

#### Scenario: An auto branch on a host that reads no approvals

- **WHEN** `bolt/a`'s policy is `"auto"` and the host reads no
  approvals
- **THEN** `bolt/a`'s combinations are tested and land as before, and
  `sluice status bolt/a` says nothing of approvals

### Requirement: A branch names the number of approvals it asks for with approvals

A branch's table SHALL name how many approvals its manual gate asks for
with `approvals`, an integer of at least one. A table with no
`approvals` SHALL ask for one. A table whose `approvals` is less than
one SHALL be refused, naming the table and the value.

#### Scenario: Two of three approvers

- **WHEN** `[branches.main]` writes `policy = "manual"`,
  `approvers = ["member-7f3a", "member-91c2", "member-c044"]` and
  `approvals = 2`
- **THEN** a submission to `main` is tested and lands only once two of
  the three approve its head

#### Scenario: No number set

- **WHEN** `[branches.main]` writes `policy = "manual"` and no
  `approvals`
- **THEN** one approval of a submission's head that the gate counts
  lets it be tested and land, as before

#### Scenario: A number less than one

- **WHEN** `[branches.main]` writes `policy = "manual"` and
  `approvals = 0`
- **THEN** sluice refuses the policy, saying that `[branches."main"]
  approvals` is 0 and must be at least 1

### Requirement: A number of approvals larger than the approvers named is refused

A table that names `approvers` and asks for more approvals than the
member ids it names SHALL be refused, naming the table, the number and
how many approvers it names. A member id named twice SHALL count once.
A table that names no approvers SHALL take any number, counted from any
member of the drive.

#### Scenario: Three of two

- **WHEN** `[branches.main]` writes `policy = "manual"`,
  `approvers = ["member-7f3a", "member-91c2"]` and `approvals = 3`
- **THEN** sluice refuses the policy, saying that `[branches."main"]
  approvals` is 3, more than the 2 approvers it names

#### Scenario: An approver named twice

- **WHEN** `[branches.main]` writes `policy = "manual"`,
  `approvers = ["member-7f3a", "member-7f3a"]` and `approvals = 2`
- **THEN** sluice refuses the policy, saying that `[branches."main"]
  approvals` is 2, more than the 1 approver it names

#### Scenario: Any member of the drive

- **WHEN** `[branches.main]` writes `policy = "manual"`, no
  `approvers`, and `approvals = 3`
- **THEN** sluice reads the policy, and a submission to `main` lands
  only once three members of the drive approve its head

### Requirement: A number of approvals on an auto branch is refused

A table whose policy is `"auto"`, written or by default, and that writes
`approvals` SHALL be refused, naming the table and saying that an auto
branch asks for no approval.

#### Scenario: Approvals under auto

- **WHEN** `[branches.main]` writes `policy = "auto"` and
  `approvals = 2`
- **THEN** sluice refuses the policy, saying that `[branches."main"]
  approvals` is 2 but its policy is `"auto"`, which asks for no
  approval

#### Scenario: Approvals with no policy written

- **WHEN** `[branches."bolt/*"]` writes `approvals = 1` and no `policy`
- **THEN** sluice refuses the policy, saying that
  `[branches."bolt/*"] approvals` is 1 but its policy is `"auto"`,
  which asks for no approval

### Requirement: The status says how many approvals a head has and how many more it waits for

Where a branch asks for more than one approval, `sluice status` SHALL
say of each waiting submission `waits for <n> approvals of <short head>
and has <k>, by <approvers counted>: <n - k> more from <approvers not
yet counted>`, with `has none` where it has none, and `from any member
of the drive`, or `from any other member of the drive` once it has one,
where the branch names no approvers.

#### Scenario: One of two

- **WHEN** `main` writes `approvers = ["member-7f3a", "member-91c2",
  "member-c044"]` and `approvals = 2`, and `#4` at head `abc1234…` has
  an approval by `member-7f3a`
- **THEN** `sluice status main` says `#4 waits for 2 approvals of
  abc1234 and has 1, by member-7f3a: 1 more from member-91c2,
  member-c044`

#### Scenario: None yet

- **WHEN** `main` writes the same approvers and `approvals = 2`, and
  `#4` has no approval
- **THEN** `sluice status main` says `#4 waits for 2 approvals of
  abc1234 and has none: 2 more from member-7f3a, member-91c2,
  member-c044`

#### Scenario: Any member of the drive

- **WHEN** `main` names no approvers and writes `approvals = 2`, and
  `#4` has an approval by `member-7f3a`
- **THEN** `sluice status main` says `#4 waits for 2 approvals of
  abc1234 and has 1, by member-7f3a: 1 more from any other member of
  the drive`
