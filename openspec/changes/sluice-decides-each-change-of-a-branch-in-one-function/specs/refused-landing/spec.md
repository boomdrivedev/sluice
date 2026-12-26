## ADDED Requirements

### Requirement: The submissions of a held landing stay their submitters'

A submission of a landing refused by the forge SHALL no longer be
landing. Its submitter, its planner or the operator SHALL be able to
withdraw it, and a submission from its place SHALL withdraw it as it
withdraws any earlier submission of that place (5, 67). Once any of the
landing's submissions leaves, the landing SHALL be dropped in the write
that takes it out, and those that remain SHALL go back to the queue and
be formed again on the branch (24; rule core.48).

#### Scenario: The fixed head from the same place

- **WHEN** #2021's landing is held, and its place submits #2022 with the
  test key removed
- **THEN** #2021 is withdrawn, the landing is dropped, and #2022 is
  formed and tested on `bolt/x`
  (`a_submission_from_its_place_clears_a_held_landing` in
  `crates/sluice-conformance/tests/conformance/landing.rs`)

#### Scenario: One of two leaves

- **WHEN** a held landing carries #5 and #6, and #5 is withdrawn
- **THEN** the landing is dropped and #6 is queued again and formed on
  the branch
  (`a_held_landing_is_dropped_once_one_of_its_submissions_leaves` in
  `crates/sluice-conformance/tests/conformance/landing.rs`)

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
- **THEN** the landing was pushed once, the branch's log holds one
  `forge_refused` line with the forge's words, and `sluice status
  bolt/x` shows the landing held with them
  (`a_landing_the_forge_refused_is_pushed_once_and_held` in
  `crates/sluice-conformance/tests/conformance/landing.rs`)

#### Scenario: The submissions behind it

- **WHEN** #2022 is queued on `bolt/x` behind #2021's held landing
- **THEN** nothing is formed for #2022 while the landing is held, and
  its status says it waits behind the landing the forge refused
  (`the_submissions_behind_a_held_landing_wait` in
  `crates/sluice-conformance/tests/conformance/landing.rs`;
  `a_landing_the_forge_refused_is_told_with_its_words` in
  `crates/sluice/tests/in_process/cli.rs`)

#### Scenario: Pushed again once a minute while work waits behind it

- **WHEN** the forge refuses every push of #2021's landing on `bolt/x`,
  #2022 waits behind it, and a round of `bolt/x` runs every second for
  three minutes
- **THEN** the landing is pushed again one time in each minute, each
  push asks `origin` first, and no other round asks `origin`
  (`a_held_landing_with_work_behind_it_is_pushed_once_a_minute` in
  `crates/sluice-core/src/step.rs`;
  `a_held_landing_is_pushed_once_a_minute` in
  `crates/sluice/tests/in_process/reader_tick.rs`)

## REMOVED Requirements

### Requirement: A held landing's submissions are their submitters'

**Reason**: "The submissions of a held landing stay their submitters'"
states it for a branch's records as they are, without the scenarios that
they made untrue.

**Migration**: Read "The submissions of a held landing stay their
submitters'" in this spec.
