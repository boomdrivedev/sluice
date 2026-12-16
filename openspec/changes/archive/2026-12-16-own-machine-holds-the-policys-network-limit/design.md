## Context

`choose` in `crates/sluice/src/profiles/checks.rs` picks a run's
executor from the policy's limits and the instance's machine, and
refuses before anything runs a limit that executor cannot hold. Three
callers read it: `Tests::start` and `Tests::unmet` for a run's checks,
and `release_request` for the checkout's release command. On the run's
own machine `choose` already takes a policy's `sandbox` as the open
executor, and the open executor then refuses a memory limit and a
network held to `"denied"` or `"localhost"`.

`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@09f8c603e3f9`,
item 3, says the machine holds the network limit, as it holds the
sandbox, and a memory limit the runner cannot hold is refused as on any
host.

## Goals / Non-Goals

**Goals:**

- On the run's own machine a policy's network limit is held by the
  machine: `sluice job run --own-machine` and
  `sluice job release --own-machine` run under the open executor and
  refuse nothing for it.
- A memory limit and the container executor stay refused there.
- A machine that outlives its run refuses the network as before.

**Non-Goals:**

- sluice's policy, the workflows `sluice init actions` writes, and
  sluice's action.
- The fetch of a held run's locked crates.

## Decisions

1. **The machine holds the network for any executor the policy names.**
   On the run's own machine `choose` reads no network limit, whether the
   policy names `sandbox` or `open`: the machine is what holds it, and
   the executor kind does not change what the machine is. A memory limit
   is still refused, and the refusal of one under `sandbox` still says
   the machine holds the sandbox, so the reader sees why the open
   executor runs.
   - Not taken: take the network as held only under `sandbox`. A policy
     naming `open` with `network = "localhost"` would be refused on the
     same machine that runs a sandboxed policy's checks with the network
     open, and the ruling makes no such split.
2. **The run is recorded with what its executor held.** The report's
   executor reads `open`, not confined, under `open:1`, with no network,
   as every open run's does, since the open executor held the run to
   nothing (`a-run-is-recorded-with-what-its-executor-enforced@7fb45d1de721`).
   The first half of that claim, that an executor that cannot hold a
   stated limit refuses the run, gives way on this machine to the
   decision above, which says the machine holds it.
   - Not taken: record the policy's network on the report. sluice would
     claim a limit no executor enforced.
3. **The run is not told it is offline.** `PROTO_OFFLINE=1` goes only to
   a run the sandbox holds from the network, as now. The word is for a
   run the sandbox would refuse a lookup
   (`a-sandboxed-run-writes-only-where-its-profile-allows@4735b5caf8bd`);
   the run on its own machine is not sandboxed, and the decision's
   consequences name that it is not told.
4. **The fetch stays keyed on the policy.** Equipping fetches a held
   run's locked crates where the policy holds the network, on every
   machine (`every-working-copy-is-equipped-by-one-sequence@690712ac387f`).
   On the run's own machine the fetch runs once on a cold runner and the
   checks then build from what it fetched.
   - Not taken: skip the fetch on the run's own machine. Equipping would
     read the machine, and `equip`'s requirement, which keys the fetch on
     the policy alone, would split by machine for the cost of one cargo
     call.

## Risks / Trade-offs

- A check on the run's own machine that reaches the network does so
  where a host would keep it from it, so a check that passes there and
  needs the network fails on a host. The decision names this cost.
