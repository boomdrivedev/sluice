# verdict-report Specification

## Purpose
What a submission's report says of the combination it was tested in,
read from sluice's records alone, the same whichever task runner the
branch uses, for whoever shows it: a pull request today, and any other
driver later.

## Requirements

### Requirement: The report is read from the records

A submission's report SHALL be read from sluice's records alone: the
submission, the branch's log, the results and the set-asides. It SHALL
read the same with no sluice process running and after the task
runner's own files are gone (26). It SHALL name the combination, the
branch revision it extends, and every submission tested in it, in
order.

#### Scenario: Read after the run's files are gone

- **WHEN** a submission was blamed, and moon's run report in the combination's checkout has since been removed
- **THEN** its report still names the combination, the branch revision and the submissions tested together, and lists every required check

#### Scenario: A landed submission

- **WHEN** a submission has landed and its record is among the branch's finished submissions
- **THEN** its report reads the combination it landed on

### Requirement: The report lists each required check

For each required check of the combination, on each system the branch
names, the report SHALL give the check's name, system and key, and one
of these results:
- passed;
- failed;
- failed by a task it depends on, naming the task, with no key of its
  own (149);
- flaky, with the result it contradicts (19);
- could not run, with why and in how many runs in a row (114, 115);
- missing;
- set aside, with its reason (116).

#### Scenario: Two systems

- **WHEN** `main` needs `cli:build` on `linux-x64` and `macos-arm64`, and a combination passed it on `linux-x64` and failed it on `macos-arm64`
- **THEN** the report lists `cli:build` twice, passed on `linux-x64` and failed on `macos-arm64`

#### Scenario: Could not run

- **WHEN** `site:check` could not run in three runs in a row because it exited with a code the policy's `not_run` lists
- **THEN** the report lists `site:check` as could not run, naming the exit and the three runs, not as missing

#### Scenario: Flaky

- **WHEN** `app:e2e` failed on the combination and a pass for the same key is recorded, and the policy reads a flaky key as not passed
- **THEN** the report lists `app:e2e` as flaky, naming the pass and when it was recorded

### Requirement: The report says where each check ran

For each check, the report SHALL say whether it ran or was replayed
(38). For a check that ran, it SHALL give its host, the signer whose
signature counted it, and what its executor enforced (78, 84).

#### Scenario: Ran and replayed

- **WHEN** a combination's `app:lint` ran in a sandbox on host `h1` and passed, and `core:test` was read from a pass the gate trusts
- **THEN** the report lists `app:lint` passed, ran, sandbox on `h1`, and `core:test` passed, replayed, with no executor

#### Scenario: Signed

- **WHEN** `cli:build` passed on `linux-x64` in a run signed by `box`
- **THEN** its row names `box` as the signer

### Requirement: The report says where the submission stands

The report SHALL say which of these the submission is:
- queued, naming what is ahead of it;
- tested;
- passed and waiting on the combinations ahead of it (18);
- landed, naming the revision;
- blamed, naming the failed checks;
- formed again.

A submission landed together with others on the deepest combination's
result SHALL be reported with that combination (23).

#### Scenario: Waiting on the combinations ahead

- **WHEN** a branch tests every combination, #12's combination has passed, and #10's, ahead of it, is still under test
- **THEN** #12's report lists its checks as passed and says it waits on the combinations ahead

#### Scenario: Landed together

- **WHEN** #10 and #12 land together on the result of the combination ending at #12
- **THEN** #10's report reads that combination and its checks

### Requirement: Only the blamed submission is shown a failure

A submission tested in a combination that failed, and not blamed for
the failure, SHALL be reported as formed again. Its report SHALL show no
result of that combination, and name neither the blamed submission nor
a failed check (20; 118).

#### Scenario: Behind a blamed submission

- **WHEN** #10 is blamed for `app:test` failing on the combination of #10 and #12
- **THEN** #12's report says its combination is formed again, and names neither #10 nor `app:test`

### Requirement: A task runner's detail is recorded with the result

When a task runner reports how long a task took or how many times it
was tried, sluice SHALL record that with the task's result, before the
result is read (core.7). For a run, it SHALL record how long the run
took, the time the runner estimates it saved, and the changed files.
The report SHALL show what was recorded, and leave out what a runner
did not report (119).

#### Scenario: moon's times

- **WHEN** moon reports that `app:test` took 2m 3s in two attempts, and the run took 4m 12s against an estimated 9m 40s
- **THEN** the report shows 2m 3s and 2 attempts for `app:test`, and the run's time and estimated savings

#### Scenario: A runner that reports no time

- **WHEN** a branch runs its checks with the command runner
- **THEN** the report shows each check's time as the command's, and no attempts or savings

### Requirement: A runner's detail decides nothing

A task's time, attempts and the run's estimate SHALL never change a
result, a flaky reading, whether a check was replayed, or a verdict
(16, 19, 38).

#### Scenario: Two attempts that passed

- **WHEN** moon reports that `app:test` passed on its second attempt
- **THEN** its result is passed, the branch's gate reads it as a pass, not as flaky, and the report notes 2 attempts

### Requirement: The report lists each task a required check was failed by

The report SHALL list each task a required check was failed by as a
check is listed, with its key, its result and where its log is kept,
whether or not the branch requires the task itself (149).

#### Scenario: Failed by a task it depends on

