# landing-proof Specification

## Purpose

States what proves a required check at a landing, so that a branch moves
only on results its gate trusts and missing proof never reads as a pass.

## Requirements

### Requirement: The gate is the current revision's

The gate of a landing, its signers and the keys that it lists SHALL be
those of the branch's current revision. They SHALL never be those of
another branch or of an older revision.

#### Scenario: A key that left the policy

- **WHEN** `main` stops listing a key while `#1` is under test, and
  `#1`'s result is signed with it
- **THEN** the landing counts that result as missing

### Requirement: Two things prove a check

A required check SHALL be proven by a result that the gate trusts, or by
the landing's own reading that the change cannot alter the check, and by
nothing else. The landing SHALL never take as proof the combination's
recorded result, nor the record's word that nothing had to run
(`each-required-check-of-a-landing-is-satisfied-by-trusted-results@58d621bb6377`).

#### Scenario: A recorded result alone

- **WHEN** the record says that a combination passed, and no trusted
  result stands behind it
- **THEN** the landing does not land it

### Requirement: The reading counts only from a proven revision

The landing's reading SHALL count only where a result covers the
branch's revision and the combination was tested on that revision. It
SHALL prove a check where it names no task of the check although the
tree gives one. It SHALL prove a tag where it names none of the tasks
that the tree gives the tag, or where it names no required check at all.

#### Scenario: A revision that nothing covers

- **WHEN** someone pushed to `main` past the queue, and `#1` changes
  only a page that no check reads
- **THEN** the reading proves nothing, and `#1`'s combination runs every
  required check

#### Scenario: A tag

- **WHEN** the reading names one task of the tag `#gate`, and no task of
  the tag `#lint`
- **THEN** it proves `#lint`, and not `#gate`

#### Scenario: A tag whose tasks are not known

- **WHEN** the runner cannot say which tasks a tag holds, and the
  reading names one required check
- **THEN** the reading does not prove the tag

### Requirement: A check that no task gives does not pass

A required check that no task of the combination's tree gives SHALL not
pass with no result.

#### Scenario: A task was renamed

- **WHEN** `main` requires `cli:test`, and the combination's tree names
  it `cli:tests`
- **THEN** the landing does not pass `cli:test`

### Requirement: A result proves what it names

A check by name SHALL pass by a trusted result for the combination. A
tag SHALL pass by a trusted result for each task that the combination's
own runs named under it, or by the landing's reading. A task that those
runs never named SHALL weigh nothing.

#### Scenario: A tag with one result missing

- **WHEN** the runs named two tasks under `#gate`, and one has a trusted
  result
- **THEN** `#gate` is not proven

#### Scenario: A task of another test

- **WHEN** an earlier test of the same tree failed a task that these
  runs never named
- **THEN** that fail weighs nothing

### Requirement: The reading clears no fail and no unproven replay

The landing's reading SHALL never clear a fail that a trusted signer
signed. It SHALL never clear a replay that no trusted pass proves.

#### Scenario: A signed fail

- **WHEN** a trusted signer signed a fail of `a:test`, and the reading
  says that the change cannot alter it
- **THEN** `a:test` stays failed

### Requirement: A landing verifies each signature again

On a branch with signers and a remote, the landing SHALL verify each
signature again. Each host SHALL verify a signature from the result, the
policy and the roots in its build. It SHALL ask no service that signs or
that keeps a log of signatures.

#### Scenario: A changed result

- **WHEN** a result was changed after it was signed
- **THEN** the landing counts it as missing

#### Scenario: No network

- **WHEN** the host has no network, and holds the results and their
  bundles
- **THEN** it verifies each signature

### Requirement: A result that the gate does not trust is missing

A result that the gate does not trust SHALL count as missing, and never
as a fail. A result signed with a key that the policy does not list is
such a result. A run that nobody can take SHALL stay open. At the time
limit its combination SHALL be not passed, and nobody SHALL be blamed.

#### Scenario: An unlisted key failed the check

- **WHEN** a fail is signed with a key that the policy does not list
- **THEN** the check is missing, and nobody is blamed for that fail

