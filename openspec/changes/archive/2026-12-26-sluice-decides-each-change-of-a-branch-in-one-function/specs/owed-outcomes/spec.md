## MODIFIED Requirements

### Requirement: A branch's status shows what is owed

`sluice status <branch>` SHALL show, after its queue, an `OWED` section
of each reader with a delivery of the branch past that reader's position
for the host that made it in the delivery's store, owed or expired, the
reader marked `never confirmed` where none has confirmed under its name,
and under it each such delivery by key and submission, `owed` or
`expired` with the time it expires or expired, and each hand-over's way
and time. It SHALL show no such section where nothing is owed (51; S77).

#### Scenario: An expired blame of a removed worktree

- **WHEN** submission 13 from worktree branch `unit-b`, which never
  confirmed an outcome, was blamed on `main` and handed over by
  `notice`, its worktree was removed, and its span has passed
- **THEN** `sluice status main` shows `unit-b` marked `never confirmed`,
  and under it `13:failed` `expired` with its expiry and the hand-over
  by `notice`

#### Scenario: Nothing owed

- **WHEN** each reader's position in its store has reached each delivery
  of `main` naming it
- **THEN** `sluice status main` shows no `OWED` section

#### Scenario: A reader's later confirmation on another branch

- **WHEN** `unit-a` was blamed for submission 13 on `main`, and then
  confirmed a later delivery of `bolt/x` that the same host made in the
  same store
- **THEN** `sluice status main` shows no `OWED` section

### Requirement: A decided submission's document gives its delivery

`sluice status <n> --json`, `sluice wait --json`, a waiting `sluice
submit --json`, and each element of `sluice inbox --json` SHALL give a
landed, failed or conflicting submission's `delivery`: `key`, `number`,
`reader`, `state` (`owed`, `expired`, or `done` once its reader's
position reached it), `recorded_at`, `expires_at`, `handed` with each
hand-over's `by` and `at`, `confirmed` (a time or `null`) and `known`,
live or finished. None of them SHALL hold `delivered` or `delivered_to`.

#### Scenario: A landing pushed and not confirmed

- **WHEN** submission 12 landed on `main` and the round pushed its
  notice into its pane, and `sluice status 12 --json` runs
- **THEN** its `delivery` holds `key` `12:landed`, its `number`,
  `reader` `unit-a`, `state` `owed`, `handed` with `by` `notice`, and
  `confirmed` `null`, and the document holds no `delivered`

#### Scenario: A landing confirmed and let go of

- **WHEN** `unit-a` confirmed `12:landed`, and 12 has left the live rows
- **THEN** `sluice status 12 --json` gives `delivery` with `key`
  `12:landed`, its `number`, `state` `done`, its `confirmed` time and
  its `handed`
