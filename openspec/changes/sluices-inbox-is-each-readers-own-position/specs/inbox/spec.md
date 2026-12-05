# Spec Delta

## MODIFIED Requirements

### Requirement: sluice inbox collects a worktree's pending outcomes

`sluice inbox`, run in a worktree, SHALL hand over every outcome on any
branch, owed or expired, whose reader the worktree reads as and whose
line is after that reader's position on the branch. A reader is its
branch, for a submission it made whose recorded work is its branch and
which names no `from.head`; or `pull/<n>`, for a pull request's opened
from its branch, where that branch is one sluice lands on nowhere. A
submission withdrawn, still queued or under test SHALL NOT be handed
over (51).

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

#### Scenario: An outcome before the reader's position is not delivered

- **WHEN** `unit-a` confirmed `15:landed` on `main`, and submission 12's
  landing on `main`, from `unit-a`, lies before it in `main`'s log
- **THEN** `sluice inbox` in that worktree hands over nothing of 12

### Requirement: With --json, the inbox prints one document of records

With `--json`, `sluice inbox` SHALL print one document holding
`outcomes`, a list, `[]` when nothing is owed, and `unread` only when a
branch could not be read. Each element SHALL be the submission's record
as `sluice wait <id> --json` prints it, with its `delivery` as this run
leaves it, `notice`, the one line, and `position`, the outcome's branch,
home and line.

#### Scenario: Nothing pending

- **WHEN** `sluice inbox --json` runs where nothing is owed
- **THEN** it prints a document whose `outcomes` is `[]`, holds no
  `unread`, and exits 0

#### Scenario: An element gives its position

- **WHEN** submission 12 from `unit-a` landed on `main` in this host's own
  files by the 40th line of `main`'s log, and `sluice inbox --json` runs
  in that worktree
- **THEN** its element holds `position` with `branch` `main`, `home`
  `here` and `line` 40

### Requirement: The JSON document is a contract that only gains fields

Each element of `outcomes` SHALL hold `id`, `branch`, `state`
(`landed`, `failed`, `conflict` or `refused`), `notice`, `delivery`,
`position` and `from`; a landed one `landed_as`; a failed one `result`
(`failed`, or `timed out`) and `failed`, each with its `task` and, where
kept, its `log`; a conflicting one `conflict` with its `paths` and its
`with`; a refused one `refused` (152). A later sluice SHALL keep these
names and meanings, and MAY add fields; `delivered` and `delivered_to`
are gone.

#### Scenario: The JSON document lists the records

- **WHEN** `sluice inbox --json` hands over submission 12's landing on
  `main` as `abc1234`
- **THEN** it prints one document whose `outcomes` holds one element
  with `id` 12, `branch` `main`, `state` `landed`, `landed_as`
  `abc1234`, a `delivery` whose `key` is `12:landed` and whose `handed`
  ends with a hand-over by `inbox`, a `notice` naming `#12` and
  `landed`, a `position` naming `main`, and no `delivered`

#### Scenario: A conflict names its paths

- **WHEN** `sluice inbox --json` hands over submission 14's conflict
  with submission 11 in `src/lib.rs`
- **THEN** its element holds `state` `conflict`, `conflict.paths`
  holding `src/lib.rs`, and `conflict.with` holding submission 11

#### Scenario: A landing the forge refused gives its words

- **WHEN** `sluice inbox --json` hands over the refusal of submission
  1's landing on `main`
- **THEN** its element holds `state` `refused`, `refused` with the
  forge's `words` and its `at`, a `notice` naming `#1` and those words,
  and a `delivery` whose `key` is `1:refused`
  (`a_landing_the_forge_refused_is_told_with_its_words` in
  `crates/sluice/tests/cli.rs`)

### Requirement: Each outcome collected is handed over and stays owed

Each outcome the command prints SHALL be recorded as handed over by
`inbox` to its reader, by one `handed` line of its branch's log, once
its words are written, and SHALL stay owed: the command SHALL hand it
over again each time it runs until its reader's position passes it (51).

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
branch to the last outcome it hands over there, in the same write as
their hand-overs, and print no confirm line, for a caller that keeps
what it is given for readers of its own.

#### Scenario: A caller that keeps its outcomes

- **WHEN** submission 21 from `unit-a` is blamed, and `sluice inbox
  --confirm --json` runs in that worktree, then `sluice inbox --json`
- **THEN** the first gives 21 with `delivery.state` `done` and a
  `confirmed` time, and the second prints `outcomes` `[]`

### Requirement: --new hands over only what no way has handed over

`sluice inbox --new` SHALL hand over only the outcomes after the
positions of the worktree's readers that no `handed` line of their
branch's log names, so a harness that collects on each new outcome hands
over no notice the round pushed and no outcome an earlier collect handed
over.

#### Scenario: A notice already pushed

- **WHEN** the round pushed submission 13's notice into the session's
  pane, and `sluice inbox --new` runs in its worktree
- **THEN** it prints nothing and records nothing

#### Scenario: A new outcome with an older one owed

- **WHEN** `unit-a` is owed submission 12's landing, handed over by an
  earlier `sluice inbox`, and submission 14's blame, handed over by
  nothing, and `sluice inbox --new` runs there
- **THEN** it prints 14's blame alone
