## Why

sluice's own policy names `[executor] kind = "sandbox"` and
`network = "localhost"`. On a GitHub-hosted runner,
`sluice job run --own-machine` refuses that policy before anything runs,
since the open executor cannot keep a run off the network, so no pool
run of sluice's own branches runs at all.

The person ruled on 2026-12-16 that on the run's own machine the machine
itself meets the network limit, as it meets the sandbox: it holds no
identity and no secret, nothing it reaches outlives the run, and the
pool's results count only through the sign job's signature. Item 3 of
`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@09f8c603e3f9`,
which amends `@0ca915b0a864`, says so, and keeps a memory limit the
runner cannot hold refused, as on any host.

## What Changes

- On the run's own machine, `sluice job run --own-machine` and
  `sluice job release --own-machine` take a policy's `network = "denied"`
  or `"localhost"` as held by the machine, and run under the open
  executor. The run's command is not told it is offline.
- A memory limit, and the container executor, stay refused there before
  anything runs.
- On every other machine nothing changes: the open executor still
  refuses a network it cannot hold.
- The site's reference of commands, the pools guide and the
  configuration reference say what the machine holds.

Out of scope:

- sluice's policy in `.config/sluice.toml` and the workflows
  `sluice init actions` writes, which stay as they are.
- sluice's action, in `boomdrivedev/sluice-action`, which already passes
  `--own-machine` on a GitHub-hosted runner alone.
- The fetch of a held run's locked crates, which the policy's network
  keys on every machine, as `equip` says.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `actions-pool`: on the run's own machine the machine holds a policy's
  network limit, the run is not told it is offline, and only a memory
  limit and the container executor are refused there.

## Impact

- `crates/sluice/src/profiles/checks.rs`: `choose` refuses a network
  limit only on a machine that outlives its run; its tests.
- `crates/sluice/src/instance.rs`: `Machine`'s comment.
- `site/src/content/docs/reference/commands.md`,
  `site/src/content/docs/guides/pools.md`,
  `site/src/content/docs/reference/configuration.md`.