#### Scenario: A run that nobody takes

- **WHEN** no host or pool may take a run of `main`, and `main`'s time
  limit passes
- **THEN** the combination is not passed, nobody is blamed, and the
  status says why nothing took the run

### Requirement: Of the results, only a trusted fail blames work

Of the results of checks, only a fail that the gate trusts SHALL blame a
submission. A missing result, a result that the gate does not trust and
a run that never began SHALL blame nobody.

#### Scenario: A trusted fail

- **WHEN** `a:test` fails in `#2`'s combination with a trusted result
- **THEN** `#2` is blamed for `a:test`

#### Scenario: A fail that the gate does not trust

- **WHEN** `a:test` fails, and the gate does not trust the result
- **THEN** nobody is blamed for `a:test`, and the check is missing

### Requirement: A result outlives its branch

A result SHALL belong to its check's key and system, and SHALL outlive
its branch and its submission. Only a signer SHALL write under its name.
Nobody SHALL remove or replace a result. No signer SHALL wait for
another signer or for the lead.

#### Scenario: A branch is removed

- **WHEN** `bolt/x` is removed, and `main` asks for the same key on the
  same system
- **THEN** the result still counts for `main`

#### Scenario: Two signers at once

- **WHEN** two signers record results at one moment
- **THEN** both stand, and neither waited

### Requirement: [runs_on] narrows who counts for a check

A check's `[runs_on]` SHALL narrow which of the trusted signers counts
for that check. It SHALL add none.

#### Scenario: A signer of another place

- **WHEN** `[runs_on]` gives `cli:dist` to `forge` alone, and a trusted
  host signed a pass of it
- **THEN** that pass is missing for `cli:dist`

### Requirement: A pass of a check that makes files counts only where its run pushed

On a branch that pushes its runs' files, a pass SHALL prove a check that
makes files only where it names its files and the branch's records say that
its run pushed them and its signed result. Otherwise the check SHALL run,
with no saved answer of the task runner
(`a-run-ends-with-the-push-of-its-cache-entries@f90f88c1f612`, point 3).

#### Scenario: A pass from before the push was named

- **WHEN** `cli:build` passed under its key on a bolt whose policy named no
  push, and the runner answers it from its cache on `main`, whose policy
  names one
- **THEN** a follow-up run holds `cli:build` with no saved answer, and
  `#1` lands once it passed and pushed

#### Scenario: A pass on a branch that pushes nothing

- **WHEN** the policy names no push
- **THEN** the pass counts as any other

### Requirement: A pass of a check that makes files answers for 7 days

On a branch that pushes its runs' files, an earlier pass of a check that
makes files SHALL answer a later combination only where it was signed at
most 7 days ago. sluice SHALL ask that when it reads a run's results, and
again when it writes the landing commit. A check whose pass is too old
SHALL run before the landing, with no saved answer, and blame nobody
(`a-result-belongs-to-its-key-and-its-system@824260cddb62`).

#### Scenario: Eight days

- **WHEN** the runner answers `cli:build` from its cache, and the pass that
  proves it was signed 8 days ago
- **THEN** `cli:build` runs again before `#1` lands

#### Scenario: Old by the landing

- **WHEN** the pass was signed 6 days and 23 hours ago as the run ended,
  and `#1` waits two hours for an approval
- **THEN** `#1` stays in the queue, a run holds `cli:build` with no saved
  answer, and `#1` lands once it passed

#### Scenario: Another check

- **WHEN** the pass that proves `cli:lint`, which makes no file, was signed
  30 days ago
- **THEN** it answers

### Requirement: The reading proves no check whose trailer is missing

The landing's reading SHALL prove no required check that makes files where
the revision that the work lands on has no trailer for it.

#### Scenario: A page on a revision with no trailer

- **WHEN** `#1` changes only a page, and `main`'s newest commit has no
  trailer for `cli:build`
- **THEN** the reading proves `cli:lint` and not `cli:build`, and `#1`
  lands once `cli:build` passed for its combination
