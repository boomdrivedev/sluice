# landing-signed-results Specification

## Purpose

States what a landing commit says of the signed results that it rests on,
so that a reader finds what a check built from the commit alone, whichever
machine ran the check.

## Requirements

### Requirement: A landing commit names the signed result of each required check that makes files

On a branch that pushes its runs' files, a landing commit SHALL have one
trailer `Sluice-Signed-Result: <check>@<system> sha256:<hash>` for each
required check that makes files, on each system that the policy asks it
on. A check that a tag requires SHALL be named by its own name
(`a-landing-commit-names-the-signed-result-of-each-check-that-makes-files@1ba0b71e8f78`).

#### Scenario: One check on two systems

- **WHEN** `main` requires `cli:build` on `aarch64-darwin` and
  `linux-x64`, both passed for `#1`'s combination, and `#1` lands
- **THEN** its commit has two trailers, `cli:build@aarch64-darwin` and
  `cli:build@linux-x64`, each with the hash of its own signed result

#### Scenario: A check that a tag requires

- **WHEN** `main` requires `#gate`, which holds `cli:build`, which
  declares outputs, and `cli:lint`, which declares none
- **THEN** the commit names `cli:build` and neither `#gate` nor `cli:lint`

#### Scenario: git reads the trailers

- **WHEN** `git log -1 --format='%(trailers:key=Sluice-Signed-Result,valueonly)'`
  reads the landing commit
- **THEN** it prints each value on a line, sorted by check and then system

### Requirement: The hash is of the whole signed result as it was pushed

The hash SHALL be the SHA-256 of the bytes that the push wrote as the
run's signed result, its signature included. Each host SHALL work it out
from the branch's records alone.

#### Scenario: Another host leads

- **WHEN** a host that ran nothing of `#1` leads the branch and lands it
- **THEN** its commit has the hash that the run's own machine pushed under

#### Scenario: A copy with another signature

- **WHEN** two signed results hold one statement and two signatures
- **THEN** their hashes differ

### Requirement: A landing with nothing to name says none

A landing commit SHALL have the one trailer `Sluice-Signed-Result: none`
where the gate that judged it requires no check that makes files, or where
the branch does not push its runs' files. A check that the combination
cannot change SHALL never be a reason for `none`.

#### Scenario: A policy that names no push

- **WHEN** `main`'s policy has no `[cache]`, and `#1` lands on its own
  result
- **THEN** its commit says `none`

#### Scenario: Documents only

- **WHEN** `main` pushes its runs' files, and `#1` changes only a page
- **THEN** its commit names the results that the revision before it names,
  and never says `none`

### Requirement: An earlier entry of a push says that a later one names the results

Where several submissions land on the result of the last one's
combination, each commit before the last SHALL have the one trailer
`Sluice-Signed-Result: later-entry`, on every branch, one that pushes no
files too. The last commit SHALL name the results.

#### Scenario: Three that land on one result

- **WHEN** `#1`, `#2` and `#3` land on the result of `main + #1 + #2 + #3`
- **THEN** the commits of `#1` and `#2` say `later-entry`, and that of
  `#3` names the results

#### Scenario: A branch that pushes no files

- **WHEN** the same happens on a branch whose policy names no push
- **THEN** the commits of `#1` and `#2` say `later-entry`, and that of
  `#3` says `none`

#### Scenario: Each on its own result

- **WHEN** `#1` and `#2` land in one push, each on its own combination's
  result
- **THEN** each commit names the results of its own combination

### Requirement: A trailer names a pass of a run that pushed

A trailer SHALL name only a pass whose run pushed its files and its signed
result, by the branch's records. Where the check ran for the combination,
or an earlier pass answered it, the trailer SHALL name the result that
counted. Of two that count it SHALL name the one that was signed last, and
of two signed in one second the one with the greater hash.

#### Scenario: A saved answer

- **WHEN** `cli:build` passed on the bolt and pushed its file, and the
  runner answers it from its cache for the combination on `main`
- **THEN** the commit on `main` names the signed result of the bolt's run,
  and not that of the run that found the saved answer

#### Scenario: Two passes that count

- **WHEN** two runs of the combination passed `cli:build`, signed at 12:00
  and 12:05
- **THEN** the commit names the one signed at 12:05, on whichever host
  lands it

#### Scenario: A pass that pushed nothing

- **WHEN** the only pass of `cli:build` for its key is an agent's own, by
  `sluice exec`, which pushes nothing
- **THEN** no trailer names it, and the check runs before the landing

### Requirement: A check that the work cannot change keeps its trailer

Where the combination cannot change a required check that makes files, its
commit SHALL have the trailer of the revision that the work lands on, as
that commit has it. For submissions that land on one result, that is the
revision that the branch stood at before them. Work that lands beside the
queue SHALL keep each trailer so.

#### Scenario: Work beside the queue

- **WHEN** `main`'s newest commit names `cli:build`, and a page lands
  beside the queue
- **THEN** the page's commit has the same trailer for `cli:build`

#### Scenario: A result of last month

- **WHEN** the copied trailer names a result that was signed 30 days ago
- **THEN** it is copied, and `cli:build` does not run

#### Scenario: A check that the gate requires no more

- **WHEN** the revision before names `cli:old`, which the gate in force
  does not require
- **THEN** the commit has no trailer for `cli:old`

### Requirement: A missing trailer runs its check

Where the revision that the work lands on has no trailer for a required
check that makes files, each combination on that revision SHALL run the
check, whether or not the combination can change it, and SHALL run no
other check for that reason. A trailer that is in no form of sluice's
SHALL be missing.

#### Scenario: The first landing after the push is named

- **WHEN** `main`'s newest commit says `none`, its policy names a push
  now, and `#1` changes only a page
- **THEN** `#1` takes the queue, its run holds `cli:build` and not
  `cli:lint`, and its commit names `cli:build`'s result

#### Scenario: A commit that sluice did not write

- **WHEN** somebody pushed to `main` past the queue
- **THEN** the next combination runs every required check, and its commit
  names each one that makes files

### Requirement: A pass by --again takes the place of a copied trailer

Where a run by `sluice check --again` passed the check, system and key of
a trailer that would be copied, pushed its files and was signed at most 7
days before the landing, the commit SHALL name the newest such pass. It
SHALL never take the place of a result of the combination itself.

#### Scenario: A repair

- **WHEN** the registry lost `cli:build`'s file, `--again` ran it at
  `main`'s newest commit yesterday, and a page lands
- **THEN** the page's commit names yesterday's result

#### Scenario: A repair of last week

- **WHEN** the run by `--again` was signed 8 days ago
- **THEN** the commit copies the trailer as it is

#### Scenario: Work that changes the check

- **WHEN** `cli:build` ran for the combination itself
- **THEN** the commit names that run's result, whatever `--again` made
