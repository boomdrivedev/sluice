## Why

A run that a branch's policy holds from the network reads its crates only
from the host's caches, so a check fails for a crate its lock names that
no build on the host had fetched, with nothing wrong in the code. On
flume's gate of main, #110, 2026-12-12, `root:lint` failed for
`redox_syscall` 0.9.5 and `winreg` 0.56.0. The equip sequence that makes
every working copy ready
(`every-working-copy-is-equipped-by-one-sequence@690712ac387f`) now ends,
before such a run, with a fetch of what the lock names into the host's
caches; sluice does not do it yet.

## What Changes

- Before a run whose policy holds it from the network
  (`[executor] network = false` or `"localhost"`), the equip sequence ends
  with one more step, `cargo fetch`, where the working copy's top holds a
  `Cargo.lock` beside its `Cargo.toml`. It follows `moon setup` under the
  moon runner and the toolchain under the command runner.
- The step fetches every package the lock names, for every platform, into
  the cargo home that the run's environment names, which the host declares
  as a cache. It asks cargo offline first and reaches the network only
  where the caches lack something, so a warm cache costs no network call.
- Every cargo call of the step carries `--locked`: the fetch never
  resolves a package the lock does not name and never writes the lock.
- The step runs as every other step does: outside the executor, with the
  environment a run starts from and the toolchain sourced, and without
  `PROTO_OFFLINE`. A fetch that fails, the registry refusing it among
  other causes, is a failed step: the run could not start, its tests are
  not run, and nobody is blamed.
- A working copy that sluice only reads in, a run that runs nothing, and a
  run that may reach the network are never fetched for.
- `sluice equip <branch>` runs the same step where the policy it reads
  holds runs from the network, so a place that Flume has sluice equip gets
  its crates before its first held run. Its `--json` document lists the
  step as `cargo fetch`.
- The site's equip and configuration pages and the plugins' references
  list the step.

Out of scope, each waiting on its own later change:

- Lock files of other package managers (`bun.lock`, `pnpm-lock.yaml`,
  `uv.lock`). No branch in the family holds a run from the network while
  its required checks read one; the change that holds such a run adds its
  lock's fetch beside the cargo one.
- A `Cargo.lock` below the working copy's top, a nested workspace or a
  test's fixture. No repository of the family has one in a gated
  workspace; a later change adds it when one does.
- A git dependency whose remote needs a credential that the run's
  environment lacks. Its fetch is refused like any other, a failed step;
  giving the fetch a credential waits on a change to how sluice host
  lends credentials to its steps.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `equip`: the sequence gains its last step, the fetch of the working
  copy's locked dependencies before a run held from the network, with
  what it fetches, how it asks the network, what it never writes, how it
  fails, where it never runs, and `sluice equip` running it where its
  policy holds runs.

## Impact

- `crates/sluice-seams/src/lib.rs`: `Equip` gains the network the
  branch's policy states for its runs.
- `crates/sluice-core/src/equip.rs`: `Sluice::equip` passes the policy's
  network to the check seam.
- `crates/sluice-fakes/src/lib.rs`: the fake check seam keeps the network
  it was asked with, as it keeps the rest of an `Equip`.
- `crates/sluice/src/profiles/checks.rs`: one test of whether a run is
  held from the network, read by both the offline word and the sequence;
  `Equipping` runs the fetch step last, through `Through::Running`; the
  check seam's `equip` builds its request with the policy's network.
- Site: `site/src/content/docs/reference/commands.md` and
  `site/src/content/docs/reference/configuration.md`.
- Plugins: `plugins/sluice/skills/using-sluice/references/exec.md` and
  `plugins/sluice/skills/setting-up-sluice/references/profiles/moon.md`.
- Flume reads `sluice equip --json`'s steps by whatever name they carry,
  so Flume needs no change. A host's warm cache costs one offline cargo
  call per held run; a cold one costs the downloads once.
