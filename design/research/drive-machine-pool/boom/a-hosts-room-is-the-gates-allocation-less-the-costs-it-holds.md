## Context and problem statement

A host's room is its bound less the runs that it holds, and each run gets the cores that sluice may use divided by the bound (`the-hosts-bound-is-one-count-that-sluice-host-keeps`, `each-run-gets-the-cores-sluice-may-use-divided-by-the-bound`). A run of format checks and a run of release builds count the same. On 18 cores with a bound of 4, four runs of format checks fill the bound and use about 4 cores. Four release builds also fit the bound, and memory is never counted, so their links can push the host into swap. The lead gives a run to a pool at the first round that finds no host with room, so a run that a host frees within a minute goes to a pool's cold machine (`a-pool-gets-a-run-only-when-no-live-host-has-room`). An adversarial review of the code found each of these on 2026-12-15.

## Considered options

1. The gate's allocation of cores and memory on each host, each check's declared cost against it, and a wait before a pool.
2. The count of runs, with only a wait before a pool.
3. The host's load, read at each start.

## Decision outcome

Option 1. The person chose it from the researcher's options on 2026-12-15.

1. The operator of a host sets the gate's allocation in the host's sluice settings: `[runs] cores` and `[runs] memory`. The allocation is what sluice may give the gate's runs, and never the size of the machine. Agents and every other program keep the rest. sluice refuses an allocation larger than the machine has.
2. A repository's policy declares the cost of a check, by its task or its tag, in `[costs]`: cores, and memory where it counts. A run costs the largest cost of its checks. A check with no declared cost costs the allocation's cores divided by `[runs] max`, and no memory.
3. A run starts only while the costs that the host holds, with the run's own, fit the allocation. The run's tools get the cores of its cost.
4. sluice records each check's CPU time, peak memory and wall time with its outcome, and shows each declared cost beside what it measured. The repository sets its costs from those measurements. sluice reads no load to decide.
5. A host's sign of life carries its allocation and the costs that it holds.
6. A run that no host has room for waits. The lead gives it to a pool that starts a job for each run only after it has waited longer than that pool's usual time from dispatch to start, the median of the pool's starts in sluice's records. A pool with no recorded start makes no run wait.

```toml
# the host's sluice settings: the gate's allocation
[runs]
cores = 12
memory = "48G"

# the repository's policy
[costs]
"#check-static" = { cores = 1 }
"cli:dist-*" = { cores = 8, memory = "12G" }
```

- Not taken: option 2. A run of format checks and a run of release builds still count the same.
- Not taken: option 3. A start then depends on what other programs do at that moment, so two rounds of one combination decide differently, and no other build system admits work by load.

## Consequences

- Good: the gate's share of a host is one place, and a heavy check counts as heavy.
- Good: a run waits for a host that frees soon, and pays for a pool only when the wait costs more than the pool's start.
- Bad: each repository keeps the costs of its heavy checks, and a wrong cost over- or under-fills the host until the measurements correct it.
- Bad: programs that the gate does not start, such as agents' builds, stay outside the count; the allocation is the only line between them and the gate.
