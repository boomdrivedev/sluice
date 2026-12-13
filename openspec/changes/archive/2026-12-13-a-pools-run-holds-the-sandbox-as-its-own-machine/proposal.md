## Why

The Boomdrive flake's gate runs its Linux checks on GitHub's runners
through sluice's Actions pool, and its policy names `[executor] kind =
"sandbox"`. sluice builds its sandbox on macOS alone, so a pool's run on
Linux stops before its checks, and the run job installs Nix and sluice
but not devenv, the flake's toolchain. The decision
`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@54ff29c383d8`
settles it: a runner that GitHub makes for one run, holding no identity
and no secret, is itself what the sandbox holds a shared host to, so
the run's checks run there under the open executor, and the run job
equips the policy's toolchain first
(`every-working-copy-is-equipped-by-one-sequence@690712ac387f`).

## What Changes

- `sluice job run` takes `--own-machine`: the machine it runs on was made
  for this one run and is gone after it. With it, a policy's `sandbox` is
  held by the machine, and the run's checks, and its checkout's release
  command, run under the open executor. Each result records the open
  executor's grant, `open:1`, so a pool's results are never weighed with
  a sandboxed host's (`a-keys-results-are-weighed-only-under-one-grant`).
- A memory or network limit the open executor cannot hold is refused
  before anything runs, as on any host. A policy naming the container
  executor is refused as before.
- The run jobs of `sluice.yml` and `sluice-pr.yml` pass `--own-machine`
  on a GitHub-hosted runner, and only there: a self-hosted runner a pool
  names may outlive its run.
- `sluice init actions` writes, in each run job, before the run, a step
  installing devenv where the policy's `[tests] toolchain` runs devenv.
  Nix is installed as before. Where the toolchain runs a program that is
  neither, `sluice init actions` says the runner must hold it.
- The run jobs restore and save no cache, so no check writes into
  another run.
- The site's guide to pools and its reference of commands say so.

Out of scope:

- A CodeBuild pool's run builds. A fleet's warm instance runs build after
  build and keeps the toolchain's store between them, so it is not the
  run's own machine, and its runs keep the executor the policy names. A
  Linux run under a policy naming the sandbox stays refused there. It
  waits on a change that builds the sandbox on Linux.
- A pool's run held from the network or under a memory limit. It waits
  on the same change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `actions-pool`: a run job on a GitHub-hosted runner holds the policy's
  sandbox as the run's own machine, running its checks under the open
  executor; its run jobs equip the policy's toolchain and keep no cache;
  `sluice init actions` writes the toolchain's steps from the policy.

## Impact

- `crates/sluice/src/profiles/checks.rs`: the executor a run is held to
  on the run's own machine, for its checks and its release command.
- `crates/sluice/src/instance.rs`, `crates/sluice/src/lib.rs`,
  `crates/sluice/src/main.rs`: `sluice job run --own-machine`, and the
  instance a pool's job binds.
- `crates/sluice/src/profiles/github/workflows.rs` and its templates
  `workflows/sluice.yml`, `workflows/sluice-pr.yml`;
  `crates/sluice/src/init.rs`: the run jobs' steps, from the policy.
- `site/src/content/docs/guides/pools.md`,
  `site/src/content/docs/reference/commands.md`.
- A repository with an Actions pool writes its workflows again with
  `sluice init actions --force` to take the new steps; until then
  `sluice init actions` reads them as differing.
