# Spec Delta

## ADDED Requirements

### Requirement: A delivery moves to the finished records with its submission

A delivery SHALL leave the branch's live state in the write that moves
its submission to the finished records, whole, with its hand-overs and
its number, whatever its reader's position, and SHALL be kept among the
branch's finished records, where `sluice inbox`, `sluice outcomes` and a
status read it. A delivery of a submission still live SHALL stay in the
live state.

#### Scenario: A landing nobody confirms

- **WHEN** submission 12 landed, was handed over by `notice`, is
  confirmed by nobody, and a later round moves 12 to the finished state
- **THEN** `main`'s live deliveries hold no record under `12:landed`, and
  `sluice inbox` in `unit-a`'s worktree hands 12's landing over

#### Scenario: A blame stays live

- **WHEN** submission 13 is blamed and not resubmitted, and later rounds
  run on `main`
- **THEN** `main`'s live deliveries still hold 13's delivery

## MODIFIED Requirements

### Requirement: A decided outcome is recorded once as a delivery

When a round decides a submission landed, blamed or in conflict, it
SHALL record in the branch's state one delivery of weir's form by
`weir-delivery`'s `record`, taking the next number in the branch's feed:
key `<id>:landed`, `<id>:failed` or `<id>:conflict`; one reader, the
submission's `from.worktree`; the notice as its message; recorded at the
round's time, expiring after the host's span. A round that runs again
SHALL record nothing more under that key.

#### Scenario: A landing from a worktree

- **WHEN** submission 12, submitted from worktree branch `unit-a`,
  lands on `main` as `abc1234` on a host with no `[deliveries]`
  setting
- **THEN** `main`'s deliveries hold one delivery with key `12:landed`,
  readers `["unit-a"]`, message `[sluice] #12 landed on main as
  abc1234.`, the next number in `main`'s feed, and `expires_at` 168
  hours after its `recorded_at`

#### Scenario: A round stopped after its write runs again

- **WHEN** the step that decided submission 13 blamed stops after
  writing `main`'s state, and `sluice step main` runs again
- **THEN** `main`'s deliveries hold one record under `13:failed`

### Requirement: A resubmission confirms the outcome it withdraws

When a submit from a worktree withdraws that worktree's earlier
submission that was blamed or in conflict, it SHALL move that reader's
position forward to the number of that submission's delivery, in the
same write, since the reader has acted on it by submitting again (5,
67). The branch's log SHALL hold a `confirmed` line for it whose `by` is
`resubmission`.

#### Scenario: A blame resubmitted

- **WHEN** submission 14 from `unit-a` was blamed and is owed, and
  `unit-a` submits again, which withdraws 14
- **THEN** 14's `delivery` is `done` with its `confirmed` time, and
  `main`'s log holds a `confirmed` line for 14 whose `by` is
  `resubmission`

### Requirement: The deliveries are kept among the branch's live state

A branch's deliveries of its live submissions, the positions sluice
holds on it and its feed's next number SHALL be kept in
`deliveries.jsonl` among its live state, each record one JSON object on
its own line as weir spells it, in the order added, read and written
under the branch's lock with the rest of its state (core.11). A line
that does not read SHALL stop the branch's reads, naming
`deliveries.jsonl` and weir's words.

#### Scenario: A branch whose state is on its remote

- **WHEN** submission 12 from `unit-a` lands on `main`, whose state is
  on its remote, on host A, and `sluice inbox --json` runs in a
  worktree on `unit-a` on host B
- **THEN** host B's inbox gives 12's landing

#### Scenario: A line that does not read

- **WHEN** `main`'s `deliveries.jsonl` holds a line whose `format` is
  `weir-delivery/99`
- **THEN** `sluice status main` fails naming `deliveries.jsonl` and
  `format`

## REMOVED Requirements

### Requirement: Only a done delivery leaves the branch's state

**Reason**: Under weir's form a delivery is done only for a reader whose
position sluice holds. A reader with storage of its own keeps its
position, so sluice never learns that its deliveries are done, and they
would stay in the live state for good.

**Migration**: A delivery moves to the finished records with its
submission ("A delivery moves to the finished records with its
submission"), where every read still finds it.
