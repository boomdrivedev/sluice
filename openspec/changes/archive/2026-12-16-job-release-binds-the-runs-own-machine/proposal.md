## Why

On a pool's runner GitHub makes for one run, the machine holds the
branch's sandbox, and the checks and the checkout's release command run
under the open executor
(`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@0ca915b0a864`).
`sluice job run --own-machine` binds its instance on the run's own
machine, but `sluice job release` takes no `--own-machine`. The release
that sluice's action runs after the job's own steps binds the shared
machine, so its release command runs under the executor the policy
names: refused on Linux, where sluice builds no sandbox, and in
`sandbox-exec` on macOS. The release then runs under another executor
than the checks it follows
(`a-release-command-runs-under-its-checks-executor-and-may-run-again@609ca25759ff`).

## What Changes

- `sluice job release` takes `--own-machine`, with the meaning
  `sluice job run --own-machine` has. One flag serves both commands, and
  the one function that binds a pool's job's instance binds the run's
  own machine for either.
- `sluice job setup`, `sluice job sign` and `sluice job record` take no
  `--own-machine`: none runs a check or a release command, so none reads
  the machine.
- sluice's action passes `--own-machine` to `sluice job run` and to
  `sluice job release` on a GitHub-hosted runner, and to neither on any
  other runner.
- The site's reference of commands names `--own-machine` on
  `sluice job release`.

Out of scope:

- The network limit on the run's own machine
  (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@09f8c603e3f9`,
  proposed): a run on its own machine still refuses a policy naming
  `network = "denied"` or `"localhost"`. It waits on the fix that takes
  that version up once the person accepts it.
- sluice's action, in `boomdrivedev/sluice-action`, whose own unit
  passes `--own-machine` to both commands.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `actions-pool`: `sluice job release --own-machine` releases the
  checkout on the run's own machine, under the open executor, and
  sluice's action passes `--own-machine` to `sluice job release` as it
  does to `sluice job run`.

## Impact

- `crates/sluice/src/lib.rs`: `JobCommand::Release` takes the flag
  `JobCommand::Run` takes.
- `crates/sluice/src/job.rs`: `bound_instance` binds the run's own
  machine for either command.
- `site/src/content/docs/reference/commands.md`.
