## MODIFIED Requirements

### Requirement: A run's written end stands

A run written `ended` or `closed` SHALL never be written otherwise by any
reader, and a report that finds its run ended SHALL write nothing. Where
a landing finds no signed result the gate counts behind a passed run, the
run SHALL stand, and the combination SHALL read failed for the checks
with none, each with why. sluice SHALL open no follow-up run for them and
SHALL run nothing of the combination again for them (78; rule core.22;
`a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why`).

#### Scenario: A late report

- **WHEN** host A's claim on a run lapsed, the lead wrote the run
  `ended` with no outcome, and A then reads its run's report
- **THEN** nothing of A's report is written, and the run's end is the
  lead's
  (`s20_a_lapsed_claim_runs_again_elsewhere_and_its_late_report_is_not_written`
  in `crates/sluice-conformance/tests/peers.rs`)

#### Scenario: A passed run with no signed result

- **WHEN** a run of `bolt/x + #1` is written ended passed, and the
  landing reads no signed result behind `#gate`
- **THEN** nothing lands, `#1` is blamed once with `#gate` failed and
  why, the log's `unsigned` line names `#gate`, and no run of the
  combination is opened or started again in the rounds that follow
  (`an_unsigned_pass_ends_its_submission_once_with_why_and_runs_nothing_again`
  in `crates/sluice-conformance/tests/unsigned_pass.rs`)
