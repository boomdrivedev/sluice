## ADDED Requirements

### Requirement: A run on its own machine runs its checks under the open executor

`sluice job run --own-machine` SHALL hold a policy's `sandbox` by the
machine, made for the one run, and run the run's checks and its
checkout's release command under the open executor, each result under
its grant, `open:1`. Without `--own-machine`, it SHALL hold the run to
the executor the policy names, as any host does.
(`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@54ff29c383d8`)

#### Scenario: A sandboxed policy on the run's own machine

- **WHEN** `sluice job run --own-machine` starts the run a claim holds of
  a branch whose policy names `[executor] kind = "sandbox"` and
  `network = true`
- **THEN** each check runs with no sandbox around it, and the report's
  executor reads `open`, not confined, under the grant `open:1`
  (`a_run_on_its_own_machine_runs_under_the_open_executor` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: The release command on the run's own machine

- **WHEN** the checkout of that run is released, and the policy names a
  release command
- **THEN** the release command runs with no sandbox around it
  (`a_release_on_its_own_machine_runs_open` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A run job's machine that is not its own

- **WHEN** `sluice job run` starts the same run with no `--own-machine`
  on Linux
- **THEN** the run is refused before anything runs, saying the sandbox
  is not built on this host yet, as on any Linux host
  (`a_run_on_a_shared_machine_keeps_the_policys_executor` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A pool's results beside a sandboxed host's

- **WHEN** a key holds a fail of `a:test` that deneb ran under the
  sandbox, and a run on its own machine passes it, on a branch with
  `flaky = "fail"`
- **THEN** the run reads the test passed, and names no flake, since the
  two results are under two grants
  (`a_fail_under_another_grant_is_never_weighed_against_a_pass` in
  `crates/sluice-conformance/tests/verdicts.rs`)

### Requirement: A run on its own machine refuses a limit the open executor cannot hold

A run that `sluice job run --own-machine` starts under a policy naming a
memory limit, `network = "denied"` or `network = "localhost"` SHALL be
refused before anything runs, naming the limit, as on any host, and the
job's directory SHALL say why and hold no report. A policy naming the
container executor SHALL be refused as before.
(`a-run-is-recorded-with-what-its-executor-enforced@7fb45d1de721`)

#### Scenario: A network the open executor cannot hold

- **WHEN** the policy names `[executor] kind = "sandbox"` and
  `network = "localhost"`, and `sluice job run --own-machine` starts its
  run
- **THEN** nothing of the run runs, and its refusal names the network
  (`a_run_on_its_own_machine_refuses_what_the_open_executor_cannot_hold`
  in `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A memory limit, and the container executor

- **WHEN** the policy names a memory limit, or `kind = "container"`
- **THEN** nothing of the run runs, and its refusal names the memory
  limit, or the container executor not built yet
  (`a_run_on_its_own_machine_refuses_what_the_open_executor_cannot_hold`)

### Requirement: A run job runs on its own machine only on GitHub's runners

The run jobs of `sluice.yml` and `sluice-pr.yml` SHALL pass
`--own-machine` to `sluice job run` only where the runner is one GitHub
hosts, which GitHub makes for the one job. On a self-hosted runner a
pool names, which may outlive its run, they SHALL pass nothing, and the
run SHALL keep the executor the policy names.
(`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@54ff29c383d8`)

#### Scenario: The run jobs in the templates

- **WHEN** `sluice init actions` writes `sluice.yml` and `sluice-pr.yml`
- **THEN** each run job's `sluice job run` passes `--own-machine` when
  the runner's environment is `github-hosted`, and does not otherwise
  (`each_run_job_runs_on_its_own_machine_only_on_githubs_runners` in
  `crates/sluice/src/profiles/github/workflows.rs`)

### Requirement: A run job equips the toolchain its policy names

`sluice init actions` SHALL write, in each run job, after Nix's install
and before the run, a step that installs devenv where the policy's
`[tests] toolchain` runs devenv, and none where it runs another program
or the policy names no toolchain. Where the toolchain runs a program
other than devenv or nix, it SHALL say the runner must hold it.
(`every-working-copy-is-equipped-by-one-sequence@690712ac387f`)

#### Scenario: A toolchain that runs devenv

- **WHEN** the policy names `toolchain = ["devenv", "print-dev-env"]`
  and `sluice init actions` writes the workflows
- **THEN** the run job of `sluice.yml` and that of `sluice-pr.yml` each
  install devenv after Nix and before `sluice job run`, and no sign job
  does (`init_actions_equips_the_toolchain_the_policy_names` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: No toolchain, or nix's

- **WHEN** the policy names no toolchain, or
  `toolchain = ["nix", "print-dev-env"]`
- **THEN** the run jobs install Nix and no devenv
  (`init_actions_equips_the_toolchain_the_policy_names`)

#### Scenario: A toolchain of another program

- **WHEN** the policy names `toolchain = ["mise", "env"]`
- **THEN** the run jobs install Nix and no devenv, and `sluice init
  actions` says the runner must hold `mise`
  (`init_actions_equips_the_toolchain_the_policy_names`)

#### Scenario: A toolchain the workflows were not written for

- **WHEN** the workflows were written for a policy whose toolchain runs
  devenv, and the policy then names none
- **THEN** `sluice init actions` reads `sluice.yml` as differing and
  leaves it, and `--force` writes it with no devenv step
  (`init_actions_equips_the_toolchain_the_policy_names`)

#### Scenario: sluice forge check reads the toolchain at the branch's revision

- **WHEN** `main`'s policy names a pool on GitHub and a toolchain that
  runs devenv, and `main` holds `sluice.yml` as `sluice init actions`
  writes it for that policy
- **THEN** `sluice forge check main` reads the workflow as sluice writes
  it, and reads the same workflow with no devenv step as differing
  (`forge_check_reads_the_workflow_for_the_policys_toolchain` in
  `crates/sluice/src/profiles/github/tests.rs`)

### Requirement: A run job keeps no cache

A run job SHALL restore no cache that an earlier run saved and save none
that a later run restores, in every step sluice writes, so no check
writes into another run.
(`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@54ff29c383d8`)

#### Scenario: The run jobs in the templates

- **WHEN** `sluice init actions` writes `sluice.yml` and `sluice-pr.yml`
- **THEN** no step of their run jobs uses `actions/cache` or a cache of
  a setup action
  (`a_run_job_keeps_no_cache` in
  `crates/sluice/src/profiles/github/workflows.rs`)
