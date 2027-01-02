# refused-landing Specification

## Purpose
A landing the forge refuses: told apart from a branch found elsewhere, held with the forge's words for its submitters to withdraw or replace, told to them, and pushed again only on the operator's word (record 0124).

## Requirements

### Requirement: A landing the forge refuses is told from a branch found elsewhere

A landing's push that the remote refuses SHALL be read by reading the
branch after the refusal: where the branch is still at the revision the
landing expected, the forge refused the landing itself, whatever words
it gave; where it is elsewhere, the landing found the branch elsewhere
and the combination forms again (24); where it holds the landing, the
landing landed (122). A push refused at the ref with its lease stale
SHALL read as before (152; record 0124; rule core.5).

#### Scenario: Push protection

- **WHEN** a landing's push is answered `! [remote rejected] main ->
  main (push declined due to repository rule violations)` and `main`,
  read after it, is still at the revision the landing expected
- **THEN** the push reads as refused by the forge, with those words
  whole (`a_push_the_forge_declines_reads_as_refused_by_the_forge` in
  `crates/sluice/tests/pushed_refs.rs`)

#### Scenario: A branch moved meanwhile

- **WHEN** the same refusal comes and `main`, read after it, is at a
  revision another host landed
- **THEN** the landing reads as having found `main` elsewhere, and the
  combination forms again on the revision found
  (`a_refused_push_with_the_branch_moved_reads_as_elsewhere` in
  `crates/sluice/tests/pushed_refs.rs`)

### Requirement: A landing the forge refused is held with its words, and pushed again by its rounds alone

A landing refused by the forge, but for a workflow, SHALL be written
refused in the branch's records with the forge's words whole, logged
once, and shown on the branch and each submission it carries. A round
SHALL push it again as the same landing once a minute at most, and
nothing else SHALL. Nothing SHALL be formed again for it, the
submissions behind it SHALL wait, and it SHALL blame nobody and decide
no outcome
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

### Requirement: A held landing is told to its submitter

A submission whose landing the forge refused SHALL be told to its
submitter as an outcome is told, under `<id>:refused`, with the forge's
words, owed until its reader confirms it (50, 51; rule core.52). Its
status SHALL say `held: the forge refused its landing:` with the forge's
words.

#### Scenario: The submitter's notice

- **WHEN** #2021's landing is refused by the forge
- **THEN** a delivery under `2021:refused` is owed to #2021's work,
  carrying the forge's words, and `sluice status 2021` says `held: the
  forge refused its landing:` with them
  (`a_held_landing_is_owed_to_its_submitter` in
  `crates/sluice-conformance/tests/conformance/landing.rs`;
  `a_landing_the_forge_refused_is_told_with_its_words` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: Every document of a held submission carries its refusal

Every JSON document that gives a submission whose landing the forge
refused, a status's, an inbox's or a wait's, SHALL give its record with
`refused`, the forge's `words` and when (`at`), read from the branch's
held landing, and `notice`, the refusal's words as the round pushes
them. The refusal SHALL still decide no outcome (152; record 0124 as
amended 2026-11-16).

#### Scenario: The status's, the inbox's and the wait's

- **WHEN** the forge refuses #1's landing on `main`, and #2 is queued
  behind it
- **THEN** `sluice wait 1 --json`, `sluice status 1 --json`, #1's
  element of `sluice status main --all --json` and #1's element of
  `sluice inbox --json` in its worktree each hold `state` `refused`,
  `refused` with the forge's `words` and its `at`, and a `notice`
  naming `#1` and the forge's words; `sluice status 2 --json` holds
  neither `refused` nor `notice`
  (`a_landing_the_forge_refused_is_told_with_its_words` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: The inbox hands a held landing's refusal over

While a submission is refused, `sluice inbox` in its worktree SHALL hand
over its refusal owed under `<id>:refused` as it hands over an outcome,
its words read from the held landing once the round has pushed its
notice, and every document of the submission SHALL give its `delivery`
under that key (50, 51, 135, 152; rules core.31, core.52; record 0124
as amended 2026-11-16).

#### Scenario: Collected by its worktree's inbox

- **WHEN** #1's landing is refused by the forge and the round has pushed
  its notice into its pane, and `sluice inbox` runs in its worktree
- **THEN** the inbox hands over #1's refusal under `1:refused` with the
  forge's words, and `sluice status 1 --json` gives its `delivery` under
  that key (`a_held_landing_is_collected_by_its_worktrees_inbox` in
  `crates/sluice-conformance/tests/conformance/landing.rs`;
  `a_landing_the_forge_refused_is_told_with_its_words` in
  `crates/sluice/tests/in_process/cli.rs`)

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

### Requirement: A submit refuses work that changes a workflow where the forge says it may not

Where the forge's answer that gave this computer's token names the
token's permissions, and the right to write workflows is not among them,
a submit SHALL refuse a head whose own work adds, changes or removes a
file under `.github/workflows`. The refusal SHALL name each such file,
why, and the way: a pull request that is merged at GitHub. Nothing SHALL
be queued, pushed or opened for it. Where nothing says what the token
may do, the submit SHALL refuse nothing for it.

#### Scenario: Refused at its submission

- **WHEN** the token of `o/r` names no right to write workflows, and
  `unit/a`, whose commit changes `.github/workflows/ci.yml`, is
  submitted to `main`
- **THEN** the submit exits 2 with `refused: unit/a changes
  .github/workflows/ci.yml, and this computer's access to the repository
  may not change workflows: open a pull request and merge it at GitHub;
  Sluice takes the new main from there`, and nothing is queued
  (`a_submit_that_changes_a_workflow_says_the_way_that_it_lands_by` in
  `crates/sluice/tests/in_process/cli.rs`;
  `a_submission_that_changes_a_workflow_is_refused_where_the_forge_bars_it`
  in `crates/sluice-conformance/tests/conformance/workflows.rs`)

#### Scenario: What a token says

- **WHEN** GitHub gives the app a token whose `permissions` hold
  `contents: write` and no `workflows`
- **THEN** the token may not change workflows; one with `workflows:
  write` may, and nothing is known of one whose answer names no
  permissions, or that a credential command or the cloud gave
  (`a_token_says_whether_it_may_change_workflows` in
  `crates/sluice/src/profiles/github/tests.rs`)

### Requirement: A workflow that the branch or the default branch holds is no change of the work's

A workflow that a submitted head holds as the branch or the default
branch does, or as either did where the head last took it in, SHALL
count as no change of the head's own work. Neither SHALL a take of the
branch's base.

#### Scenario: A workflow that a person merged

- **WHEN** a person merges a pull request at GitHub that changes
  `.github/workflows/ci.yml`, with one submission queued before it, and
  `unit/a` merges the new branch into its work and is submitted
- **THEN** `unit/a` is taken, both submissions land on the revision that
  the person's merge made, and the branch holds the person's workflow
  (`a_workflow_that_a_person_merged_at_the_forge_is_taken_in` in
  `crates/sluice-conformance/tests/conformance/workflows.rs`)

#### Scenario: A workflow of the default branch

- **WHEN** `main` holds a workflow that `bolt/x` lacks, and `unit/a`
  merges `main` and is submitted to `bolt/x`
- **THEN** it is taken; where `unit/a` changes that workflow further, it
  is refused
  (`a_workflow_that_comes_from_the_default_branch_is_no_change_of_the_works`
  in `crates/sluice-conformance/tests/conformance/workflows.rs`)

### Requirement: A push refused for a workflow sends the work back

Where the forge refuses the push of a landing or a combination since who
pushes may not change workflows, sluice SHALL hold no landing and fail
no round. The first submission of it whose own work changes a workflow
SHALL be sent back by its combination's settings check, in the words of
a refused submit, and the others SHALL go on without it. Where the
refused push is of a submitted head, the submit SHALL be refused. The
forge's reason SHALL be read from its words.

#### Scenario: Between two others

- **WHEN** `unit/a`, `unit/b` and `unit/c` are queued, nothing says what
  the token may do, `unit/b` alone changes `.github/workflows/ci.yml`,
  and GitHub answers the push of their landing with `refusing to allow a
  GitHub App to create or update workflow` naming that file
- **THEN** `unit/b` fails the settings check with the file and the words
  of a refused submit, its submitter is told once, `unit/a` and `unit/c`
  land, and no landing is held
  (`a_landing_refused_for_a_workflow_is_sent_back_and_holds_nobody` in
  `crates/sluice-conformance/tests/conformance/workflows.rs`)

#### Scenario: Pushed for another host

- **WHEN** the lead pushes a combination that another host may test, or a
  submit pushes its head to a branch that another host leads, and GitHub
  refuses that push for a workflow
- **THEN** the combination's work is sent back and the next submission's
  combination is pushed, and the submit is refused in the same words
  (`a_combination_refused_for_a_workflow_sends_its_work_back` and
  `a_head_refused_for_a_workflow_refuses_its_submit` in
  `crates/sluice-conformance/tests/conformance/peers.rs`)

### Requirement: Work that changes a workflow takes the queue

A submission whose work changes a workflow SHALL take the queue, and not
land beside it, unless this computer is known to have the right to
change workflows, so that a refused landing of it has a combination to
be sent back by.

#### Scenario: No check reads it

- **WHEN** a submission changes a workflow alone, and no required check
  reads it
- **THEN** it is not landed beside the queue, and its refused landing
  sends it back (`a_workflow_that_no_check_reads_is_sent_back_too` in
  `crates/sluice-conformance/tests/conformance/workflows.rs`)
