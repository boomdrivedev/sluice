# Proposal

## Why

A host's room is a count of runs, `[runs] max` less the runs it holds,
and each run gets the cores sluice may use divided by that count. A run
of format checks and a run of release builds count the same, memory is
never counted, so four release builds can push a host into swap while
four format checks leave most of its cores idle; and the lead gives a run
to a pool the first round that finds every host full, so a run a host
frees a minute later goes to a pool's cold machine. The person chose the
fix on 2026-12-15 (`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`):
the gate's allocation of cores and memory on each host, each heavy
check's declared cost against it, and a wait before a pool.

## What Changes

- The host's settings give the gate's allocation: `[runs] cores`, as
  today, and a new `[runs] memory`. Memory sluice may use is the host's
  limit where it gives one, else `[runs] memory`, else all the host's
  memory; stated memory sluice cannot honour is refused.
- A repository's policy gains `[costs]`: the cost of a check, by its
  task, a pattern of tasks or its tag, in `cores` and, where it counts,
  `memory`.
- A run costs the largest cores and the largest memory of its checks. A
  check with no declared cost takes the even share: the allocation's
  cores divided by `[runs] max`, and no memory. A cost larger than the
  allocation takes the whole allocation.
- **BREAKING** A run starts only while the costs the host holds, with
  the run's own, fit the allocation, in cores and in memory; the count
  of runs no longer decides. The order runs take room in stands, and no
  run passes the one room is owed to. `[runs] reserved` keeps that many
  even shares of cores for submissions.
- **BREAKING** Each run is given the cores of its cost, as
  `SLUICE_JOBS` and moon's `--concurrency`, in place of the cores divided
  by the bound.
- A waiting `sluice exec` or `sluice preview` says
  `waiting: the host is full` in place of `waiting: the host is at its
  bound`.
- sluice records each check's CPU time and peak memory beside its wall
  time and outcome, on hosts and in a pool's signed result; on a host
  that hides its processes' environments, as macOS does, a run under
  moon keeps the run's figures and each check the reason it has none. A
  new
  `sluice costs <branch>` shows each of the branch's checks' declared
  cost beside what its last runs measured. Measurements decide nothing.
- A host's sign of life carries its allocation, the cores and memory its
  runs hold, and its even share. `sluice overview` shows each host's
  cores and memory held of its allocation, and its `room` gives the
  host's cores and memory beside the counts of runs it gives today.
- The lead reads each live host's room against the run's cost on that
  host. While a live host that can take a run is full, the run waits the
  pool's usual time from dispatch to start, the median of the pool's last
  twenty starts in the branch's records, before the pool takes it. A pool
  with no recorded start makes no run wait.

Out of scope:

- `[place]`, where a check may run
  (`a-policy-lists-where-a-check-may-run@45e88444965b`), and with it a
  run that goes to a pool at once because its checks may run only in
  pools: they wait on the change that builds `[place]`.
- Telemetry of the cores and memory held: `sluice.host.running` and
  `sluice.host.bound` go on counting runs until a later change measures
  cores and memory.
- The board plugin's host line, which goes on reading the counts of
  runs in `room` until a later change shows cores and memory there.
- Holding a run to its declared memory: the executor's `memory` limit
  stays as it is.

## Capabilities

### New Capabilities

- `check-costs`: a repository's declared cost of each check, a run's
  cost from its checks, the CPU time and peak memory recorded with each
  check's result, and `sluice costs`, which shows them side by side.

### Modified Capabilities

- `run-bound`: the host's room is the gate's allocation of cores and
  memory less the costs it holds; memory joins the host's settings; each
  run is given the cores of its cost; the reserve is counted in even
  shares; no run passes the one room is owed to; a waiting check says
  the host is full.
- `run-claims`: a host's sign of life carries its allocation and the
  costs it holds; the lead reads a host's room against the run's cost;
  a run waits the pool's usual start time while a live host that can
  take it is full.
- `standing-executor`: the overview shows each host's cores and memory
  held of its allocation.
- `exec-checks`: the overview's `room` gives the host's cores and memory;
  the counts line says checks hold the queue back when the host has no
  room for a run of the even share.

## Impact

- Host settings and the room: `crates/sluice/src/instance.rs`,
  `crates/sluice/src/host_count.rs`,
  `crates/sluice/src/host_process/room.rs` and `protocol.rs`.
- Policy and the run's cost: `crates/sluice-core/src/policy.rs`,
  `crates/sluice-core/src/step.rs`, `session.rs`, `preview.rs`, and the
  hold in `crates/sluice-seams/src/lib.rs` and its fakes.
- The runner's cores and measurements: `crates/sluice/src/profiles/checks.rs`,
  `moon.rs`, `crates/sluice/src/runs.rs` (the supervisor samples its run's
  processes), the result line in `crates/sluice-core/src/records.rs`, and
  the signed statement in `crates/sluice/src/signing/statement.rs`.
- The lead's read of hosts and pools: `crates/sluice-core/src/step.rs`
  (`beat`, `launch_on_pools`, `poll`) and the branch's records document.
- Overview and a new command: `crates/sluice-core/src/overview.rs`,
  `crates/sluice/src/overview.rs`, `crates/sluice/src/lib.rs`.
- Site pages: `reference/configuration.md`, `reference/commands.md`,
  `guides/parallel-and-batch.md`, `guides/pools.md`, `guides/previews.md`;
  the `using-sluice` skill and its `references/exec.md`; the
  `setting-up-sluice` skill, its `references/profiles/peers.md` and an
  example policy.
- Sibling work that touches the same code: the held fix
  `fix/main--one-reading-of-which-hosts-can-take-a-run` rewrites the
  lead's read of which hosts can take a run, and
  `change/sluice-keeps-a-branchs-records-and-signs-of-life-in-its-store-alone`
  moves the sign of life and the branch's records into sluice's store.
  Whichever lands second carries the other's fields.
