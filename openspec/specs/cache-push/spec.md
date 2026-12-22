# cache-push Specification

## Purpose
Lets a repository name, in one line of its policy, the command that
pushes the files a run's checks made to the cache, for every branch, on a
host and on a pool alike
(`a-run-ends-with-the-push-of-its-cache-entries@ee8b1cb91132`).

## Requirements

### Requirement: The policy names the push to the cache in [cache]

The policy SHALL accept a table `[cache]` with one key, `push`, the
command that pushes a run's files, a string that holds `{folder}` where
the command takes the folder of those files. A `[cache]` with no `push`,
a `push` that is no string or holds no `{folder}`, and any other key
SHALL be refused, naming `[cache]` and the key.

#### Scenario: A push for every branch

- **WHEN** `.config/sluice.toml` has `[cache]` with
  `push = "scripts/push-cache {folder}"`
- **THEN** the policy reads that command as the repository's push

#### Scenario: A table with no push

- **WHEN** `[cache]` is empty
- **THEN** the policy is refused, and the message names `[cache]` and
  `push`

#### Scenario: A push that takes no folder

- **WHEN** `[cache]` has `push = "scripts/push-cache"`
- **THEN** the policy is refused, and the message names `[cache] push`
  and `{folder}`

#### Scenario: A push that is no string

- **WHEN** `[cache]` has `push = true`, or `push` as a list of words
- **THEN** the policy is refused, and the message names `[cache] push`

#### Scenario: A key it does not take

- **WHEN** `[cache]` has a `push` and `pull = "x"`
- **THEN** the policy is refused, and the message names `[cache]` and
  `pull`

### Requirement: A policy that names a push gates as one that names none

sluice SHALL run no push that a policy names, and SHALL give each branch
of that policy the gate it has where the policy has no `[cache]`.

#### Scenario: The same policy with and without the table

- **WHEN** two policies differ only in that one has `[cache]` with a
  `push`
- **THEN** each branch has the same gate, systems, signers and places
  under both, and neither warns of anything the other does not
