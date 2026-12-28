# Spec Delta

## ADDED Requirements

### Requirement: A pass of a check that makes files counts only where its run pushed

On a branch that pushes its runs' files, a pass SHALL prove a check that
makes files only where it names its files and the branch's records say that
its run pushed them and its signed result. Otherwise the check SHALL run,
with no saved answer of the task runner
(`a-run-ends-with-the-push-of-its-cache-entries@76a42a521111`, point 3).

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
