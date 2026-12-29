# Spec Delta

## MODIFIED Requirements

### Requirement: What never lands beside

A submission SHALL take the queue when its work changes the branch's
`.config/sluice.toml` or a setting the task runner names as its own (its
configuration, the toolchain), when the tree it makes fails the settings
check, when the branch's revision is covered by no result, or by one
whose words and revision the branch's state does not name, when that
revision has no trailer for a required check that makes files, or when the
runner reads every check as affected, as the command runner does.

#### Scenario: The policy

- **WHEN** a submission changes only `.config/sluice.toml`
- **THEN** it takes the queue

#### Scenario: A revision no result covers

- **WHEN** the branch was moved by something other than sluice and a
  submission changes only docs
- **THEN** it takes the queue

#### Scenario: State that names no covering result

- **WHEN** the branch's records say its revision is covered, naming no
  result, and a submission changes only docs
- **THEN** it takes the queue and lands through it, and the next docs
  submission after that landing lands beside, covered by the result at
  that landing

#### Scenario: A runner that reads every check

- **WHEN** the branch's runner is the command runner
- **THEN** no submission lands beside the queue

#### Scenario: A missing trailer

- **WHEN** `main` pushes its runs' files, its newest commit has no trailer
  for `cli:build`, and a submission changes only docs
- **THEN** it takes the queue, and the next docs submission after its
  landing lands beside

#### Scenario: The reading fails

- **WHEN** the task runner cannot answer its affected reading
- **THEN** the submission takes the queue and the round goes on

#### Scenario: A tree that fails the settings check

- **WHEN** a submission that no required check reads breaks the workflow
  a pool of the policy names
- **THEN** it takes the queue
