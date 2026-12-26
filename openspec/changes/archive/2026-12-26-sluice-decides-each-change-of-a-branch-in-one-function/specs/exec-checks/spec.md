## ADDED Requirements

### Requirement: exec says how its checks ended before it records them

`sluice exec` SHALL say how its checks ended before it records their
results. It SHALL then say what was recorded. Where the store took only
some of the results, it SHALL say `not all recorded`, with how many
stand and why. The recording SHALL not change the checks' exit code.

#### Scenario: A run that the store takes in part

- **WHEN** 201 checks of a run passed, and the store takes the event of
  the first 200 and refuses the next
- **THEN** exec says that the results were not all recorded, that 200
  stand and why, and exits 0 (`a_run_recorded_in_part_says_so` in
  `crates/sluice/tests/in_process/exec.rs`)

### Requirement: Ctrl-C leaves a recording that waits to sluice host

Where a command is stopped after its checks ended and before the store
took their results, it SHALL say that they are not recorded yet and that
`sluice host` goes on recording them. It SHALL exit with the checks'
exit code, and `--json` SHALL give the words as `not_recorded_yet`.

#### Scenario: The store is away

- **WHEN** a run's checks passed, the store does not answer, and the
  command is stopped with Ctrl-C
- **THEN** it says that the results are not recorded yet and exits 0,
  and `sluice host` records them once the store answers
  (`a_caller_that_stops_while_the_store_is_away_has_the_checks_exit` in
  `crates/sluice/tests/in_process/exec.rs`)
