## MODIFIED Requirements

### Requirement: sluice inbox collects a worktree's pending outcomes

`sluice inbox`, run in a worktree, SHALL hand over every delivery of
its repository in any store the host keeps, owed or expired, that names
a reader the worktree reads as and lies past that reader's position:
its branch, for a submission it made whose recorded work is its branch
and which names no `from.head`; or `pull/<n>`, for a pull request's
opened from its branch, where that branch is one sluice lands on
nowhere. A submission withdrawn, queued or under test SHALL NOT be
handed over (51).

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

#### Scenario: Outcomes in two drives' stores are collected together

- **WHEN** worktree branch `unit-a` is owed a landing submitted with
  `--drive d1` and a blame submitted with no drive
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
  landing on `main`, from `unit-a`, lies before it in the store
- **THEN** `sluice inbox` in that worktree hands over nothing of 12

#### Scenario: A worktree of another repository with the same branch

- **WHEN** submission 12 from worktree branch `unit-a` of repository
  `o/s` landed with no drive, and `sluice inbox` runs in a worktree on
  branch `unit-a` of repository `o/r` on the same host
- **THEN** the command hands over nothing of `o/s`'s 12

### Requirement: The command and the round never both deliver one outcome

While it reads, prints and records the outcomes of a store, the command
SHALL take that store's deliveries as one act, as the round's push does,
so the round SHALL NOT push a notice for an outcome the command handed
over. A command stopped between printing and recording SHALL leave the
outcome owed with no hand-over by it, to be handed over again under the
same key.

#### Scenario: The round does not push what the command delivered

- **WHEN** submission 12 landed in a herdr pane whose push was refused,
  and `sluice inbox` then hands it over
- **THEN** no later round prompts any pane for submission 12, and its
  `delivery` holds one hand-over, by `inbox`

### Requirement: A folder with no files checked out collects as a worktree on its branch

`sluice inbox` run in a folder with no files checked out, a bare
repository or a git directory, SHALL collect what the worktree on the
branch the folder's `HEAD` names would collect, and nothing else,
reading neither the folder's files nor `HEAD`'s commit. It SHALL say
nothing on stderr because no files are checked out, and exit 0 where
every branch was read. Where `HEAD` names no branch it SHALL collect
nothing (2, 3, 51; record 0099).

#### Scenario: The git directory collects nothing of a worktree's

- **WHEN** submission 13 from worktree branch `unit-a` was blamed and is
  owed, and `sluice inbox --json` runs in the repository's git
  directory, whose `HEAD` names `main`
- **THEN** it prints a document whose `outcomes` is `[]`, says nothing on
  stderr and exits 0, and 13 stays owed with no hand-over

#### Scenario: A git directory collects its branch's own

- **WHEN** submission 13 from worktree branch `unit-a` was blamed and is
  owed, and `sluice inbox --json` runs with `SLUICE_AGENT` `agent-a` and
  no multiplexer in `unit-a`'s own git directory, which has no files
  checked out
- **THEN** its `outcomes` holds 13, handed over by `inbox`, and the
  host's log says 13's hand-over by `inbox` reached `agent-a`

#### Scenario: A HEAD whose branch has no commit

- **WHEN** `sluice inbox --json` runs in a folder with no files checked
  out whose `HEAD` names a branch with no commit, and nothing is owed
  for that branch
- **THEN** it prints a document whose `outcomes` is `[]`, says nothing on
  stderr and exits 0

### Requirement: --confirm confirms what the command hands over

`sluice inbox --confirm` SHALL commit, in each store, each reader's
confirmation of the last delivery it hands over from that store, with
their hand-overs as one act, and print no confirm line, for a caller
that keeps what it is given for readers of its own.

#### Scenario: A caller that keeps its outcomes

- **WHEN** submission 21 from `unit-a` is blamed, and `sluice inbox
  --confirm --json` runs in that worktree, then `sluice inbox --json`
- **THEN** the first gives 21 with `delivery.state` `done` and a
  `confirmed` time, and the second prints `outcomes` `[]`

## ADDED Requirements

### Requirement: A store that cannot be read stops no other

When the store of a drive cannot be read, `sluice inbox` SHALL still
hand over the outcomes of every store it could read, SHALL say on
stderr which store it could not read and why, and SHALL exit 3. Under
`--json`, the document SHALL also hold `unread`, each with the store and
those words.

#### Scenario: One store that does not open

- **WHEN** worktree `unit-a` is owed a landing submitted with no drive,
  and the store of the drive `d1`, which this host keeps, cannot be
  opened
- **THEN** `sluice inbox` hands over the landing, says on stderr that
  `sluice_d1` could not be read and why, and exits 3
