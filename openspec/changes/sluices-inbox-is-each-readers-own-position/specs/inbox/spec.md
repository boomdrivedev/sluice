# Spec Delta

## MODIFIED Requirements

### Requirement: sluice inbox collects a worktree's pending outcomes

`sluice inbox`, run in a worktree, SHALL hand over every delivery on any
branch, owed or expired, that names a reader the worktree reads as and
lies past that reader's position: its branch, for a submission it made
whose recorded work is its branch and which names no `from.head`; or
`pull/<n>`, for a pull request's opened from its branch, where that
branch is one sluice lands on nowhere. A submission withdrawn, still
queued or under test SHALL NOT be handed over (51).

#### Scenario: A restarted session collects a landing it missed

- **WHEN** submission 12, submitted from worktree branch `unit-a` with
  no multiplexer, lands on `main`, and a session then runs `sluice inbox`
  in that worktree
- **THEN** the command hands over submission 12's landing on `main`

#### Scenario: A session that stopped before it acted collects again

- **WHEN** the round pushed submission 12's landing into `unit-a`'s pane,
  the session stopped before it confirmed it, and its next session runs
  `sluice inbox` in that worktree
- **THEN** the command hands over submission 12's landing (S76)

#### Scenario: Another worktree's outcomes are not delivered

- **WHEN** submission 13 from worktree branch `unit-b` is blamed, and
  `sluice inbox` runs in the worktree on branch `unit-a`
- **THEN** the command hands over nothing of submission 13

#### Scenario: Outcomes on several branches are collected together

- **WHEN** worktree branch `unit-a` is owed a landing on `main` and a
  conflict on `bolt/x`
- **THEN** one run of `sluice inbox` in that worktree hands over both

#### Scenario: A failure resubmitted is not delivered

- **WHEN** submission 14 from `unit-a` was blamed, and `unit-a` submitted
  again, which withdrew 14
- **THEN** `sluice inbox` in that worktree hands over nothing of 14

#### Scenario: A submission still under test is not delivered

- **WHEN** submission 15 from `unit-a` is under test
- **THEN** `sluice inbox` in that worktree hands over nothing of 15

#### Scenario: A pull request from the worktree's branch is collected

- **WHEN** worktree branch `unit-a`, which no `[branches]` table names,
  pushed `unit-a` and opened a pull request into `main`, whose
  submission 16 is blamed and still owed to the request because its
  post failed, and `sluice inbox` runs in that worktree
- **THEN** the command hands over submission 16's failure

#### Scenario: A delivery at or before the reader's position is not delivered

- **WHEN** `unit-a` confirmed `15:landed` on `main`, and submission 12's
  landing on `main`, from `unit-a`, lies before it in `main`'s feed
- **THEN** `sluice inbox` in that worktree hands over nothing of 12

### Requirement: Each outcome collected is handed over and stays owed

Each outcome the command prints SHALL be recorded as handed over by
`inbox` to its reader, once its words are written, and SHALL stay owed:
the hand-over SHALL move no position, and the command SHALL hand it over
again each time it runs until its reader's position reaches it (51).

#### Scenario: Collecting twice hands over twice

- **WHEN** `sluice inbox` handed over submission 12's landing, nobody
  confirmed it, and `sluice inbox` runs again in the same worktree
- **THEN** the second run prints 12's landing again, and 12's `delivery`
  holds two hand-overs by `inbox`

#### Scenario: A confirmed outcome is collected no more

- **WHEN** `sluice confirm 12:landed` ran in the worktree, and `sluice
  inbox` then runs there
- **THEN** it prints nothing and exits 0

### Requirement: --confirm confirms what the command hands over

`sluice inbox --confirm` SHALL move each reader's position on each
branch forward to the last delivery it hands over there, in the same
write as their hand-overs, and print no confirm line, for a caller that
keeps what it is given for readers of its own.

#### Scenario: A caller that keeps its outcomes

- **WHEN** submission 21 from `unit-a` is blamed, and `sluice inbox
  --confirm --json` runs in that worktree, then `sluice inbox --json`
- **THEN** the first gives 21 with `delivery.state` `done` and a
  `confirmed` time, and the second prints `outcomes` `[]`

### Requirement: --new hands over only what no way has handed over

`sluice inbox --new` SHALL hand over only the deliveries past the
positions of the worktree's readers that no way has handed to their
reader yet, so a harness that collects on each new outcome hands over no
notice the round pushed and no outcome an earlier collect handed over.

#### Scenario: A notice already pushed

- **WHEN** the round pushed submission 13's notice into the session's
  pane, and `sluice inbox --new` runs in its worktree
- **THEN** it prints nothing and records nothing

#### Scenario: A new outcome with an older one owed

- **WHEN** `unit-a` is owed submission 12's landing, handed over by an
  earlier `sluice inbox`, and submission 14's blame, handed over by
  nothing, and `sluice inbox --new` runs there
- **THEN** it prints 14's blame alone
