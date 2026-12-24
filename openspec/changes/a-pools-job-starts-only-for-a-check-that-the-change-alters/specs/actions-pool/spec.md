# Spec Delta

## ADDED Requirements

### Requirement: A run job's report never says that a check is unaffected

A check that a pool's run was given and that its job signed nothing for
SHALL have no outcome, whatever the run job's report says, since the
combination's code ran beside it. Only the leading host's own affected
reading SHALL say that the combination cannot change a check.

#### Scenario: A report that passed and named no check

- **WHEN** `bolt/x` requires `a:test`, `#2` changes `a/lib`, and the run
  job hands over a report that passed, names no task, and has nothing
  signed
- **THEN** `a:test` has no outcome, a job of a follow-up run holds it,
  and nothing lands before `a:test` passes signed
  (`a_run_jobs_report_never_passes_an_unsigned_check` in
  `crates/sluice-conformance/tests/run_life/pool_reading.rs`)
