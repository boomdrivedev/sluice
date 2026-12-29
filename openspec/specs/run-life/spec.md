# run-life Specification

## Purpose
A run's life as its records hold it: the five states a run is written in before anything acts on it, who writes each, the proof each act leaves, its limit and its follow-up runs, and an end that stands once written (record 0122).

## Requirements

### Requirement: A run is in one of five states, written in its branch's records

A combination's run SHALL be in one of five states, written in its
branch's records: `open`, waiting for an executor or for room;
`claimed`, held by one claim, its checkout named; `running`, its checks
started, since when; `ended`, holding its report; and `closed`, nothing
of it left to do. A run SHALL move only forward, and a run whose checks
must run again SHALL be a new run (record 0122; 75, 88).

#### Scenario: A run's life on one host

- **WHEN** `main + #1` is opened on a branch with no signers or no
  remote and its run passes
- **THEN** the branch's log holds, for its run, `opened`, `claimed`,
  `running`, `ended` and `closed` in that order, and the branch's
  records end with the run `closed` and its report under `ended`
  (`a_runs_states_are_written_in_order` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A run's state is written by its claim holder or the lead that opened it

A run's state SHALL be written only by the instance whose claim holds it
or by the lead that opened it. The lead writes `open`, each state of a
run that a pool's job holds, and the end of a run whose claim lapsed or
that no live executor may take; a host that holds the claim writes the
rest (record 0122; 75, 77, 88).

#### Scenario: Another host's claim

- **WHEN** host B claims a run of `main`, which has signers and a
  remote, and runs it to its end while host A leads
- **THEN** host B wrote `claimed`, `running`, `ended` and `closed`, and
  host A wrote only `open` (`a_claim_holder_writes_its_own_runs_states`
  in `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: Nothing acts on a run before the state naming the act is written

A run's checkout SHALL be made, and its checks started, only once the run
is written `claimed`; a pool's job dispatched only once the run is
written `claimed` by the pool's claim; and its checkout released only
once the run is written `ended`. A submitter SHALL be told only once the
outcome is written, and a branch landed only once the landing is written
(record 0122; rule core.14).

#### Scenario: A host that stops after starting the checks

- **WHEN** host A writes `main + #1`'s run `claimed`, makes its checkout,
  starts its checks, and stops before it writes `running`
- **THEN** A's next round finds the supervisor's run for the checkout,
  writes the run `running` from the run's own start, starts nothing
  again and releases nothing
  (`a_run_started_before_its_running_was_written_is_not_started_again` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: A host that stops after making the checkout

- **WHEN** host A writes the run `claimed`, makes its checkout, and stops
  before it starts the checks
- **THEN** A's next round finds the checkout made at the combination,
  starts the checks in it once, and makes no second checkout
  (`a_checkout_made_before_the_start_is_used_once` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A run's time limit counts from its own running

A run's time limit SHALL count from the time its state was written
`running`, from the run's own start. An `open` or `claimed` run SHALL be
under no limit while a live executor that may take it is there (66, 87).

#### Scenario: A run that waited for room

- **WHEN** `main`'s time limit is 25 minutes, a run of `main + #1` waits
  30 minutes for room on the one host that may take it, then runs for
  10 minutes and passes
- **THEN** it is not timed out, `main + #1` passes, and nobody is blamed
  (`a_run_that_waited_for_room_has_its_whole_limit` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: A follow-up run's limit

- **WHEN** a run of `main + #1` ran 20 minutes of its 25 and a follow-up
  run holds one of its checks
- **THEN** the follow-up run's limit counts 25 minutes from its own
  `running` (`a_follow_up_run_has_a_limit_of_its_own` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A run no live executor may take ends with no outcome

An `open` run that no live executor may take, by its system, by the
branch's signers or because each live host of it turned it down, SHALL
be ended by the lead once the combination's time limit has passed since
it opened, with no outcome for each check, each saying who turned it
down and why, or that no host that may take it was live (66, 87; rule
core.22).

#### Scenario: A system no live host is

- **WHEN** a run of `main + #3` needs `macos-arm64`, no host of it is
  live and no pool runs it, and `main`'s time limit of 25 minutes passes
  since the run opened
- **THEN** the run ends with no outcome, `cli:build` saying no host that
  may take it was live, and no result is recorded
  (`a_run_no_live_executor_may_take_blames_no_one` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: Turned down for its engine

- **WHEN** the only live host turns a run down because no container
  engine answers there, and the time limit passes
- **THEN** the run ends with no outcome, each check naming the host and
  its reason
  (`a_run_no_host_takes_for_its_engine_is_not_passed_at_its_time_limit`
  in `crates/sluice-conformance/tests/conformance/engine.rs`)

### Requirement: A combination whose run no executor took is not passed and blames no one

A combination with a run ended because no live executor may take it
SHALL read not passed. No check of it SHALL be written failed, nobody
SHALL be blamed, it SHALL count toward no runs in a row whose checks
could not run, and its submissions SHALL go back to the queue and be
formed again (66, 87, 115; rule core.22).

#### Scenario: Formed again

- **WHEN** `main + #3`'s run ended because no host of `macos-arm64` was
  live
- **THEN** `main + #3` is not passed, #3 is not blamed and stays queued,
  and the next round forms it again
  (`a_run_no_live_executor_may_take_blames_no_one` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A run's report is read only once the run has ended

A run's report SHALL be read only once its executor says the run has
ended: the supervisor's own word that the run is over, or a pool's
record written under its claim. Nothing of a run SHALL be recorded or
read while it goes (60, 114).

#### Scenario: A report read while the run goes

- **WHEN** a run of `main + #103`'s 39 checks is running, and a report of
  it holding one pass is there to read
- **THEN** nothing of the run is recorded or read until it has ended
  (`a_report_is_not_read_while_its_run_goes` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A check the report holds no outcome for has none

A run's report SHALL give an outcome for each check of the run. A check
that it holds no outcome for SHALL have no outcome, saying that the
report holds none for it. A pass, a fail, a refusal, and the runner's
own word that it keeps the check out of its CI are each an outcome.
Under the bound, sluice SHALL NOT write the check failed or blame anyone
for it (60, 114, rule core.22). A run that decided nothing SHALL count
toward the runs in a row (115).

#### Scenario: A report holding one check of 39

- **WHEN** a run of 39 checks ends and its report holds a pass of one
- **THEN** sluice records the pass, and the other 38 have no outcome,
  each saying the report holds none for it. #103 is not blamed, and a
  follow-up run holds the 38
  (`a_check_the_report_holds_no_outcome_for_is_never_failed` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: Three runs in a row

- **WHEN** the report of `main + #1`'s run, and of each follow-up, holds
  no outcome for `b:test`, three runs in a row
- **THEN** no fourth run starts, and `main + #1` is not passed. sluice
  blames #1 and names `b:test` with why, the run's report holds no
  outcome for it. Nothing is recorded under its key
  (`a_check_no_report_holds_three_runs_in_a_row_is_blamed_with_why` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A follow-up run holds only what a run left undecided

A run that ends with replays no counted pass proves (108) or checks with
no outcome (60, 77, 114) SHALL keep every other check's outcome. The lead
SHALL open one follow-up run of the same system holding only those
checks, naming the run it follows, with no replay for the checks whose
replays were unproven (record 0122; S42).

#### Scenario: An unproven replay

- **WHEN** a run of `main + #1` passes `a:test` by running it and replays
  `b:test`, whose key no counted pass proves
- **THEN** the run ends with `a:test` passed and `b:test` unproven, a
  follow-up run holds `b:test` alone with no replay, and once it passes
  `main + #1` passes (`an_unproven_replay_runs_again_alone` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A run that ended with no outcome is never read as a pass

A run whose end holds no outcome SHALL be read as undecided, whoever
wrote the end, and a follow-up run SHALL hold its checks, but where
nothing names a check for the run: not the run, not the gate in force,
and the suite is no one command. A run that ended before it reported
SHALL name each check it was given with no outcome and why, or, where it
was given none by name, every check of the run
(`a-run-whose-executor-stopped-has-no-outcome@3f5937285e61`).

#### Scenario: Another host's claim lapses where the gate names no check

- **WHEN** `main` requires no check by name, under the command runner or
  under one with tasks, and host A's claim on the run of `main + #1`
  lapses
- **THEN** the run ends with no outcome for every check of it, nothing
  lands, and a follow-up run is given every check; #1 lands once that run
  passes
  (`a_lapsed_run_of_a_gate_that_names_no_check_is_run_again` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: An end written with no outcome

- **WHEN** the records hold an ended run with no `outcomes`, and the run,
  the gate or a suite of one command names a check for it
- **THEN** it reads undecided, and its follow-up holds the checks it was
  given
  (`an_end_with_no_outcome_is_a_pass_only_where_nothing_names_a_check` in
  `crates/sluice-core/src/step.rs`)

#### Scenario: A command suite that could not start

- **WHEN** the suite is one command, and the start of its run fails
- **THEN** the follow-up run runs the whole command, and its pass lands
  the work (`a_command_suite_that_could_not_start_is_run_again_whole` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A run that passed on a gate that names no check lands

Where a branch requires no check by name, a run that passed SHALL land
its work after that one run. The end of a command suite's run SHALL name
its command. Only a run whose report passed and whose runner planned no
task SHALL end with no outcome and name none
(`a-verdict-is-the-gate-read-over-the-checks-the-candidate-affects@aff5c2b77526`).

#### Scenario: One host

- **WHEN** `main` requires no check, and the run of `main + #1` passes on
  one host
- **THEN** #1 lands after that one run, whose end holds `true` passed
  where the suite is the command `true`, and no outcome where the runner
  planned no task
  (`a_pass_on_a_gate_that_names_no_check_lands_after_one_run` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: A pool's run that plans no task

- **WHEN** `main` requires no check, and a pool's job hands over a report
  that passed and names no task
- **THEN** there is nothing to sign, and #1 lands after that one job
  (`a_pools_run_that_plans_no_task_lands_after_one_run` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: A run's outcomes are of the checks it was given

A run's outcomes SHALL be of the checks it was given, of the tasks that a
tag it was given holds in the combination's own tree, and of the tasks
that failed one of those. sluice SHALL leave out any other task that the
run's report names, so no follow-up run holds it.

#### Scenario: A report that names a task the run was not given

- **WHEN** a run of `linux-arm64` given one check reports two tasks, the
  second a check of another system, and neither has a result that counts
- **THEN** the run ends with no outcome named for the second, and its
  follow-up run holds the one check
  (`a_pools_follow_up_holds_only_the_checks_its_run_was_given` in
  `crates/sluice/tests/in_process/cli.rs`,
  `a_task_reported_beyond_the_runs_checks_has_no_outcome` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: A task that failed a check of the run

- **WHEN** a check the run was given is skipped for a task it depends on
  that ran and failed
- **THEN** that task's fail stays in the run's outcomes
  (`a_pools_run_keeps_the_fail_of_a_task_its_check_depends_on` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: A combination's verdict is read over a run and its follow-ups

A combination's verdict SHALL be read over each run and its follow-ups,
each check by its last outcome, and a fail SHALL be read at once,
whatever is left undecided beside it.

#### Scenario: A fail beside an unproven replay

- **WHEN** a run fails `a:test` and replays `b:test` unproven
- **THEN** the combination fails on `a:test` at once, and no follow-up
  run is opened (`a_fail_beside_an_unproven_replay_is_read_at_once` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A change of lead changes no run

A claim SHALL lapse only when its own holder has shown no sign of life
for the deployment's bound, by the reader's own observation, or when the
pool's job holding it has ended with no record of its run; never because
the lead changed or the reader took the lead. The claim holder's report
SHALL be written whichever instance leads (73, 77, 88).

#### Scenario: The lead moves under a running claim

- **WHEN** host A leads `main` and runs one of its runs under its own
  claim, and host B takes the lead after the lease while A keeps showing
  its sign of life
- **THEN** A's claim holds, A writes its run `ended` with its report, and
  the run passes (`a_change_of_lead_keeps_a_live_claim` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: A lead that stops

- **WHEN** host A leads `main`, runs one of its runs under its own claim,
  and stops
- **THEN** once B has seen A's sign of life stand for the bound, the run
  ends with no outcome, saying A's claim lapsed, and a follow-up run
  holds its checks (`a_stopped_leads_claim_lapses_by_its_own_sign_of_life`
  in `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A run's written end stands

A run written `ended` or `closed` SHALL never be written otherwise by any
reader, and a report that finds its run ended SHALL write nothing. Where
a landing finds no signed result the gate counts behind a passed run, the
run SHALL stand, and the combination SHALL read failed for the checks
with none. sluice SHALL run nothing of the combination again for them
(78; rule core.22).

#### Scenario: A late report

- **WHEN** host A's claim on a run lapsed, the lead wrote the run
  `ended` with no outcome, and A then reads its run's report
- **THEN** nothing of A's report is written, and the run's end is the
  lead's
  (`s20_a_lapsed_claim_runs_again_elsewhere_and_its_late_report_is_not_written`
  in `crates/sluice-conformance/tests/conformance/peers.rs`)

#### Scenario: A passed run with no signed result

- **WHEN** a run of `bolt/x + #1` is written ended passed, and the
  landing reads no signed result behind `#gate`
- **THEN** nothing lands, `#1` is blamed once with `#gate` failed and
  why, the log's `unsigned` line names `#gate`, and no run of the
  combination is opened or started again in the rounds that follow
  (`an_unsigned_pass_ends_its_submission_once_with_why_and_runs_nothing_again`
  in `crates/sluice-conformance/tests/conformance/unsigned_pass.rs`)

### Requirement: A status reads each run's state

`sluice status <branch>`, `sluice status <n>`, a wait and `sluice
overview` SHALL give each run of a combination under test by its state:
an open run as waiting since it opened, a claimed run as starting on its
host, and a running run as testing so long of its own limit; the
overview's document SHALL carry each run's `state` and `since` (26;
rules core.11, core.14).

#### Scenario: A run waiting for room

- **WHEN** a run of `main + #1` has waited 12 minutes for room on the one
  host that may take it
- **THEN** `sluice status main` says `waiting for room since` with the
  time it opened, and no time against its limit
  (`a_run_waiting_for_room_says_since_when` in
  `crates/sluice-conformance/tests/conformance/reading.rs`)

#### Scenario: A running run

- **WHEN** a run of `main + #1` waited 30 minutes for room and has run
  for 4 minutes of a 25-minute limit
- **THEN** its line gives `4m00s of 25m` (`a_running_runs_time_is_its_own`
  in `crates/sluice-conformance/tests/conformance/reading.rs`)

### Requirement: Runs in a row count a lapsed claim beside 114's causes

A run that left checks with no outcome for 114's causes, or whose claim
lapsed, its executor stopping before it reported or its pool losing its
job before it signed how the run ended, SHALL count toward the runs in a
row whose checks could not run. At the deployment's count the
combination SHALL read not passed, each check named with why, and
nothing of a lapsed run SHALL be recorded under a key (60, 77, 88, 115;
record 0031 as amended 2026-11-18).

#### Scenario: A pool's job lost in runs in a row

- **WHEN** the pool's job of `main + #1`'s run, and of each follow-up,
  ends with no record of its run, three runs in a row
- **THEN** no job is dispatched for it again, `main + #1` fails, and #1
  is told each check with the job's words, nothing recorded under a key
  (`a_pools_jobs_lost_in_a_row_read_the_combination_not_passed` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: A suite of one command lost in runs in a row

- **WHEN** the suite is one command, and the claim of `main + #1`'s run,
  a pool's or another host's, and of each follow-up, lapses, three runs
  in a row
- **THEN** no fourth run starts, nothing lands, and #1 fails, told why
  (`a_command_suites_lost_pool_jobs_are_sent_again_up_to_the_bound`,
  `a_command_suites_runs_lapsed_in_a_row_read_the_combination_not_passed`
  in `crates/sluice-conformance/tests/conformance/run_life.rs`)

#### Scenario: A standing executor that stops in runs in a row

- **WHEN** the executor of `main + #1`'s run, and of each follow-up,
  stops before it reports, three runs in a row
- **THEN** no run of it starts again, and #1 is blamed, each check named
  as its executor stopping before it reported
  (`a_run_whose_executor_stops_three_runs_in_a_row_is_blamed_with_why`
  in `crates/sluice-conformance/tests/conformance/verdicts.rs`)

### Requirement: An end that holds no outcome counts toward the runs in a row

An end that holds no outcome and is read as undecided SHALL count once
toward the runs in a row, whoever wrote it. One counted as it was written
SHALL NOT be counted again
(`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@639a26718cf8`).

#### Scenario: A command suite's ends that name no command

- **WHEN** the suite is one command, and the end of `main + #1`'s run, and
  of each follow-up, holds no outcome, three runs in a row
- **THEN** no fourth run starts and #1 fails
  (`a_pools_job_that_signed_nothing_for_an_empty_gate_is_sent_again_up_to_the_bound`
  in `crates/sluice/tests/in_process/cli.rs`)

### Requirement: A follow-up run runs every check it holds

A follow-up run that starts SHALL run each check that it holds. It SHALL
NOT narrow those checks to what its combination changed since the
branch's revision. The run that it follows chose them, and the branch can
move under the combination after that choice (17, 36, 70). A run of the
gate's checks SHALL still run only the checks that its combination
affects, and each whose trailer that revision lacks.

#### Scenario: The work ahead lands before the follow-up starts

- **WHEN** `main + #1 + #2` replays `a:test` unproven, #1 changed `a/`
  and #2 changed only `c/`, and #1 lands on its own combination before
  the follow-up run that holds `a:test` starts
- **THEN** the follow-up runs `a:test` with no replay, and once it
  passes, #2 lands
  (`a_follow_up_run_runs_its_checks_after_the_work_ahead_lands` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)

### Requirement: A follow-up bound for a pool starts no job where its combination can change none of its checks

The lead SHALL read a follow-up run bound for a pool that starts jobs as
it reads any run bound for one. Where the combination affects none of its
checks, it SHALL start no job. Where it affects one, the job SHALL hold
every check of the follow-up. A follow-up that holds a check for a replay
that no counted pass proved SHALL keep its job.

#### Scenario: The work ahead that changed the check has landed

- **WHEN** `main + #1 + #2`'s job signs nothing for `b:test`, which #1
  changed and #2 did not, and #1 lands before the follow-up run that
  holds `b:test` goes to the pool
- **THEN** no job starts for the follow-up, it ends with `b:test` passed
  and nothing run, and #2 lands
  (`a_follow_up_its_combination_cannot_change_starts_no_job` in
  `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

#### Scenario: A replay that nothing proved

- **WHEN** the same, and the follow-up holds `b:test` because its replay
  was unproven
- **THEN** a job starts for it and runs `b:test` with no replay
  (`a_follow_up_of_an_unproven_replay_keeps_its_job` in
  `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

### Requirement: A run behind another starts no pool's job for checks that only the work ahead changes

The lead SHALL read a run bound for a pool that starts jobs, of a
combination that adds a submission to one under test or passed, against
that one too. Where the submission changes none of the run's checks, the
lead SHALL start no job for the run while the combination ahead stands,
and SHALL leave the run open, passed by nothing. Once the one ahead has
landed, the run is read against the branch as any run bound for a pool
(`a-run-runs-the-checks-its-candidate-affects@e25bf2350d01`).

#### Scenario: A text file behind work that changes an archive

- **WHEN** `a:test` runs in a pool, #1 changes `a/lib`, and #2, behind
  it, changes only `docs/page`, which `docs:lint` reads
- **THEN** a job starts for `docs:lint` of `main + #1 + #2` and none for
  its `a:test`, which waits until #1 has landed, and #2 then lands with no
  other job
  (`work_behind_another_starts_no_job_for_a_check_that_only_the_other_changes`
  in `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

### Requirement: A run behind another waits only while the reading holds

Where the combination ahead fails or leaves, the work behind it SHALL be
read again in the combination formed without it. A job SHALL start as for
any other run where the reading against the one ahead fails, where the
combination runs every check, where the run holds a replay that no counted
pass proved, where nothing tests the one ahead, and on a branch with a
`hold`.

#### Scenario: The work ahead fails or leaves

- **WHEN** #1 changes `a/lib`, #2 behind it changes only `docs/page`,
  #3 behind them changes `a/more` and `docs/more`, and #1 fails `a:test`
  or is withdrawn
- **THEN** #2 lands with no job for `a:test`, and #3 lands once jobs of
  its new combination have passed `a:test` and `docs:lint`
  (`work_behind_one_that_fails_is_read_again` in
  `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

#### Scenario: What it changes cannot be read

- **WHEN** what #2 adds to `main + #1` cannot be read
- **THEN** a job starts for `a:test` of `main + #1 + #2` at once
  (`work_behind_another_that_cannot_be_read_starts_its_jobs` in
  `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

#### Scenario: The deepest combination is tested first

- **WHEN** `main` tests the deepest combination first, and #1 and #2 are
  submitted together
- **THEN** a job starts for `a:test` of `main + #1 + #2`, since nothing
  tests `main + #1`
  (`the_deepest_combination_runs_what_the_one_ahead_of_it_changes` in
  `crates/sluice-conformance/tests/conformance/run_life/pool_reading.rs`)

### Requirement: Each act leaves a proof that the next reader checks

Each act on a run SHALL leave a proof that the next reader checks before
it acts, so an act found done is not done again: the checkout the place
profile lists at its combination, the run the supervisor holds for the
checkout, the workflow run titled with the claim, the checkout no longer
listed, the hand-over recorded, and the branch holding the landing. A
run's results and its end SHALL be one event, so neither stands without
the other (record 0122; rule core.16).

#### Scenario: A host that stops before a run's end is recorded

- **WHEN** a run of host A ends, and host A stops before it writes the
  run `ended`
- **THEN** A's next round writes `ended` with the results from the same
  report, once

#### Scenario: A host that stops after releasing

- **WHEN** host A releases an ended run's checkout and stops before it
  writes the run `closed`
- **THEN** A's next round finds the checkout gone, writes the run
  `closed`, and runs no release command again
  (`a_release_found_done_is_closed_and_not_run_again` in
  `crates/sluice-conformance/tests/conformance/run_life.rs`)
