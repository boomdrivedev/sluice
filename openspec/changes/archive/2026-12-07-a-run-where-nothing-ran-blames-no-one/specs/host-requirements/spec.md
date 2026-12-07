## MODIFIED Requirements

### Requirement: A run started under a claim taken without the look reads the host first

When a run is started under a claim this host's look did not precede, a
pool's job above all, whose start is its claim (88), the start SHALL
read the host as the look before a claim does, before it makes the
checkout. Where the host cannot meet what the run needs, every test of
the run SHALL be listed as not run with the reason, reported as its
executor's own, and the run read as one whose tests could not be
started (114, 139; `a-run-whose-gate-never-started-blames-no-one`).

#### Scenario: A pool's machine with no engine

- **WHEN** `main`'s policy says `docker = true`, the lead launched the
  run on a pool, and no engine answers on the machine the job runs on
- **THEN** no checkout is made, each test of the run is not run saying
  no container engine answers there, nothing is recorded under any key,
  nobody is blamed, the run counts toward no runs in a row, and the
  machine's failure to start is kept at its executor
  (`a_pools_job_on_a_machine_with_no_engine_runs_nothing_and_counts_toward_nothing`
  in `crates/sluice-conformance/tests/engine.rs`)

#### Scenario: The engine went between the claim and the start

- **WHEN** a run was claimed in one round and is started in a later
  one, and the host's engine stopped answering in between
- **THEN** no checkout is made and the run is recorded as one whose
  tests could not run, with the reason

#### Scenario: A host that meets what the run needs

- **WHEN** a pool's job starts a run of `main` and the machine's engine
  answers
- **THEN** the run's tests start as before
