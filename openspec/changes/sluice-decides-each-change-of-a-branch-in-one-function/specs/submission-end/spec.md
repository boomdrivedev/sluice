## Purpose

Says when a submission is finished and what its submitter can still do
with it, so that finished work leaves the queue and unfinished work
never gets lost there.

## ADDED Requirements

### Requirement: A landed or withdrawn submission is finished

A landed or withdrawn submission SHALL be finished. sluice SHALL refuse
to amend or withdraw it, and say how it ended.

#### Scenario: A withdrawal after a landing

- **WHEN** `#1` has landed, and its submitter withdraws it
- **THEN** the command is refused, and says that `#1` landed and as
  which commit

### Requirement: A finished submission leaves the live rows

A finished submission SHALL leave the live rows once no combination and
no landing names it and its delivery is recorded. One recent row SHALL
stay for it, with its times.

#### Scenario: A landing whose delivery is not recorded

- **WHEN** `#1` landed, and its delivery is not recorded yet
- **THEN** `#1` is still among the live rows

#### Scenario: After the delivery

- **WHEN** the delivery is recorded and nothing names `#1`
- **THEN** `#1` has one recent row, with when it was submitted, tested
  and landed

### Requirement: A blamed or conflicting submission stays its submitter's

A blamed or conflicting submission SHALL not be finished. Its submitter
SHALL be able to withdraw it or replace it.

#### Scenario: A blamed submission is replaced

- **WHEN** `#1` was blamed, and its submitter submits again from the
  same worktree
- **THEN** the new submission replaces `#1` in one decision
