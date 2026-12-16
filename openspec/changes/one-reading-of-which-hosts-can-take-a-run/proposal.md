## Why

The research `research--how-the-familys-tools-run-in-github-actions`
read sluice's main at e375c58 against
`a-pool-gets-a-run-only-when-no-live-host-has-room@fb8c3fdc5c74`, and
found that the lead reads a host one way when it gives a run to a pool
and another way when it asks whether the run waits for a live executor.

- **A host that turned the run down keeps its room.** The lead's launch
  on a pool counted every live host's room, and never passed by a host
  the run's `declined` names. A host that turns a run down for want of
  a container engine, or a limit its executor cannot hold, still had
  room by its sign of life, so the lead never gave the run to the pool,
  though no host would take it.
- **A host's `[runs] systems` was not read.** The launch read only the
  system a host is, from its sign of life. A host whose `[runs] systems`
  names the run's system counted for no room, so the lead gave the run
  to a pool while that host had room for it.

The read of whether a run waits for a live executor read both right. The
two were written apart, each with its own trust check and its own
reading of a host's sign of life.

## What Changes

- **One reading of the live hosts.** The lead reads every other host
  whose sign of life has not lapsed once, from that sign of life: its
  signer, the system it is, its `[runs] systems` and its room. A pool's
  job, which its pool stands for, and the lead itself are not among
  them.
- **One test of whether a host can take a run.** A live host can take a
  run when the run's `declined` does not name it, it signs as a signer
  the gate trusts for the run's system, and it runs that system by the
  rule each host holds itself to: the systems its `[runs] systems`
  names, or the one system it is where it names none. The launch on a
  pool counts a host's room for a run only where the host can take it,
  run by run. The read of whether a run waits for a live executor asks
  the same test.
- **One choice of the pool.** The first pool of the policy's order with
  a runner of the run's system and a signer the gate trusts, read the
  same by both.

No store schema changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `run-claims`: "Runs go to standing hosts before pools" counts the live
  hosts able to take a run, which the new requirement "A live host can
  take a run of its systems that it has not turned down" names, for the
  launch on a pool and the read of whether a run waits alike.

## Out of scope

- **The share nextest is given.** A run's share of the cores reaches
  cargo-nextest only as `NEXTEST_TEST_THREADS`, which nextest reads and
  `RUST_TEST_THREADS` it never reads. That is `devenv.nix`'s, and
  changes no requirement.
- **The overview's hosts.** `sluice overview` reads each host's sign of
  life to show it, and decides nothing.

## Impact

- `crates/sluice-core/src/step.rs`: `Sluice::live_hosts`,
  `LiveHost::takes`, `runs_of` and `pool_for`, read by
  `launch_on_pools` and `takeable`; `Sluice::runs_system` reads through
  `runs_of`.
- `site/src/content/docs/guides/pools.md`: a host that turned a run
  down leaves it to the pool, and a host's `[runs] systems` counts.
