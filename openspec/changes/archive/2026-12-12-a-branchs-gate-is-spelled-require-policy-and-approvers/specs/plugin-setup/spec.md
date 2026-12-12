# Spec Delta

## MODIFIED Requirements

### Requirement: The example policies read

Every example policy the plugin ships SHALL parse as a policy sluice
accepts with no warning, SHALL name each branch's required checks with
`require`, and every branch an example with `runner = "moon"` lists
SHALL require at least one check.

#### Scenario: The examples parse

- **WHEN** `cargo test -p sluice-core` runs
- **THEN** `the_plugins_example_policies_read` passes

#### Scenario: An example teaches a branch with no check

- **WHEN** an example policy with `runner = "moon"` lists a branch with
  no `require`
- **THEN** `the_plugins_example_policies_read` fails naming the example
  and the branch

#### Scenario: An example spells the old word

- **WHEN** an example policy writes `required` in a branch's table
- **THEN** `the_plugins_example_policies_read` fails naming the example
  and the warning sluice gives for it

### Requirement: The setup reads the policy back in plain words

After writing or changing `.config/sluice.toml`, and whenever the user
asks what their policy does, the setup skill SHALL read the file back in
plain words: each branch pattern in the order the file lists it, which
branches it matches, and the checks that must pass before work lands
there. It SHALL say that `[tests]` picks how checks run and never which.

#### Scenario: Two patterns under moon

- **WHEN** the skill has written a policy with `runner = "moon"`,
  `[branches."dev/*"] require = ["#check-fast"]` and `[branches.main]
  require = ["#check-fast", "#e2e"]`
- **THEN** its read-back names `dev/*` as every branch whose name starts
  `dev/` gated by the tasks tagged `check-fast`, and `main` gated by the
  tasks tagged `check-fast` and `e2e`

#### Scenario: The command runner

- **WHEN** the policy has `runner = "command"`, `command = "make test"`
  and the branches `dev/*` and `main`
- **THEN** the read-back says `make test` runs in full on every
  submission to both

### Requirement: The read-back says when the checks need moon

When a branch's checks are moon tasks, the read-back SHALL say that every
host running them needs moon 2.6 or later, whether this host has moon
and the repository has a moon workspace, and SHALL say plainly that the
checks cannot run when the repository has no moon workspace.

#### Scenario: moon is not installed

- **WHEN** the policy has `runner = "moon"` and neither the host's
  `PATH`, the policy's `toolchain` shell nor a `.prototools` gives moon
- **THEN** the read-back says the checks are moon tasks and moon is not
  installed on this host

#### Scenario: Required checks under the command runner

- **WHEN** the policy has `runner = "command"` and a branch with
  `require = ["#test"]`
- **THEN** the read-back says `#test` is a moon target that the command
  runner never reads, and that only the command runs

### Requirement: The read-back warns when a branch runs no check

The read-back SHALL warn, before the policy is committed, of every
branch on which no test will run: under the moon runner, one with no
`require` or an empty one, or one whose every required tag no task
carries. The warning SHALL say every submission there lands untested,
and the skill SHALL ask the user to name a check or confirm it.

#### Scenario: A branch with no required

- **WHEN** the policy has `runner = "moon"` and `[branches."dev/*"]` with
  `parallel = 2` and no `require`
- **THEN** the read-back warns that no tests will run on `dev/*` and
  every submission to it lands untested, and asks before committing

#### Scenario: A tag no task carries

- **WHEN** a branch requires `#suite` and `moon query tasks` lists no
  task tagged `suite`
- **THEN** the read-back warns that `#suite` matches no task, so nothing
  runs for it on that branch

## ADDED Requirements

### Requirement: The read-back says when a branch waits for an approval

For a branch whose `policy` is `"manual"`, the read-back SHALL say that
each submission there waits, untested, for an approval of its head by
one of its approvers, naming them, or by any member of the drive where
the table names none. For a table that writes `required`, it SHALL say
that the gate's word is `require` and offer to rename the key.

#### Scenario: A manual branch

- **WHEN** the policy has `[branches.main]` with `policy = "manual"`
  and `approvers = ["member-7f3a"]`
- **THEN** the read-back says each submission to `main` waits for an
  approval of its head by `member-7f3a` before it is tested and lands

#### Scenario: The old word

- **WHEN** the policy's `[branches.main]` writes `required`
- **THEN** the read-back says the gate's word is `require` and offers
  to rename the key before committing
