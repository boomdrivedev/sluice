# landing-subject Specification

## Purpose
Lets a submitter name what lands, in one line of their own words, so
the landing commit names the work by that subject, or by its last
commit's first line where none was given, whether or not the branch
takes pull requests (23).

## Requirements

### Requirement: A landing commit names the work by its subject
A submission SHALL keep the subject its submit gave, in the branch's
records. Its landing commit SHALL name its work, the `{from}` of the
policy's `[landing] subject`, by that subject. The default form puts `chore(land): #<id>`
before that name, unless the subject is a Conventional Commit.
`Sluice-From` SHALL still name the agent and the branch. A subject on a
branch that takes no pull requests is neither refused nor lost (23).

#### Scenario: A subject on a branch with no pull requests
- **WHEN** an agent on `unit/review` runs `sluice submit bolt/x --subject "Batch review cards"`, `bolt/x` has no `pull_requests` and the default `[landing] subject`, and the submission lands
- **THEN** the submit printed no warning about its subject, and the landing commit's first line is `chore(land): #<id> Batch review cards` and its trailers hold `Sluice-From: <agent> (unit/review)`

#### Scenario: A policy's own landing subject
- **WHEN** `bolt/x`'s policy sets `[landing] subject = "land {from} on {to}"` and a submission given `--subject "Batch review cards"` lands
- **THEN** the landing commit's first line is `land Batch review cards on bolt/x`

#### Scenario: A submission from before subjects were kept
- **WHEN** a submission recorded with no subject field lands
- **THEN** its landing commit is named by its branch, and the record is read as before

### Requirement: A submission with no subject takes its last commit's first line
A worktree's submission whose submit gave no subject SHALL keep the first
line of its head's message as its subject, on one line and cut as a given
one is. Where that line is empty or cannot be read, and for a branch
that sluice lands on, the submission SHALL have no subject, and the
submitted branch SHALL name it. A given subject SHALL stay as it was
given.

#### Scenario: No subject
- **WHEN** an agent on `unit/review`, whose last commit's message begins `Review the cards in one batch`, runs `sluice submit bolt/x` twice with no subject, and the submission lands
- **THEN** both submits are one submission, `sluice status bolt/x` names it by that line, and the landing commit's first line is `chore(land): #<id> Review the cards in one batch` (`with_no_subject_a_submission_is_titled_by_its_last_commit` in `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: No first line
- **WHEN** the last commit's message has an empty first line
- **THEN** the landing commit's first line is `chore(land): #<id> unit/review`

### Requirement: A submission taken from a pull request keeps its title
A submission sluice takes from a pull request SHALL keep the request's
title as its subject, so its landing commit names the request's work
by its title (23, 118, 120).

#### Scenario: A request sluice opened with a subject
- **WHEN** an agent's `sluice submit main --subject "Batch review cards"` opened a pull request from `unit/review`, `main` has `pull_requests`, and the request is taken and lands
- **THEN** the landing commit's first line is `chore(land): #<id> Batch review cards` and its trailers still name the request's place, `pull/<n>`

#### Scenario: A request a person opened
- **WHEN** a person opened a pull request titled `Review cards, first pass` and it is taken and lands
- **THEN** the landing commit's first line is `chore(land): #<id> Review cards, first pass`

#### Scenario: A request titled by a Conventional Commit
- **WHEN** a person opened a pull request titled `feat: batch review cards` and it is taken and lands
- **THEN** the landing commit's first line is `feat: batch review cards`, and its `Sluice-Submission` trailer holds the submission's number

### Requirement: A Conventional Commit subject is the landing's first line whole
Under the default `[landing] subject`, written out in the policy or not,
a subject in the form of a Conventional Commit SHALL be the landing
commit's first line whole. The form is a type of letters in either case,
a scope in parentheses or none, `!` or none, a colon, a space and a
description. The submission's number is then in the `Sluice-Submission`
trailer. A policy's own form SHALL hold for every subject.

#### Scenario: A feature
- **WHEN** an agent runs `sluice submit bolt/x --subject "feat: a place keeps its launch"`, `bolt/x`'s policy sets no `[landing] subject`, and the submission lands as `<id>`
- **THEN** the landing commit's first line is `feat: a place keeps its launch`, and its last paragraph holds `Sluice-Submission: <id>`

#### Scenario: A scope and a breaking change
- **WHEN** submissions given the subjects `fix(gate): count each run once` and `feat(cli)!: exec takes a branch` land
- **THEN** each landing commit's first line is its subject whole

#### Scenario: A subject that only looks like one
- **WHEN** submissions given the subjects `Review cards: first pass`, `feat:no space`, `feat(): no scope` and `Revert "feat: a place keeps its launch"` land
- **THEN** each landing commit's first line is `chore(land): #<id>`, a space and its subject

#### Scenario: A landing beside the queue
- **WHEN** a submission given the subject `docs: guide the reader` lands beside the queue
- **THEN** the landing commit's first line is `docs: guide the reader`

#### Scenario: A policy that writes the default out
- **WHEN** `bolt/x`'s policy sets `[landing] subject = "chore(land): #{id} {from}"` and a submission given the subject `feat: a place keeps its launch` lands
- **THEN** the landing commit's first line is `feat: a place keeps its launch`

#### Scenario: A policy's own form
- **WHEN** `bolt/x`'s policy sets `[landing] subject = "land {from} on {to}"` and a submission given the subject `feat: a place keeps its launch` lands
- **THEN** the landing commit's first line is `land feat: a place keeps its launch on bolt/x`

### Requirement: No line of a subject counts as a landing's trailer
A landing commit's first line SHALL be one line, each run of line breaks
or other control characters in the recorded subject read as one space.
sluice's trailers SHALL be the message's last paragraph, after every word
of the subject, so a reader by git's trailer rules reads one
`Sluice-Submission`, the submission's own number.

#### Scenario: A subject that reads as the trailer
- **WHEN** submission 7, given the subject `Sluice-Submission: 99`, lands under the default form
- **THEN** the landing commit's first line is `chore(land): #7 Sluice-Submission: 99`, and `git log -1 --format='%(trailers:key=Sluice-Submission,valueonly)'` on it prints `7` alone

#### Scenario: A recorded subject with line breaks
- **WHEN** submission 7, recorded with the subject `feat: a place keeps its launch`, a blank line and `Sluice-Submission: 99`, lands under the default form
- **THEN** the landing commit's first line is `feat: a place keeps its launch Sluice-Submission: 99`, and the same `git log` prints `7` alone
