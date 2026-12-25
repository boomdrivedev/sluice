## Purpose

Frees the name of a branch that an ended piece of work still holds, with
every commit of it kept.

## ADDED Requirements

### Requirement: A taken name is freed by moving the old branch aside

Where a new branch needs a name that a branch of ended work still holds,
sluice SHALL move the old branch aside, on the host and on the remote,
with every commit on it. It SHALL say the name that the old branch now
has.

#### Scenario: A name used again

- **WHEN** `bolt/x` ended last month and its branch is still there, and
  a new `bolt/x` is made
- **THEN** the old branch stands under another name at the same commit,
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
branch aside, in words and in the JSON answer, so that flume's refusal
can give it too.

#### Scenario: From flume

- **WHEN** flume asks sluice for a branch whose name is taken
- **THEN** the answer names the command, and flume's refusal repeats it
