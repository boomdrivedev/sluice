# outside-acts Specification

## Purpose

Runs each merge, test, push and post beside the branch's queue, and
records the begin and the end of each act that others see, so that no
slow call holds a queue and no crash repeats an effect or loses one.

## Requirements

### Requirement: Each act has a begin, an end and a time limit

A push, the start of a pool's job, a check run, a comment and a report
to the forge SHALL each be an act of the record: a begin before it
starts, and an end after it, done, failed, timed out or unknown. A run's
begin SHALL be its claim. Each SHALL have a time limit: a push 15
minutes, a job's start 5 minutes, and a check run, a comment and a
report 2 minutes each. No act SHALL hold its branch's queue while it
runs (`a-call-that-can-wait-never-holds-a-queue@86cf773b3995`).

#### Scenario: A push that hangs

- **WHEN** a push passes its time limit
- **THEN** its end is written as timed out, and the queue has gone on
  meanwhile

#### Scenario: A push

- **WHEN** a landing is pushed
- **THEN** the record holds the push's begin before the remote is
  called, and its end after

#### Scenario: A merge that did not end

- **WHEN** sluice host stops during a merge
- **THEN** the record says nothing of the merge, and it is made again

### Requirement: A merge has no place in the record

A merge changes nothing outside the clone, so it SHALL have no place in
the record, and SHALL be made again where it did not end.

#### Scenario: A stop during a merge

- **WHEN** `sluice host` stops while it merges `#4` for a combination
- **THEN** the record holds nothing of the merge, and the next round
  makes it again

### Requirement: Each try of an act has an id of its own

An act that is made again after its end was recorded SHALL begin as a
new act with a new id. After a restart, an act with a begin and no
recorded end SHALL keep its id. So each id SHALL have one begin and one
end.

#### Scenario: A push made again

- **WHEN** a comment on a pull request fails, its end is recorded, and
  it is made again
- **THEN** the record holds two ids, each with its own begin and its own
  end

#### Scenario: A restart during a push

- **WHEN** sluice host stops during a push and starts again
- **THEN** the record holds one id, with one begin and one end

### Requirement: An act with no end is looked at before anything is done again

Before sluice repeats an act with no recorded end, it SHALL read from
what the act changes whether the act happened. A new lead SHALL find
such an act in the record, and finish it. A run MAY be done twice. A
landing SHALL never be done twice
(`an-act-with-no-recorded-end-is-looked-at-before-it-is-repeated@a7a4a351f5bc`).

#### Scenario: A landing whose end was not written

- **WHEN** a host stops after the remote took its landing, and another
  host takes the lead
- **THEN** the new lead reads the branch, records the landing as landed,
  and pushes nothing

#### Scenario: A comment

- **WHEN** a host stops after it posted a comment on a pull request
- **THEN** the next lead finds the comment there, records the act's end
  and posts none

### Requirement: What is owed is read from the record

What sluice owes SHALL be worked out from the record. An act that is
owed SHALL stay open until the record shows its end. While it is open,
the submitter SHALL be able to withdraw the submission. sluice SHALL
keep no list of what it owes.

#### Scenario: A post the forge refuses for an hour

- **WHEN** a pull request's check run cannot be posted for an hour
- **THEN** it stays owed, and it is posted once the forge takes it, also
  after a restart

#### Scenario: A withdrawal meanwhile

- **WHEN** the submission's owed act has no end
- **THEN** its submitter withdraws the submission

### Requirement: A push names what it was decided on

Each push SHALL name the revision or the ref that it was decided on.
sluice SHALL send a push again only where the remote never judged it, or
refused its credential before it read a ref, and always with the first
push's lease.

#### Scenario: A lease refused

- **WHEN** a landing's push is refused because the branch moved
- **THEN** that push is not sent again, and the landing forms again on
  what the branch holds

#### Scenario: A connection never made

- **WHEN** a push finds no connection
- **THEN** it is sent again with the same lease

### Requirement: A push with no read answer is settled by the branch

Where sluice did not read the answer of a push, it SHALL read the branch
and never push blind. What the remote holds SHALL decide whether the
push happened.

#### Scenario: The answer is lost

- **WHEN** the connection ends after the remote took a landing
- **THEN** sluice reads the branch, finds the landing and records it as
  landed

### Requirement: A landing that the forge refused waits for its submitters

A landing that the forge refused SHALL wait for its submitters, with the
forge's words. It SHALL be pushed again at most once a minute, and each
time only after a read of the branch.

#### Scenario: A rule of the forge's

- **WHEN** the forge refuses the landing of `#1` by a rule of its own
- **THEN** the landing is held with those words, `#1` can be withdrawn,
  and a later push reads the branch first

### Requirement: A read of the remote that failed is recorded once

A read of the remote that sluice could not make SHALL be recorded once
for each cause and host, and so SHALL its end. The record SHALL give the
remote's words, with `[redacted]` for a string shaped like a token. That
step of the queue SHALL form, start and land nothing.

#### Scenario: An hour with no remote

- **WHEN** a host cannot read `main`'s remote for an hour, for one cause
- **THEN** the branch's history holds one line for the refusal and one
  for its end, and nothing was formed meanwhile

#### Scenario: A token in the words

- **WHEN** the remote's words hold a string shaped like a token
- **THEN** the record holds `[redacted]` in its place
