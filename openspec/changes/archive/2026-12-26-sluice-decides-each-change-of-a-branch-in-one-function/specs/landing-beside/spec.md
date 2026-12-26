## ADDED Requirements

### Requirement: A combination stands while git fails for a while

Where git fails to merge the work landed beside a combination with it, the
combination SHALL stand with its runs, land nothing, and be tried again at
each round. Once git has failed so for ten minutes, the combination SHALL be
formed again. A conflict SHALL have it formed again at once.

#### Scenario: A disk that is full for a moment

- **WHEN** work landed beside a combination under test, and git fails to
  merge the two for less than ten minutes
- **THEN** the combination lands with the runs that it has
  (`a_combination_stands_while_git_fails_for_a_while` in
  `crates/sluice-conformance/tests/conformance/beside.rs`)

## MODIFIED Requirements

### Requirement: What never lands beside

A submission SHALL take the queue when its work changes the branch's
`.config/sluice.toml` or a setting the task runner names as its own (its
configuration, the toolchain), when the tree it makes fails the settings
check, when the branch's revision is covered by no result, or by one
whose words and revision the branch's state does not name, or when the
task runner reads every check as affected, as the command runner does.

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

#### Scenario: The reading fails

- **WHEN** the task runner cannot answer its affected reading
- **THEN** the submission takes the queue and the round goes on

#### Scenario: A tree that fails the settings check

- **WHEN** a submission that no required check reads breaks the workflow
  a pool of the policy names
- **THEN** it takes the queue
