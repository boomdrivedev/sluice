## Context

`main.rs` binds a pool's job's repository with the instance that
`job::bound_instance` gives from the parsed command. That instance's
machine is read in three places, all in `crates/sluice/src/profiles`:
`Tests::start` and `Tests::unmet` choose the checks' executor with it,
and the release closure that `Bound::open_with` builds passes it to
`release_request`. So a command binds the run's own machine for what it
runs only where it starts a run or releases a checkout.

## Goals / Non-Goals

**Goals:**

- `sluice job release --own-machine` binds the instance on the run's own
  machine, as `sluice job run --own-machine` does, by the same flag and
  the same function.
- Without the flag, `sluice job release` binds the instance as the
  host's settings read it, as now.

**Non-Goals:**

- The network limit on the run's own machine, and the workflows
  `sluice init actions` writes.

## Decisions

1. **One flag, declared once.** The flag is a `clap::Args` struct,
   `JobMachine`, holding `own_machine` and its help, flattened into
   `JobCommand::Run` and `JobCommand::Release`. `JobCommand::own_machine`
   reads it, naming every command, so a new `sluice job` command decides
   whether it takes the flag. `bound_instance` binds the run's own
   machine wherever `own_machine` is true, and has no arm of its own for
   either command.
   - Not taken: a second `own_machine: bool` on `Release`, with its own
     help. It would give one meaning two texts that can drift.
   - Not taken: `--own-machine` on `sluice job` itself, before the
     command. `setup`, `sign` and `record` would then take a flag that
     changes nothing they do, and the action's calls would change shape.
2. **Only `run` and `release` take it.** `setup` reads the policy, `sign`
   reads the report and the combination's tree and runs nothing of it,
   and `record` writes records. None starts a run or releases a
   checkout, so none reads the machine
   (`a-launched-run-runs-in-one-job-and-is-signed-in-another@f2ca38c4e15a`).
3. **The release follows its checks' executor.** A release command runs
   under the executor and limits of a check
   (`a-release-command-runs-under-its-checks-executor-and-may-run-again@609ca25759ff`),
   and on the run's own machine the checks run under the open executor
   (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@0ca915b0a864`).
   So the release on that machine runs under the open executor too, and
   only the workflow's runner states the machine.

## Risks / Trade-offs

- A release on a GitHub-hosted runner by a sluice before this fix
  refuses `--own-machine` as an unknown flag. sluice's action installs
  the sluice its release names, so the action passes the flag only with
  a sluice that takes it.
