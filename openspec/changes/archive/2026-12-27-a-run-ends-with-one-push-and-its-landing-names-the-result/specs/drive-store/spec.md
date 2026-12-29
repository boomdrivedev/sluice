# Spec Delta

## ADDED Requirements

### Requirement: The end of a run says whether its files were pushed

sluice SHALL write `files_pushed` on each `v8.RunFinished`: true where the
run's push wrote its files and its signed result, false where the run has
files and no push wrote them, and null where no result names a file. A
`v8.RunFinished` with no `files_pushed` SHALL read as not pushed.

#### Scenario: An event with no word of it

- **WHEN** a store holds a `v8.RunFinished` with no `files_pushed`, whose
  signed result names a file
- **THEN** the store reads as it is, and the run reads as not pushed

### Requirement: A request for a check says whether it asks again

sluice SHALL write `run_again` on each `v8.CheckRequested`, true where it
was asked with `--again`. Such a request SHALL have a `check_request_id` of
its own, which the `v8.RunPlanned` of its runs name. A `v8.CheckRequested`
with no `run_again` SHALL read as not asked again.

#### Scenario: The request and its run

- **WHEN** `sluice check 4f1c9ae --check cli:build --again` is planned
- **THEN** the store holds a `v8.CheckRequested` with `run_again` true, and
  one `v8.RunPlanned` of its `check_request_id` with `ignore_cache` true

### Requirement: A failed push is a run lost for it

sluice SHALL write a run whose push did not finish as one `v8.RunLost` with
the reason `push_failed`, what the command said in `error_message`, no
`failed_step`, and the hash of what the checks printed as on any end. It
SHALL write no `v8.RunResultSigned` of that run.

#### Scenario: A push that exits 1

- **WHEN** a host's push says "quota exceeded" and exits 1
- **THEN** the store holds one `v8.RunLost` of the run with `push_failed`
  and those words, no `v8.RunFinished` and no `v8.RunResultSigned` of it
