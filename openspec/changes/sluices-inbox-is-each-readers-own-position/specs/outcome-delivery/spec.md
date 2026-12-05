# Spec Delta

## MODIFIED Requirements

### Requirement: An outcome is pushed once

A round SHALL push an outcome at most once: one its carrier refused
SHALL NOT be pushed again by a later round, and none SHALL be pushed for
an outcome already handed to its reader by any way, or that its reader's
position has passed. A round that stopped between a push and its record
MAY push it again under the same key.

#### Scenario: A pending outcome is not pushed again

- **WHEN** the push for submission 15 was refused, and three later
  rounds run on `main`
- **THEN** no later round prompts any pane for submission 15, and the
  log holds one `pending` line for it

#### Scenario: An outcome already delivered is not pushed

- **WHEN** `sluice inbox` in submission 17's worktree handed over its
  landing before the round that would push it
- **THEN** the round prompts no pane for 17, and 17's `delivery` holds
  the one hand-over by `inbox`

#### Scenario: An outcome a confirmation passed is not pushed

- **WHEN** submission 18 from `unit-a` lands on `main`, and before the
  round that would push it `unit-a` confirms a later outcome on `main`
- **THEN** the round prompts no pane for 18

### Requirement: A wait marks nothing that is not its own to deliver

A wait that reports an outcome its reader's position has passed SHALL
report it as it stands and record nothing. A wait on another worktree's
submission, or one that ends undecided, SHALL record no hand-over and
no confirmation.

#### Scenario: A wait on another's submission marks nothing

- **WHEN** `sluice wait 13` runs in worktree `unit-b` and reports
  submission 13, submitted from `unit-a`, failed
- **THEN** 13's `delivery` holds no hand-over by `wait`

#### Scenario: A wait reads an outcome already delivered

- **WHEN** `unit-a` confirmed `12:landed`, and the session then runs
  `sluice wait 12 --json`
- **THEN** it reports 12 landed with its `delivery` as it stood, and
  records nothing

### Requirement: A hand-over is recorded on its carrier's word and confirms nothing

A hand-over SHALL be recorded as one `handed` line of the branch's log
only when a carrier handed the outcome over, by its way: `notice` (herdr
took the prompt), `pull-request` (the driver posted it), `inbox` or
`wait`. It SHALL leave the outcome owed unless its call says its reader
confirms on receipt. An outcome not handed over SHALL stay owed with
none, and one `pending` line in the log saying why in the carrier's
words (51).

#### Scenario: A notice taken into the pane

- **WHEN** herdr takes the prompt for submission 12 into pane `w1:p2`
- **THEN** 12's `delivery` is `owed`, with one hand-over by `notice`,
  and `main`'s log holds a `handed` line for 12 naming `w1:p2`

#### Scenario: A submission outside any multiplexer

- **WHEN** submission 14, which recorded no session, lands
- **THEN** no pane is prompted, 14's `delivery` is `owed` with no
  hand-over, and the branch's log has one `pending` line for 14

#### Scenario: A refused prompt records nothing

- **WHEN** herdr refuses the prompt for submission 15 with `agent is
  blocked`
- **THEN** 15's `delivery` holds no hand-over, and the branch's log has
  one `pending` line for it holding `agent is blocked`

#### Scenario: A session on another host is not prompted from this one

- **WHEN** the round that decides submission 16 runs on a host other
  than the one 16 recorded
- **THEN** no pane is prompted, and 16's `delivery` holds no hand-over

### Requirement: A pull request's post confirms on receipt

The pull request driver's post of an outcome on its request SHALL be a
hand-over by `pull-request` that confirms on receipt: its `handed` line
and a `confirmed` line moving the request's position to the outcome are
written in the same write, since the request keeps the post for whoever
reads it (51, C.5).

#### Scenario: A request's landing is posted

- **WHEN** the pull request driver posts submission 20's landing on
  pull request 41
- **THEN** 20's `delivery` is `done`, its reader `pull/41`, with one
  hand-over by `pull-request` and its confirmation, and `sluice inbox`
  in a worktree on the request's head branch gives nothing of 20

#### Scenario: A post that fails

- **WHEN** the post of submission 21's blame on pull request 42 fails
  and the driver answers that it did not deliver it
- **THEN** 21 stays owed to `pull/42` with no hand-over

### Requirement: A wait hands over its own submission's outcome

When `sluice wait`, a waiting `sluice submit` or `wt submit` reports an
owed landed, failed or conflicting submission whose reader the waiting
worktree reads as (its branch, or the request opened from it), it SHALL
record a hand-over by `wait` once its report is written, and leave the
outcome owed. With `--confirm`, the call SHALL move the reader's position
to the outcome in the same write. `wt submit` SHALL do so for a landing
whose worktree it removes, since the reader's worktree goes with it.

#### Scenario: A waiting submit hands over its landing

- **WHEN** `sluice submit main --json` in worktree `/w/unit-a`, with no
  multiplexer, waits and reports submission 12 landed
- **THEN** 12's `delivery` is `owed` with one hand-over by `wait`, and
  `sluice inbox` in that worktree then hands 12 over again

#### Scenario: A wait that confirms on receipt

- **WHEN** `sluice wait 12 --confirm --json` in worktree `unit-a`
  reports submission 12 landed
- **THEN** 12's `delivery` holds a hand-over by `wait` and `unit-a`'s
  confirmation, and `sluice inbox` in that worktree prints nothing of 12

#### Scenario: wt submit removes a landed worktree

- **WHEN** `wt submit main` in worktree `unit-a` reports submission 12
  landed and removes the worktree
- **THEN** 12's `delivery` holds a hand-over by `wait` and `unit-a`'s
  confirmation

#### Scenario: wt submit reports a blame

- **WHEN** `wt submit main` in worktree `unit-a` reports submission 13
  blamed, and keeps the worktree
- **THEN** 13's `delivery` is `owed` with one hand-over by `wait`
