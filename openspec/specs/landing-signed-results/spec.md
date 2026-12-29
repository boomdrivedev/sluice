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

### Requirement: A result counts by the places of the check that asked for it

A result of a check that a tag holds SHALL count, for a trailer and for a
pass by `--again`, where the places of that tag admit its signer, whatever
the places of the gate's other checks. A check that the gate names itself
SHALL count by its own places.

#### Scenario: Two lists of places that have nothing in common

- **WHEN** `[runs_on]` keeps `#gate`, which holds `cli:build`, to one place
  and `site:archive` to another, and `#1` changes `cli:build`
- **THEN** `#1`'s commit names its own run's result of `cli:build`, and a
  pass of it by `--again` takes the place of a copy
  (`a_tags_check_is_found_by_the_places_of_its_tag` in
  `crates/sluice-conformance/tests/conformance/asked_again.rs`)

### Requirement: A check that the work cannot change keeps its trailer

A combination's commit SHALL copy the trailer of the branch's revision, the
one that the push moves the branch from, only for a check of which no result
counts and which the landing host's own reading says that the change from
that revision to the combination cannot alter
(`each-required-check-of-a-landing-is-satisfied-by-trusted-results@58d621bb6377`).
Work that lands beside the queue SHALL keep each trailer, by the reading
that no required check reads it.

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

### Requirement: A trailer that no reading earned is not copied

That no result of a check counts SHALL never say by itself that the work
cannot change the check. Where the landing host could not read the change,
or where an earlier commit of the same push names another result of the
check, the check SHALL run for the combination before it lands.

#### Scenario: Work that undoes the work ahead of it

- **WHEN** `#1` changes the sources of `cli:build`, `#2` behind it takes
  that change out again, and `#2`'s run, read against the revision before
  both, left `cli:build` out
- **THEN** `#2`'s commit does not name `#1`'s result, in one push with `#1`
  or in a later one: `cli:build` runs for `#2`'s combination, nobody is
  blamed, and the commit names that run's result
  (`work_that_undoes_the_work_ahead_never_names_its_result` in
  `crates/sluice-conformance/tests/conformance/signed_results.rs`)

#### Scenario: The change cannot be read

- **WHEN** the runner fails as the landing host asks it what the change
  alters
- **THEN** no trailer is copied, and the check runs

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

### Requirement: A missing trailer is missing for each check that holds it

Where the policy requires a check that makes files by its name and by a
tag, or by two tags, its missing trailer SHALL be missing for each of
them. None SHALL be read as one that the combination cannot change, and
each run that holds one of them SHALL run the check.

#### Scenario: A name and a tag hold one check

- **WHEN** `main` requires `cli:build` and `#build`, whose one task is
  `cli:build`, its newest commit has no trailer for it, and `#1` changes
  only a page
- **THEN** neither is read as unaffected, and a run that holds `#build`
  alone runs `cli:build`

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
