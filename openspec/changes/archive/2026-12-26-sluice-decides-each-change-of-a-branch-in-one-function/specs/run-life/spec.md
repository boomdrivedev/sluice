## RENAMED Requirements

- FROM: `### Requirement: A run is in one of five states, written in its branch's home`
- TO: `### Requirement: A run is in one of five states, written in its branch's records`

## ADDED Requirements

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

## MODIFIED Requirements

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

## REMOVED Requirements

### Requirement: Each act leaves a proof the next reader checks

**Reason**: "Each act leaves a proof that the next reader checks" states
it for a branch's records as they are, without the scenarios that they
made untrue.

**Migration**: Read "Each act leaves a proof that the next reader
checks" in this spec.
