# Spec Delta

## ADDED Requirements

### Requirement: A decided outcome is its line of the branch's log

When a round decides a submission landed, blamed or in conflict, or the
forge refuses its landing, the log line that decides it SHALL be its
outcome, under the key `<id>:landed`, `<id>:failed`, `<id>:conflict` or
`<id>:refused`, owed to one reader, the submission's `from.worktree`,
until that reader's position passes it. sluice SHALL record nothing else
for it, and a round that runs again SHALL write no second line deciding
it.

#### Scenario: A landing from a worktree

- **WHEN** submission 12, submitted from worktree branch `unit-a`, lands
  on `main` as `abc1234` on a host with no `[deliveries]` setting, and
  `sluice status 12 --json` runs
- **THEN** its `delivery` holds `key` `12:landed`, `reader` `unit-a`,
  `state` `owed`, `recorded_at` the time of its `landed` line and
  `expires_at` 168 hours after it, and `main`'s state holds no
  `deliveries.jsonl`

#### Scenario: A round stopped after its write runs again

- **WHEN** the step that decided submission 13 blamed stops after
  writing `main`'s state, and `sluice step main` runs again
- **THEN** `main`'s log holds one `blamed` line for 13

### Requirement: An outcome is read from its branch's log wherever the branch is read

A host that reads a branch's records SHALL read each outcome on it, and
each reader's position, from the branch's log, so an outcome decided on
one host is owed and handed over on another that reads the branch.

#### Scenario: A branch whose state is on its remote

- **WHEN** submission 12 from `unit-a` lands on `main`, whose state is
  on its remote, on host A, and `sluice inbox --json` runs in a
  worktree on `unit-a` on host B
- **THEN** host B's inbox gives 12's landing

### Requirement: sluice keeps no deliveries file

sluice SHALL write no `deliveries.jsonl` and SHALL read none. One that an
earlier release left in a branch's state SHALL change nothing that sluice
reads, hands over or shows.

#### Scenario: A deliveries file left by an earlier release

- **WHEN** `main`'s state holds a `deliveries.jsonl` whose line has
  `format` `weir-delivery/2`, and `sluice status main` runs
- **THEN** it shows `main`'s queue and exits 0, naming no
  `deliveries.jsonl`

## MODIFIED Requirements

### Requirement: A pull request's outcome is owed to the request

A submission intake took in from a pull request SHALL have its
outcome's reader be the request as sluice names it, `pull/<n>` (51,
124, C.5).

#### Scenario: A request is blamed

- **WHEN** submission 20, intake's of pull request 41, is blamed for
  `cli:test`, and `sluice status 20 --json` runs
- **THEN** its `delivery` holds `key` `20:failed` and `reader` `pull/41`

### Requirement: A submission by name and a withdrawal record no delivery

The round SHALL owe no reader the outcome of a submission by name,
whatever its outcome, and none for a withdrawal (124; rule core.50).

#### Scenario: A blame by name

- **WHEN** submission 32, `bolt/x` by name, is blamed on `main`
- **THEN** `sluice status 32 --json` gives no `delivery`, and no `sluice
  inbox` hands 32 over

#### Scenario: A resubmission withdraws the earlier

- **WHEN** worktree branch `unit-a` submits again, which withdraws its
  queued submission 14
- **THEN** `sluice status 14 --json` gives no `delivery`, and no `sluice
  inbox` hands 14 over

### Requirement: A resubmission confirms the outcome it withdraws

When a submit from a worktree withdraws that worktree's earlier
submission that was blamed or in conflict, it SHALL move its reader's
position to that submission's outcome in the same write, since the
reader has acted on it by submitting again (5, 67). The branch's log
SHALL hold a `confirmed` line for it whose `by` is `resubmission`.

#### Scenario: A blame resubmitted

- **WHEN** submission 14 from `unit-a` was blamed and is owed, and
  `unit-a` submits again, which withdraws 14
- **THEN** 14's `delivery` is `done` with its `confirmed` time, and
  `main`'s log holds a `confirmed` line for 14 whose `by` is
  `resubmission`

### Requirement: The host sets an outcome's span

The span an outcome is owed before it expires SHALL be the
`[deliveries] expire_after` of the host that reads it, a duration such as
`"168h"` or `"90m"`, and 168 hours where it is unset, counted from the
time of the outcome's line. A value that is not such a duration, or is
under one second, SHALL be refused naming `[deliveries] expire_after`.

#### Scenario: A day's span

- **WHEN** the host's settings hold `[deliveries]` with `expire_after =
  "24h"`, and submission 12 lands
- **THEN** its delivery's `expires_at` is 24 hours after its
  `recorded_at`

#### Scenario: A span that does not read

- **WHEN** the host's settings hold `expire_after = "a week"`
- **THEN** sluice refuses its settings, naming `[deliveries]
  expire_after`

## REMOVED Requirements

### Requirement: A decided outcome is recorded once as a delivery

**Reason**: An outcome is the line of the branch's log that decides it,
and sluice keeps no weir delivery for it
(`a-reader-keeps-its-own-position@d51065348f25`).

**Migration**: Read an outcome by `sluice inbox`, by `sluice outcomes
--after <position>`, or in the `delivery` of `sluice status <id>
--json`, whose fields are kept.

### Requirement: The deliveries are kept among the branch's live state

**Reason**: sluice keeps no `deliveries.jsonl`; the branch's log holds
every outcome and every confirmation.

**Migration**: None for a reader: every read gives what it gave. An
earlier release's `deliveries.jsonl` is left unread, and an operator may
remove it.

### Requirement: The branch's store passes weir's pack

**Reason**: sluice no longer keeps weir deliveries, so weir's delivery
cases no longer apply to it.

**Migration**: None.

### Requirement: Only a done delivery leaves the branch's state

**Reason**: Nothing is kept for an outcome beyond the lines of the log,
which never leave it (`a-log-line-never-changes-once-written@9b13cba4381b`).

**Migration**: None: a finished submission's `delivery` is given whole.
