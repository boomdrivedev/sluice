## MODIFIED Requirements

### Requirement: A run on its own machine runs its checks under the open executor

`sluice job run --own-machine` SHALL hold a policy's `sandbox` by the
machine, made for the one run, and run the run's checks under the open
executor, each result under its grant, `open:1`.
`sluice job release --own-machine` SHALL release the checkout that run
kept on the same machine, its release command under the open executor.
Without `--own-machine`, each SHALL hold the run and its release to the
executor the policy names, as any host does.
(`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@0ca915b0a864`,
`a-release-command-runs-under-its-checks-executor-and-may-run-again@609ca25759ff`)

#### Scenario: A sandboxed policy on the run's own machine

- **WHEN** `sluice job run --own-machine` starts the run a claim holds of
  a branch whose policy names `[executor] kind = "sandbox"` and
  `network = true`
- **THEN** each check runs with no sandbox around it, and the report's
  executor reads `open`, not confined, under the grant `open:1`
  (`a_run_on_its_own_machine_runs_under_the_open_executor` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: The release command on the run's own machine

- **WHEN** `sluice job release --own-machine` releases the checkout of
  that run, and the policy names a release command
- **THEN** it binds the instance `sluice job run --own-machine` bound, on
  the run's own machine, and the release command runs with no sandbox
  around it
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

### Requirement: sluice's action runs on the run's own machine only on GitHub's runners

sluice's action SHALL pass `--own-machine` to `sluice job run` and to
`sluice job release` only where `RUNNER_ENVIRONMENT` is `github-hosted`,
a runner GitHub makes for the one job, and to neither on a self-hosted
runner, whose run keeps the policy's executor. No workflow
`sluice init actions` writes SHALL name it
(`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@0ca915b0a864`,
`a-tool-runs-in-a-workflow-only-as-one-step-of-its-own-action@12e7e66d6bbd`).

#### Scenario: The workflows

- **WHEN** `sluice init actions` writes `sluice.yml` and `sluice-pr.yml`
- **THEN** each `checks` job holds sluice's action as its one step, with
  no input naming the machine, and no line runs `sluice job`
  (`each_job_is_one_step_of_sluices_action` in
  `crates/sluice/src/profiles/github/workflows.rs`)

#### Scenario: A runner GitHub hosts, and a self-hosted one

- **WHEN** sluice's action runs a `checks` job on a runner whose
  `RUNNER_ENVIRONMENT` is `github-hosted`, and on a self-hosted runner
- **THEN** its `sluice job run` and its `sluice job release` pass
  `--own-machine` on the first and not on the second (the action's own
  test, in `boomdrivedev/sluice-action`, out of this change)

## ADDED Requirements

### Requirement: Only the commands that run a check or a release take --own-machine

Of the `sluice job` commands, `run` and `release` SHALL take
`--own-machine`, by one flag with one meaning. `setup`, `sign` and
`record`, which run no check and no release command, SHALL take none,
and SHALL bind the machine as the host's settings read it
(`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@0ca915b0a864`,
`a-launched-run-runs-in-one-job-and-is-signed-in-another@f2ca38c4e15a`).

#### Scenario: A command that runs nothing of the run

- **WHEN** `sluice job setup`, `sluice job sign` or `sluice job record`
  is given `--own-machine`
- **THEN** it is refused as a flag it does not take, and run without it,
  it binds the machine as the host's settings read it
  (`only_run_and_release_take_the_runs_own_machine` in
  `crates/sluice/src/job.rs`)
