# submission-numbers Specification

## Purpose

Gives each submission a number that a person can say, from one count for
each repository in a drive, and refuses a number that names two.

## Requirements

### Requirement: One count for the branches with a remote

The branches of a repository that have a remote SHALL share one count of
numbers in a store. Its first number SHALL come after the highest that a
landing commit of its remote names, that an older sluice recorded of a
submission on this host, or that an outcome was told of there. No
command SHALL set a count. No host SHALL number a branch with a remote
from a count beside the store's.

#### Scenario: A new store

- **WHEN** a repository's landings name numbers up to `#330`, and its
  store is new
- **THEN** the first submission is `#331`

#### Scenario: Two hosts submit at once

- **WHEN** two hosts submit to two branches of one repository
- **THEN** the two submissions have two numbers

### Requirement: A branch with no remote counts apart

A branch with no remote SHALL belong to one host and hold the id of that
host's store in its key. It SHALL count apart, and no other host SHALL
write it.

#### Scenario: Two clones

- **WHEN** two hosts each have a branch `try` with no remote
- **THEN** each has its own `#1`, and neither writes the other's

### Requirement: A number is read in the drive that the command names

A number SHALL be read in the drive that the command names, and in no
other.

#### Scenario: Two drives

- **WHEN** a repository's older drive holds `#5`, and the command names
  the new one
- **THEN** the command finds no `#5`

### Requirement: A number on two branches names neither alone

Where two branches hold a number, it SHALL name neither alone: sluice
SHALL refuse it and name each branch. An act SHALL take a branch for a
number only where its worktree submitted the number on that branch alone
and sluice read every branch. A submit's answer SHALL give the wait with
its branch.

#### Scenario: Two branches hold it

- **WHEN** `main` and `try` each hold `#1`, and `sluice status 1` is
  asked
- **THEN** it is refused, and names both branches

#### Scenario: The answer of a submit

- **WHEN** a submission to `main` gets `#7`
- **THEN** the answer gives the wait for `#7` with `main` in it
