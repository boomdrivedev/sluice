# Spec Delta

## ADDED Requirements

### Requirement: A queued pull request's word is read where it can have gone
A process SHALL read once the word of each queued pull request that it did
not queue, where what the host keeps does not say it. Right before a landing
that rests on approvals is written, sluice SHALL read them again, and SHALL
read nothing for one that a submit offered where `reviews = 0`.

#### Scenario: A landing that rests on an approval
- **WHEN** a queued pull request with `reviews = 1` passed its tests, and nothing of it moved since it was read
- **THEN** its approvals are read once more before the landing is written

#### Scenario: A landing that rests on a submit
- **WHEN** a pull request that a submit offered passed its tests, with `reviews = 0`
- **THEN** it lands with no review read

## MODIFIED Requirements

### Requirement: A pull request is read again only once it moved
A pull request's reviews, other systems' checks, ready marks and comments
SHALL be read again only once its head, its `updated_at`, its draft mark or its
submission's state moved since they were last read, or, for one out of draft
waiting on its conditions or for a word, at each asking. A draft SHALL
be read by the list alone. What was read SHALL be kept in the host's state
(128, 136).

#### Scenario: A waiting pull request that stands
- **WHEN** a pull request out of draft meets every condition, its submission is queued, and main's list is asked for three times with nothing moved
- **THEN** its reviews, checks, timeline and comments were not read again

#### Scenario: A pull request waiting on a check
- **WHEN** a pull request out of draft waits for `qa/approved`, which another system then passes on its head
- **THEN** its checks are read again at the next asking, and the pass submits it

#### Scenario: A draft
- **WHEN** a draft pull request is open into main
- **THEN** each asking reads it from the list alone, and no review, check, timeline or comment of it is read

#### Scenario: A new head
- **WHEN** a pull request's head moves
- **THEN** its reviews and checks are read again at the next asking

#### Scenario: Waiting for a word
- **WHEN** main has three ready pull requests that no submit offered and nobody approved, a bot's among them, and nothing else is open
- **THEN** each asking makes one GraphQL query for the three, and no REST read of any one's reviews, checks or timeline
