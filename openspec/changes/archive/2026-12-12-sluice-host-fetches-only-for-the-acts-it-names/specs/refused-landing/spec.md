## RENAMED Requirements

- FROM: `### Requirement: A landing the forge refused is held with its words, never pushed again by itself`
- TO: `### Requirement: A landing the forge refused is held with its words, and pushed again by its rounds alone`

## MODIFIED Requirements

### Requirement: A landing the forge refused is held with its words, and pushed again by its rounds alone

A landing refused by the forge SHALL be written refused in the branch's
records with the forge's words whole, logged once, and shown on the
branch and each submission it carries. A round SHALL push it again as
the same landing once a minute at most; no look and no command SHALL
push it. Nothing SHALL be formed again for it, the submissions behind it
SHALL wait, nobody SHALL be blamed, and it SHALL decide no outcome
(`rounds-alone-push-a-held-landing-once-a-minute-at-most@a3fb6ab1d08d`).

#### Scenario: Refused every round

- **WHEN** the forge refuses #2021's landing on `bolt/x` for a test key
  it reads as a secret, and three rounds run within the minute after it
- **THEN** the landing was pushed once, `log.jsonl` holds one
  `forge_refused` line with the forge's words, and `sluice status
  bolt/x` shows the landing held with them
  (`a_landing_the_forge_refused_is_pushed_once_and_held` in
  `crates/sluice-conformance/tests/landing.rs`)

#### Scenario: The submissions behind it

- **WHEN** #2022 is queued on `bolt/x` behind #2021's held landing
- **THEN** nothing is formed for #2022 while the landing is held, and its
  status says it waits behind the landing the forge refused
  (`the_submissions_behind_a_held_landing_wait` in
  `crates/sluice-conformance/tests/landing.rs`;
  `a_landing_the_forge_refused_is_told_with_its_words` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: Pushed again once a minute while work waits behind it

- **WHEN** the forge refuses every push of #2021's landing on `bolt/x`,
  #2022 waits behind it, and a round of `bolt/x` runs every second for
  three minutes
- **THEN** the landing is pushed again one time in each minute, each
  push asks `origin` first, and no other round asks `origin`
  (`a_held_landing_with_work_behind_it_is_pushed_once_a_minute` in
  `crates/sluice-core/src/step.rs`;
  `a_held_landing_is_pushed_once_a_minute` in
  `crates/sluice/tests/reader_tick.rs`)

## REMOVED Requirements

### Requirement: The operator pushes a held landing again

**Reason**: `sluice push` is no command of sluice
(`push_and_set_aside_are_no_commands` in `crates/sluice/tests/cli.rs`).
A round pushes a held landing again, once a minute at most, and no
command pushes it
(`rounds-alone-push-a-held-landing-once-a-minute-at-most@a3fb6ab1d08d`).

**Migration**: None: the branch's rounds push a held landing again until
the forge takes it, or one of its submitters withdraws or replaces the
submission.
