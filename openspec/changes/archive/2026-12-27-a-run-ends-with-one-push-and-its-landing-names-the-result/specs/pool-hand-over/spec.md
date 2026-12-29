# Spec Delta

## ADDED Requirements

### Requirement: The sign job pushes what it signed

`sluice job sign` SHALL push nothing, and SHALL leave the files that the
statement names in one folder. `sluice job bundle` SHALL take the signed
bundle and that folder, hold each file to its digest in the statement, and
then run the push of the workflow's own commit. Where the statement names
files, that commit names a push and no folder is given, it SHALL fail.

#### Scenario: The order

- **WHEN** a sign job of a run that made one file runs its two commands
- **THEN** nothing is pushed until the bundle is there, and the folder that
  is pushed holds the file and the bundle as `signed-result.json`

#### Scenario: A file that changed after the signing

- **WHEN** a file in the folder does not have the digest that the statement
  gives it
- **THEN** nothing is pushed, and the job fails naming the file

#### Scenario: An action that gives no folder

- **WHEN** `sluice job bundle` runs with no `--files` for a run that made
  a file, and the policy at `GITHUB_SHA` names a push
- **THEN** it fails and says to give `--files`, and nothing is handed over

## MODIFIED Requirements

### Requirement: Only a whole run is signed

A signer SHALL sign only once each step of the run succeeded, and SHALL
hand the result over only once its push did. A step or a push that failed
SHALL void the run: its claim lapses and the run opens again. A check that failed
SHALL be a result. It SHALL fail no step, and SHALL be signed as a fail.
A run whose checks could not start SHALL be signed as one that did not
start, with the step and its words and no result.

#### Scenario: A step fails

- **WHEN** a step that the repository added to the run job fails
- **THEN** nothing is signed, and the run opens again with nobody blamed

#### Scenario: The push fails

- **WHEN** the push of the sign job exits 1
- **THEN** the job fails with what the command said, no `sluice-signed` is
  left, and the run opens again

#### Scenario: A check fails

- **WHEN** `a:test` fails in the run job
- **THEN** the step succeeds, and the fail is signed

#### Scenario: The setup cannot be installed

- **WHEN** the run job cannot install the tree's setup
- **THEN** the signed result says so with the step's words, holds no
  result of a check, and blames nobody
