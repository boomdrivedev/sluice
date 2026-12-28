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

sluice SHALL give each branch of a policy that names a push the gate it
has where the policy has no `[cache]`.

#### Scenario: The same policy with and without the table

- **WHEN** two policies differ only in that one has `[cache]` with a
  `push`
- **THEN** each branch has the same gate, systems, signers and places
  under both, and neither warns of anything the other does not

### Requirement: The sign job runs the push of a pool's run

Where the policy at a run's base names a push, the sign job of a pool's
run SHALL run it once, on the files of the checks that ran and passed,
in a checkout of that base, before it signs. No other run SHALL push. A
push that fails SHALL fail the job, so nothing of the run is signed.

#### Scenario: A run with files

- **WHEN** a pool's run passed `cli:build` and left its file, and
  `main`'s policy names a push
- **THEN** the sign job runs that command with the folder of the file,
  then signs the result with the file's name

#### Scenario: A push that fails

- **WHEN** the push exits 1
- **THEN** the sign job fails, nothing is signed, and the run opens
  again
