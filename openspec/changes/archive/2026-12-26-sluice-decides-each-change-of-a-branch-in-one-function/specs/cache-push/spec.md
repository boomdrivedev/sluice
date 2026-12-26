## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: A policy that names a push gates as one that names none

sluice SHALL give each branch of a policy that names a push the gate it
has where the policy has no `[cache]`.

#### Scenario: The same policy with and without the table

- **WHEN** two policies differ only in that one has `[cache]` with a
  `push`
- **THEN** each branch has the same gate, systems, signers and places
  under both, and neither warns of anything the other does not