- **WHEN** `main` requires `root:integration`, and a combination's run fails `api:integration`, which it depends on, so moon skips `root:integration`
- **THEN** the report lists `api:integration` failed, with its key and its log, and `root:integration` failed by `api:integration`, with no key, not as missing (`the_report_names_the_task_a_check_was_failed_by` in `crates/sluice-conformance/tests/conformance/reports.rs`)

#### Scenario: The pull request's check

- **WHEN** the same submission came from a pull request
- **THEN** its check shows `root:integration` failed, saying "failed by `api:integration`", and `api:integration` failed with its key

### Requirement: The report says why the tree does not bear a check's key out

The report SHALL list a required check failed under a key the
combination's tree does not bear out as failed, with that key and the
check profile's words for why, as the blamed submission's record keeps
them (C.6, 20). No other check SHALL carry such words.

#### Scenario: A key the tree does not bear out

- **WHEN** a submission is blamed on `a:test` under a key whose manifest does not hash to it
- **THEN** the report lists `a:test` failed with its key, and with the check profile's words `a:test: the manifest under its key does not hash to it`, and no other check with words of its own (`the_report_says_why_the_tree_does_not_bear_a_key_out` in `crates/sluice-conformance/tests/conformance/unkept_proof.rs`)

### Requirement: The report says why a check's pass is not signed

The report SHALL list a required check whose pass no signed result the
gate counts bears out, as a landing reads it again, as failed with no key
and with why, as the blamed submission's record keeps it under
`unsigned_pass`. Why SHALL name the branch's policy at the revision its
gate was read at, and the signers that policy trusts
(`a-landing-reads-its-verdict-again-from-the-signed-runs`).

#### Scenario: The pull request's row

- **WHEN** a submission from a pull request is blamed for a pass of `#gate` that no signer the policy trusts signed for its combination
- **THEN** its report's row for `#gate` says `no signed result the gate counts bears out its pass:` and why in its Info (`a_check_whose_pass_is_not_signed_says_why` in `crates/sluice/src/profiles/github/render.rs`)

#### Scenario: A signed fail

- **WHEN** the only result a trusted signer signed for a check on the combination failed
- **THEN** why says `its signed result on this combination failed` (`a_landing_says_why_each_pass_is_not_signed` in `crates/sluice-core/src/step.rs`)

### Requirement: A wait says a pass is not signed and that nothing runs it again

`sluice wait` and `sluice status <n>` SHALL say `not signed:` with each
check whose pass no signed result bears out, each check with why, and
SHALL end with the way on, which says that sluice does not run the same
combination again.

#### Scenario: A wait on a pass no signed result bears out

- **WHEN** `#1` on `bolt/x` is blamed for a pass of `#gate` that no signer the policy trusts signed for its combination
- **THEN** `sluice wait 1` exits 1 and prints `not signed: #gate`, then `#gate: no signed result the gate counts bears out its pass: no result of it on this combination is signed by a signer bolt/x's policy at <revision> trusts (box)`, never `not run:`, and ends with `sluice does not run the same combination again, which signs nothing new: once a host that signs as a signer the branch's policy trusts can run it, or the policy trusts the signer that ran it, the agent working in unit/a submits again` (`wait_says_why_a_pass_is_not_signed_and_what_to_do` in `crates/sluice/tests/in_process/cli.rs`)

### Requirement: A check that passed over quarantined failures says so

The report SHALL list a required check whose failed result the gate read
as a pass, its failed tests each quarantined, as passed, with its key,
the result's fail and each quarantined test that failed. `sluice wait`
and `sluice status <n>` SHALL say `passed: <task> (quarantined:
<test>, ...)` of it, and `--json` SHALL give the tests as `quarantined`
on the check.

#### Scenario: One quarantined test failed

- **WHEN** a combination's `app:test` failed with `app::cli::a_refund_is_refused`, a quarantined test, its only failed test
- **THEN** `sluice status <n>` says `passed: app:test (quarantined: app::cli::a_refund_is_refused)`, and its `--json` gives the check passed with `quarantined` holding that test

### Requirement: A verdict that could not read the list says so

Where a required check failed on a branch whose policy has a
`[quarantine]` table, and the round could not read the list, `sluice
wait` and `sluice status <n>` SHALL say `quarantine list not read:
<why>`, and `--json` SHALL give it as `quarantine_unread`.

#### Scenario: The store cannot be read

- **WHEN** `app:test` fails on `main`, whose policy has `[quarantine]`, and the store that keeps the list cannot be read
- **THEN** `sluice status <n>` says `failed: app:test` and `quarantine list not read:` with why

### Requirement: The report names a failed settings check

Where a submission's combination failed the settings check, its report
SHALL name the settings check as what failed, with each file, line,
gate, entry and why, and SHALL list no required check as failed for it.

#### Scenario: A gate that names nothing

- **WHEN** #412 failed since the gate of `main` requires
  `#check-openspec` and no task of its tree has that tag
- **THEN** its report gives one failure, the settings check, with
  `.config/sluice.toml`, the entry's line, the gate `main`,
  `#check-openspec` and why

### Requirement: The report says a dropped check was not asked for

Where a combination's tree dropped a required check together with its
task, the report SHALL list that check as not asked for, saying that the
tree's policy drops it and no task gives it.

#### Scenario: A check removed with its task

- **WHEN** a submission that removes `old:test` and its entry lands
- **THEN** its report lists `old:test` as not asked for, and as neither
  passed nor failed
