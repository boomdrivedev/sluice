## RENAMED Requirements

- FROM: `### Requirement: A run on its own machine refuses a limit the open executor cannot hold`
- TO: `### Requirement: A run on its own machine refuses a memory limit the runner cannot hold`

## MODIFIED Requirements

### Requirement: A run on its own machine runs its checks under the open executor

`sluice job run --own-machine` SHALL hold a policy's `sandbox` and
network limit by the machine and run its checks under the open
executor, each result under `open:1`, telling no check it is offline;
`sluice job release --own-machine` SHALL run the release command so. Without the flag, each SHALL keep the policy's executor.
(`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@09f8c603e3f9`,
`a-release-command-runs-under-its-checks-executor-and-may-run-again@609ca25759ff`)

#### Scenario: A sandboxed policy on the run's own machine

- **WHEN** `sluice job run --own-machine` starts the run a claim holds of
  a branch whose policy names `[executor] kind = "sandbox"` and
  `network = "localhost"`
- **THEN** each check runs with no sandbox around it, its command gets
  no `PROTO_OFFLINE`, and the report's executor reads `open`, not
  confined, holding no network, under the grant `open:1`
  (`a_run_on_its_own_machine_runs_under_the_open_executor` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: The release command on the run's own machine

- **WHEN** `sluice job release --own-machine` releases the checkout of
  that run, and the policy names a release command
- **THEN** it binds the instance `sluice job run --own-machine` bound, on
  the run's own machine, and the release command runs with no sandbox
  around it and no `PROTO_OFFLINE`
  (`a_job_release_on_its_own_machine_binds_its_instance_so` in
  `crates/sluice/src/job.rs`; `a_release_on_its_own_machine_runs_open`
  in `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A run job's machine that is not its own

- **WHEN** `sluice job run` starts the same run with no `--own-machine`
  on Linux
- **THEN** the run is refused before anything runs, saying the sandbox
  is not built on this host yet, as on any Linux host
  (`a_run_on_a_shared_machine_keeps_the_policys_executor` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A release on a machine that is not its own

- **WHEN** `sluice job release` releases a checkout with no
  `--own-machine`
- **THEN** it binds the machine as the host's settings read it, and the
  release command runs under the executor the policy names, on macOS in
  the sandbox
  (`a_job_release_on_its_own_machine_binds_its_instance_so` in
  `crates/sluice/src/job.rs`)

#### Scenario: A pool's results beside a sandboxed host's

- **WHEN** a key holds a fail of `a:test` that deneb ran under the
  sandbox, and a run on its own machine passes it, on a branch with
  `flaky = "fail"`
- **THEN** the run reads the test passed, and names no flake, since the
  two results are under two grants
  (`a_fail_under_another_grant_is_never_weighed_against_a_pass` in
  `crates/sluice-conformance/tests/verdicts.rs`)

### Requirement: A run on its own machine refuses a memory limit the runner cannot hold

A run that `sluice job run --own-machine` starts under a policy naming a
memory limit SHALL be refused before anything runs, naming the limit, as
on any host, and the job's directory SHALL say why and hold no report.
A policy naming the container executor SHALL be refused as before. A
network limit SHALL refuse nothing there.
(`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@09f8c603e3f9`,
`a-run-is-recorded-with-what-its-executor-enforced@7fb45d1de721`)

#### Scenario: A memory limit, and the container executor

- **WHEN** the policy names a memory limit, or `kind = "container"`,
  and `sluice job run --own-machine` starts its run
- **THEN** nothing of the run runs, and its refusal names the memory
  limit, or the container executor not built yet
  (`a_run_on_its_own_machine_refuses_a_memory_limit_and_holds_the_network`
  in `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A network limit on the run's own machine

- **WHEN** the policy names `network = "denied"` or `"localhost"`, its
  executor `sandbox`, `open` or none, and `sluice job run --own-machine`
  starts its run
- **THEN** the run is not refused, and runs under the open executor
  (`a_run_on_its_own_machine_refuses_a_memory_limit_and_holds_the_network`)

#### Scenario: A network the open executor cannot hold

- **WHEN** the policy names `kind = "open"` and `network = "localhost"`,
  and a run starts with no `--own-machine`, on a machine that outlives it
- **THEN** nothing of the run runs, and its refusal names the network
  (`the_open_executor_refuses_what_it_cannot_hold`)
