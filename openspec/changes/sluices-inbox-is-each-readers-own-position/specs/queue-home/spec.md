# Spec Delta

## ADDED Requirements

### Requirement: A carry takes each carried outcome and its confirmations

A carry SHALL write, in the new home's log of the branch, the line that
decides each carried submission's outcome and each `confirmed` line
naming it, so positions read on the new home hand over what was owed
there and nothing that was confirmed. A carry SHALL carry no deliveries.

#### Scenario: A carried blame stays owed

- **WHEN** #53 from worktree branch `unit-c` was blamed on `bolt/x` in this host's own files, `unit-c` has not confirmed it, and the queue is carried to origin
- **THEN** `sluice inbox` in `unit-c`'s worktree hands over #53's blame, its `position` naming `bolt/x` in `origin`

#### Scenario: A carried blame already confirmed stays confirmed

- **WHEN** #53 from `unit-c` was blamed on `bolt/x`, `unit-c` confirmed `53:failed`, and the queue is carried to origin
- **THEN** origin's log of `bolt/x` holds #53's `blamed` line and `unit-c`'s `confirmed` line for it, and `sluice inbox` in `unit-c`'s worktree hands over nothing of 53

## MODIFIED Requirements

### Requirement: A move carries every live submission with its number and state, and closes the old home with a pointer

Once no combination of a moving branch is under test and no landing is
unsettled, the round SHALL carry every live submission to the new home,
each with its number and its state, and write the new home's `home.json`
open, naming the home it came from; then it SHALL close the old home
with a pointer to the new one. A submission whose write meets a closed
home SHALL be written in the home its pointer names (record 0122; 62,
63).

#### Scenario: A host's queue moves to origin

- **WHEN** submissions #52 queued and #53 blamed are live on `bolt/x` in this host's own files, a move to origin is written, and no combination is under test
- **THEN** origin's state of `bolt/x` holds #52 queued and #53 blamed under those numbers, origin's next number is past 53, the host's own `home.json` of `bolt/x` is closed naming origin, and the round logs `carried` naming both numbers

#### Scenario: A submit racing the carry

- **WHEN** a submit read `bolt/x`'s home in this host's own files as moving, and the carry closed it before the submit's write
- **THEN** the submit's write is refused there and written on origin, and the submission is queued on origin
