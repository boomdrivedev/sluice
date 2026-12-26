# taken-branch-names Specification

## Purpose

Frees the name of a branch that an ended piece of work still holds, with
every commit of it kept.

## Requirements

### Requirement: A taken name is freed by moving the old branch aside

Where a new branch needs a name that a branch of ended work still holds,
`sluice branch set-aside <branch>` SHALL move the old branch to
`ended/<branch>`, on the host and on the remote, with every commit on
it. Where that name is taken, a number SHALL follow it. The answer SHALL
give the name that the old branch now has.

#### Scenario: A name used again

- **WHEN** `bolt/x` ended last month and its branch is still there, and
  a person sets it aside and makes a new `bolt/x`
- **THEN** the old branch stands as `ended/bolt/x` at the same commit,
  the answer gives that name, and the new `bolt/x` starts at its own
  base

### Requirement: A branch in use is never moved aside

sluice SHALL not move aside a branch that has an open submission, a
worktree or a live lead. It SHALL refuse the name, and say what holds
it.

#### Scenario: Work under way

- **WHEN** `bolt/x` has a submission under test, and a new `bolt/x` is
  asked for
- **THEN** the name is refused, and the refusal names the submission

### Requirement: The refusal of a taken name gives the command

A refusal of a taken name SHALL give the command that moves the old
branch aside, in words and in the JSON answer, so that a tool that asked
can give it too.

#### Scenario: From another tool

- **WHEN** a tool asks sluice with `--json` for a branch whose name is
  taken
- **THEN** the answer holds the command that frees the name in a field
  of its own
