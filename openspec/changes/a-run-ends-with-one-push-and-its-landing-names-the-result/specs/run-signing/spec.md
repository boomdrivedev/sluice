# Spec Delta

## ADDED Requirements

### Requirement: A signed run says nothing of the push
A signed run SHALL say nothing of a push, which comes after the signature.
A run that has `pushed` SHALL count for nothing. A result that names a
file SHALL name it whether or not the policy names a push
(`a-run-ends-with-the-push-of-its-cache-entries@76a42a521111`, point 4).

#### Scenario: A run that made a file
- **WHEN** a run's `cli:build` passed and left a file, on a branch whose policy names no push
- **THEN** its signed result names the file with its digest, and has no `pushed`

#### Scenario: A statement that says pushed
- **WHEN** a signed run has `pushed`, `true` or `false`
- **THEN** the run counts for nothing, and the warning says that a signed run says nothing of its push

### Requirement: A signed result has one stored form
sluice SHALL write a signed result in one form: JSON with the keys of
each object sorted and no space between its parts, the whole bundle of a
forge's signer, and the envelope of a host's. What a push writes and what
the records give back SHALL be the same bytes.

#### Scenario: A host's result, from its record
- **WHEN** a host signed a run, pushed it, and another host writes the result again from the records
- **THEN** both are the same bytes

#### Scenario: A bundle that the action wrote with other spacing
- **WHEN** the bundle of a sign job has its keys in another order and spaces between them
- **THEN** the push writes it in the one form, and the lead writes the same bytes from its record

### Requirement: The results that name files are in one signed result
Where a run's results take more than one statement, those that name files
SHALL be in the first, and the push SHALL write that one alone. Where they
do not fit in one statement, the run SHALL be lost, naming the size and
the bound.

#### Scenario: A run of two statements
- **WHEN** a host's run has 900,000 bytes of results, of which `cli:build` alone names a file
- **THEN** the push writes the one signed result that holds `cli:build`, and the records hold each of them

## MODIFIED Requirements

### Requirement: A run counts the same whether or not it names its files

On a branch that does not push its runs' files, sluice SHALL count each
result of a signed run that names files as it counts the same result in
the same run with no `files`, whether the run pushed them or not. On every
branch it SHALL count so each result of a check that makes no file.

#### Scenario: A run that names files

- **WHEN** a signer `main` trusts signed a run whose `cli:build` passed
  and names its file, whose `cli:lint` passed, whose
  `cli:test` failed and whose `site:archive` was replayed
- **THEN** a host reads the four results, each with the check, key,
  outcome, system, executor, limits and signer it reads from the same
  run signed with no files

#### Scenario: Files that were not pushed

- **WHEN** the record says that the same run pushed nothing
- **THEN** a host reads the same four results

#### Scenario: A pool's run that names files

- **WHEN** the lead records a pool's signed run that names its files,
  under the claim that holds the run
- **THEN** the run ends with the outcomes the signed run holds, and its
  bundle is kept byte for byte

#### Scenario: A run that names no files

- **WHEN** a host reads a signed run with no `files`
- **THEN** it reads its results as those of any run

## REMOVED Requirements

### Requirement: A signed run says whether it pushed its files
**Reason**: The signing comes before the push, so the signature cannot say how the push went (`a-run-ends-with-the-push-of-its-cache-entries@76a42a521111`, point 4).
**Migration**: The record of the run says it, `files_pushed` of its end: "The branch's records say whether a run pushed" in `cache-push`.
