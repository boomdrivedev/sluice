## MODIFIED Requirements

### Requirement: A wait where no files are checked out reads as a worktree on its branch

A wait or a waiting submit run in a folder with no files checked out, a
bare repository or a git directory, SHALL read whose its submission is
as the worktree on the branch the folder's `HEAD` names would, reading
neither the folder's files nor `HEAD`'s commit, and SHALL hand over what
that worktree's wait would, and nothing else. It SHALL NOT fail, nor
say an outcome stays owed, because no files are checked out (2, 51;
record 0099).

#### Scenario: Another worktree's landing read in the git directory

- **WHEN** submission 12 from worktree branch `unit-a` landed and is
  owed, and `sluice wait 12` runs in the repository's git directory,
  whose `HEAD` names `main`
- **THEN** it reports 12 landed and exits 0, says nothing of 12 owed, of
  `git status` or of files checked out, and records nothing; `sluice
  inbox` in `unit-a`'s worktree then hands it over

#### Scenario: The git directory's own landing

- **WHEN** submission 12 from worktree branch `unit-a` landed and is
  owed, and `sluice wait 12` runs with `SLUICE_AGENT` `agent-a` and no
  multiplexer in `unit-a`'s own git directory, which has no files
  checked out and whose `HEAD` names `unit-a`
- **THEN** it reports 12 landed, 12's `delivery` holds a hand-over by
  `wait`, and the host's log says 12's hand-over by `wait` reached
  `agent-a`

#### Scenario: A HEAD whose branch has no commit

- **WHEN** submission 12 landed, and `sluice wait 12` runs in a folder
  with no files checked out whose `HEAD` names a branch with no commit
- **THEN** it reports 12 landed and exits 0, says nothing of what it
  could not read, and records nothing

### Requirement: A hand-over is recorded on its carrier's word and confirms nothing

A hand-over SHALL be committed as a `v4.Handover` in its delivery's
store by `weir-delivery`'s `deliver` only when a carrier handed the
outcome over, by its way: `notice` (herdr took the prompt),
`pull-request` (the driver posted it), `inbox` or `wait`. It SHALL leave
the outcome owed unless its call says its reader confirms on receipt.
An outcome not handed over SHALL stay owed with none, and one `pending`
line in the branch's log saying why in the carrier's words (51; weir
103, 109).

#### Scenario: A notice taken into the pane

- **WHEN** herdr takes the prompt for submission 12 into pane `w1:p2`
- **THEN** 12's `delivery` is `owed`, with one hand-over by `notice`,
  and the host's log says 12's hand-over by `notice` reached `w1:p2`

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

### Requirement: The log says where each hand-over reached

`sluice host` SHALL say each hand-over on its log as one line naming
the repository, the branch, the submission, the key, the way and where
it reached, the pane, the request, the path or the agent; and each
confirmation as one line naming the submission, the key, the reader and
who confirmed it. The branch's log SHALL hold neither, and no store
SHALL hold where a hand-over reached.

#### Scenario: A collect outside any multiplexer

- **WHEN** `sluice inbox` runs with no multiplexer in worktree
  `/w/unit-a` and hands over submission 12's landing
- **THEN** the host's log holds a line naming #12, `12:landed`, `inbox`
  and `/w/unit-a`, `main`'s log holds no `handed` line, and no event of
  the store holds `/w/unit-a`

### Requirement: A pull request's post confirms on receipt

The pull request driver's post of an outcome on its request SHALL be a
hand-over by `pull-request` that confirms on receipt: the hand-over and
the request's confirmation SHALL be committed to the delivery's store
as one act, since the request keeps the post for whoever reads it (51,
C.5).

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
outcome owed. With `--confirm`, the call SHALL commit the reader's
confirmation with the hand-over as one act. `wt submit` SHALL do so for
a landing whose worktree it removes, since the worktree goes with it.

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
