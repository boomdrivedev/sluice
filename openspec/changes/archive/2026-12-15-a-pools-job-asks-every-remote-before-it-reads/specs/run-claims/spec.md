## ADDED Requirements

### Requirement: A pool's job reads its claim's run as the remote holds it

`sluice job run`, `job sign` and `job record` SHALL each ask every
remote of the job's repository once before they read anything, and
SHALL read the branch, its records and the run their claim holds from
what that ask brought, never from a copy no ask filled. A refused ask
SHALL fail the command
(`a-head-and-a-candidate-are-fetchable-by-every-host-that-can-act-on-them@31f5f6683fe2`).

#### Scenario: Each job on a machine that holds nothing yet

- **WHEN** the lead dispatches a run of `main` under `pool/forge/1`, and
  the run job, the sign job and its record each run in a checkout that
  holds none of the remote's records
- **THEN** `sluice job run` finds the run and keeps its report, `job
  sign` signs its keys, and `job record` writes the run ended and
  closed under the claim
  (`a_pools_jobs_find_the_run_of_main_their_claim_holds_on_a_machine_that_holds_nothing`
  in `crates/sluice/tests/cli.rs`)

#### Scenario: A CodeBuild sign build's empty repository

- **WHEN** the sign build's repository names `origin` and holds nothing
  of it
- **THEN** `sluice job sign --build` and `job record --build` find the
  run the build names and end it under its claim
  (`job_record_build_ends_the_run_with_what_the_key_signed` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: No revision of the branch to read its remote from

- **WHEN** a repository names `origin`, holds no revision of `main`, and
  asks `main`'s remote
- **THEN** no remote is called and `main`'s records read empty; its ask
  of every remote makes one call, and `main`'s records read as origin
  holds them
  (`a_repository_that_holds_nothing_reads_the_records_once_it_asks_every_remote`
  in `crates/sluice/src/profiles/records.rs`)
