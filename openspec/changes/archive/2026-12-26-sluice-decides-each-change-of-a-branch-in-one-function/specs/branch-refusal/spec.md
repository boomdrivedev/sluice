## MODIFIED Requirements

### Requirement: A submission is found past a branch that cannot be read

A lookup by a submission's number SHALL read every branch with state it
can, SHALL pass by a branch whose policy, revision or state it cannot
read, and SHALL answer for a submission one readable branch holds as
when every branch reads, saying nothing of the branch passed by (26;
rule core.11). This holds for `sluice wait <n>`, `sluice status <n>`,
`sluice amend <n>`, `sluice withdraw <n>`, a waiting `sluice submit`
reading its own submission, and a submission whose state moved to its
remote.

#### Scenario: A wait on another branch follows its submission to its verdict

- **GIVEN** submission `<n>` queued on `main`, and `bolt/b`'s state
  cannot be read
- **WHEN** `sluice wait <n> --json` runs
- **THEN** it finds `<n>`, runs `main`'s rounds, and prints `<n>`'s
  record once it lands, exiting 0, as when `bolt/b` reads (S64)

#### Scenario: Status, amend and withdraw find it the same way

- **GIVEN** submission `<n>` queued on `main`, and `bolt/b`'s state
  cannot be read
- **WHEN** `sluice status <n>`, `sluice amend <n> --priority 1` and
  `sluice withdraw <n>` run in turn
- **THEN** each answers for `<n>` as when `bolt/b` reads, and none says
  anything of `bolt/b`

#### Scenario: A branch whose routing is refused stops no wait on another branch

- **GIVEN** a repository with signers and a remote, and the host's own
  ref of `bolt/b` holding a policy this sluice refuses
- **WHEN** `sluice wait <n>` runs on a submission to `main`
- **THEN** it finds `<n>` and follows it to its verdict

### Requirement: The branches are listed when the default branch's policy cannot be read

The list of branches with state SHALL NOT fail because the default
branch's policy cannot be read: it SHALL list this host's own and those
on the remotes this host has read a state from before, the default
branch's refusal SHALL be said wherever that branch is read, and the
list SHALL fail only when the state itself cannot be listed (26).

#### Scenario: A refused main hides no branch this host has read

- **GIVEN** a repository with signers and a remote, which this host has
  read before, and the host's own ref of `main` holding a policy this
  sluice refuses
- **WHEN** `sluice wait <n>` runs on a submission to `bolt/a`
- **THEN** it finds `<n>` and follows it, and `sluice overview` shows
  `main` with its refusal and `bolt/a` whole
