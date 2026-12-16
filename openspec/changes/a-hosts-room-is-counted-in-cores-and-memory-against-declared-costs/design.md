# Design

## Context

See proposal.md for why. The claims this change builds are
`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`,
`the-hosts-bound-is-one-count-that-sluice-host-keeps@ac1430f89f7b`,
`each-run-gets-the-cores-of-its-cost@8dc90c05b3bb` and
`a-pool-gets-a-run-only-when-no-live-host-has-room@1ae7e9f4251b`.

Where the code stands:

- `Instance` (`crates/sluice/src/instance.rs`) reads `[runs] max`, `cores`
  and `reserved`; `processors` is the cores sluice may use (the host's
  affinity or quota, else `cores`, else all), and `jobs()` is
  `processors / bound`, handed to every runner as `SLUICE_JOBS` and to
  moon as `--concurrency` (`profiles/checks.rs` `environment`,
  `profiles/moon.rs` `exec_argv`). Nothing reads the host's memory.
- `Room` (`host_process/room.rs`) counts runs against `bound`, through the
  host's registry (`host_count.rs`, one `Entry` per running check) so a
  new host process counts the runs that outlived the last. It keeps the
  turn between combinations and sessions, the share between
  repositories, sessions' order of waiting, the reserve, and each wait.
  `Tests::hold(kind, branch)` in `sluice-seams` is the hold the core
  asks for; it knows nothing of a run's checks.
- The policy (`sluice-core/src/policy.rs`) has no `[costs]`; `FileForm`
  refuses unknown tables. `parse_size` reads `"12G"`, and a private
  `glob` matches branch patterns. Tags expand to tasks only inside the
  moon runner, after the room is held.
- The supervisor (`runs.rs`, `sluice supervise`) starts a run's command
  through `weir_resident::children::Direct` and polls it every 100 ms.
  Nothing measures CPU time or memory. moon's run report gives each
  task's wall time, which becomes `TaskResult.took_ms` and
  `ResultLine.took_ms`, and a pool's signed `RunResult.took_ms`.
- The sign of life (`step.rs` `beat`) is an ad hoc JSON document,
  `{host, signer, system, systems, held, bound, at}`. The lead's
  `launch_on_pools` reads each live host's room as `bound - held` and
  gives a run to the first pool in the policy's order the same round it
  finds no room. A pool run's `claim.dispatched` and `running` are on its
  `SystemRun`, and dropped with its candidate; no history of a pool's
  starts is kept.
- `sluice overview` shows each host's `held` and `room` (`HostView`) and
  a top-level `room`, `{bound, queue, sessions, reserve}`, which the board
  plugin reads.

Sibling work: the held fix `fix/main--one-reading-of-which-hosts-can-take-a-run`
on main rewrites which live hosts the lead counts as able to take a run
(their `systems`, a run they declined) in `step.rs` and run-claims'
"Runs go to standing hosts before pools". This change leaves that
requirement's text alone and reads room only for the hosts that reading
gives. `change/sluice-keeps-a-branchs-records-and-signs-of-life-in-its-store-alone`
moves the sign of life and the branch's records into sluice's store.
Whichever of these lands second carries the other's fields.

## Goals / Non-Goals

**Goals:**

- One count of cores and memory per host, decided only from declared
  costs, with every ordering rule the room keeps today unchanged.
- Each check's CPU time and peak memory, cheap enough to take on every
  run, and shown beside its declared cost, on every host that lets
  sluice tell a check's processes; elsewhere the run's figures, and the
  reason each check has none.
- A run waits for a host that frees soon, and goes to a pool once the
  wait would cost more than the pool's start.

**Non-Goals:**

- Holding a run to its memory: the count only counts it.
- Expanding a tag to its tasks before the room is held.
- Any read of load or of measured figures to decide a start.

## Decisions

### 1. The allocation: `[runs] cores` as it is, `[runs] memory` beside it

Memory mirrors cores: the host's limit where it gives one (a cgroup's
`memory.max` on Linux), else `[runs] memory`, else all the host's memory,
and stated memory is refused where the host already limits sluice, as
stated cores are. The host's memory and its cgroup limit come from
`sysinfo` (`System::total_memory`, `cgroup_limits`), already in the lock
through `weir-resident`; sluice takes it as a direct dependency. `[runs]
max` stays: it divides the allocation's cores into the even share, and
its default stays a quarter of the cores.

Alternatives: let stated memory narrow a cgroup's limit, which the
claims allow; not taken, so cores and memory follow one rule and a
reader learns it once. Read `hw.memsize` and `/proc/meminfo` by hand;
not taken, since `sysinfo` is in the tree and also serves the
measurements (decision 6).

### 2. A cost is two numbers, resolved on the host that holds it

`Cost { cores, memory }` lives in `sluice-seams`. The core works out a
run's declared part from the policy at the branch's revision and the
run's checks: the largest declared cores and memory, and whether any
check has none. A host resolves that to a cost with its own allocation:
a check with no cost takes the host's even share, and a cost above the
allocation is cut to it. One function in `sluice-core` does the
resolving, so the room and the lead's read of another host's sign of
life agree. `Tests::hold` takes the declared part and answers the cost
it held; the runner gives the held cores as `SLUICE_JOBS` and
`--concurrency`. `equip`, `reads` and a release keep the even share:
they are no run of checks.

### 3. A key names a check as the run holds it

`[costs]` keys match a check as the run's request names it: a gate's
entry (a task or a `#tag`), or for a session's run again, a task. A task
key matches the same task, a pattern matches through the policy's
existing `glob`, made shared, and a tag key matches the same tag. One
matcher serves `[costs]` now and `[place]`
(`a-policy-lists-where-a-check-may-run@45e88444965b`) when it is built.

Alternative: expand each tag to its tasks before the hold. Not taken:
tags expand in the runner at a checkout, and a combination's checkout is
made only after its room is held, so the room would wait on a `moon
query` at a tree it does not have.

### 4. The room counts costs, and its order stands

`Room` counts the cores and memory its parts and runs hold; each
registry `Entry` records its cost, and an entry that records none, an
older sluice's, counts as the even share. A part is held only where its
cost fits what is left, and the turn, the share between repositories
and sessions' order of waiting decide whose run is first exactly as
today. Where the first does not fit, nothing behind it is held: a
combination's wait records the cost of its last ask, so a session's run
starts only in room left after the reserve and after the waiting
combinations it would pass. The reserve is `reserved` even shares of
cores. A change of the allocation applies from the next admission, and a
run keeps the cores it started with
(`host-settings-apply-from-the-next-round@a3d1a59d18de`). The words of a
wait become `waiting: the host is full`.

Alternative: let a smaller run take room a larger one waits for. Not
taken: a release build could wait for ever behind a stream of agents'
checks, and it breaks sessions' order of waiting
(`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@b0101a7ac57f`).

### 5. A cost larger than the allocation takes the whole allocation

Such a run counts as the whole of that part of the allocation its kind
may take and is given all that part's cores, so it runs once it can run
alone. A combination's run may take the whole allocation. A session's
or a preview's run may take the allocation less the reserve, which is
never a session's or a preview's
(`a-candidates-run-starts-first-and-takes-turns-with-sessions-runs@b0101a7ac57f`):
its cost is cut to that part, so an agent's check that declares more
than the reserve leaves still starts once the host holds no core, and a
combination may start in the reserve beside it. The room resolves each
ask on the part its kind may take, and the host's registry admits it
against the same part.

Alternatives: the host turns the run down, leaving it to a pool. Not
taken: `sluice exec` on a laptop, or a branch with no pool, would wait
for ever. A session's run larger than the room beside the reserve
takes the whole allocation, the reserve with it. Not taken: the reserve
keeps combinations from waiting behind a stream of agents' large
checks, and it is never a session's.

### 6. The supervisor samples its run's processes once a second

The run's supervisor reads, once a second, every live process descended
from the run's leader: its parent, its environment, its resident memory
(`sysinfo`), and its CPU time with that of the children it has waited
for (`proc_pid_rusage` on macOS, `/proc/<pid>/stat`'s `utime`, `stime`,
`cutime` and `cstime` on Linux). A process that has ended, or ends while
it is read, is left out, and its read decides nothing. The run's figures
count every process of it. A check's CPU time is the largest sum of its
processes' times seen at a reading, and its peak memory the largest sum
of their resident memory.

Under the moon runner a process counts toward the check of its nearest
ancestor, itself included, whose environment names `MOON_TARGET`, and
moon's own processes toward none. Under the command runner every process
counts toward the run's one check, on every host: it needs no read of an
environment.

A host may hide its processes' environments: macOS shows an unprivileged
process no other process's environment (`KERN_PROCARGS2` gives its
arguments alone, `ps -E` shows none, `sysinfo`'s `environ` is empty).
The supervisor judges a host by its read, never by its system's name:
where, under the moon runner, its read of a live process's environment
comes back empty or refused, the host hides them, and the supervisor
keeps that for the rest of the run. Its result file then holds the
run's figures and no check's, and gives each check the reason its
figures are absent, `unmeasured`: "this host hides other processes'
environments". The runner puts the run's figures on each check's
result beside that reason, as `run_cpu_ms` and `run_peak_memory`, so
every record of the result keeps them once the run's directory is gone. A check's figures are never zero, never a share of the
run's and never guessed. A missing figure decides nothing: the room
counts declared costs and reads no load
(`each-run-gets-the-cores-of-its-cost@8dc90c05b3bb`,
`a-hosts-room-is-the-gates-allocation-less-the-costs-it-holds@ac139e14d944`).

The supervisor writes each check's figures, or its `unmeasured` reason,
into its result file, and the runner puts them on each `TaskResult`
beside `took_ms`; the round writes them on each `ResultLine`, a signed
`RunResult` carries them, and `sluice status --json` gives them on each
row. No verifier, verdict or room reads them
(`a-runners-own-figures-are-shown-and-never-read@15463dbdf7a0`).

Alternatives for telling a check's processes where the environment is
hidden:

- A task's process tree, working folder or arguments. Not taken: two
  tasks with one folder and one command are told apart by nothing.
- moon's debug log, whose `Running command` line names each task's child
  by its process id and target. Not taken: moon writes its log to its
  standard error at the level it writes the file, so every run's output
  would carry it, and the line's shape is moon's to change.
- A check's share of the run's figures, by its wall time or otherwise.
  Not taken: a share is a guess, and a guess shown beside a declared
  cost would be read as a measurement.

Alternatives for the figures themselves: the run's `getrusage` after it
ends, exact but one figure for all its checks; moon's run report, which
holds wall time alone; a wrapper around each task, which moon has no
place for. Sampling misses at most the last second of a check's CPU
time, a spike of memory shorter than a second, and a process that lives
less than a second, which the costs it informs can bear.

### 7. `sluice costs <branch>` reads through the host process

The command reads the branch's policy at its revision, as this host last
fetched it, the gate's checks and, through a new query of the check seam,
`Tests::tasks_of`, the tasks each tag holds at that revision: the moon
runner reads them in a tree of the revision equipped through `Reading`,
as its affected reading does, and a runner that cannot say gives each
check as its own one task. It asks the host process for each task's last
twenty results on this host
(`the-host-process-verifies-each-result-once@66b7a3efe0ff`), a new ask,
`measured`, answered from the host process's index of this host's own
results logs: signers' results are no measure of this host. Cores are
CPU time over wall time, their median; memory the largest peak; wall time
the median. Replays, and results that carry no figures, are left out.
Where every result it holds of a task carries an `unmeasured` reason, the
command gives that reason for the task in place of what it measured.

Alternative: read the tasks each tag holds in the command's worktree, as
`sluice exec` plans its run. Not taken: the gate is the branch's at its
revision (`a-branchs-gate-is-read-from-its-current-revision@69972742d595`),
a worktree's own changes to its tags are not the gate's, and the command
then runs from any folder of the repository.

### 8. The sign of life carries the allocation, the holds and the even share

The beat gains `allocation {cores, memory}`, `holds {cores, memory}` and
`share`, and keeps `held` and `bound` for the leads of older sluices.
The lead parses a beat into a host's room; one with no `allocation`
counts as no room, so an older host is left to claim by itself.

### 9. A pool's usual start lives in the branch's records

`BranchDoc` gains `pool_starts`, each pool's last twenty times from
`claim.dispatched` to `running`, in seconds, appended where `poll`
writes a pool's run running. Its median, the lower middle for an even
count, is the pool's usual start. Alternative: read the branch's log;
not taken, since its `Running` line carries the round's time, not the
job's start, and no dispatch time.

### 10. The lead measures the wait on its own clock, in its own state

For each open run that a live host could take but none has room for,
the lead keeps when it last found room for it, or first saw it open, in
this host's own state, as it keeps when it first saw a host's sign of
life, so a host process that starts again keeps the measure
(`the-host-process-keeps-nothing-the-records-do-not-hold@f3fce0cc01d9`)
and a new lead measures afresh
(`a-taker-measures-the-lease-by-its-own-observation@03b43dc96d51`). It
takes the pool it would take, the first in the policy's order, and
dispatches once the wait passes that pool's usual start. A run no live
host can take, or bound for a pool with no usual start, goes at once.

### 11. The overview

`HostView` gains `allocation` and `holds`, and its text line gives the
cores and memory held of the allocation. The top-level `room` keeps its
counts of runs and gains `cores` and `memory`; the host line of
`sluice status` and `sluice overview` gives cores and memory held. The
counts line's "slots to agents' checks" reads room for a run of the
even share.

## Risks / Trade-offs

- [A cost set too low over-fills the host; too high leaves it idle] →
  `sluice costs` shows the measured figures beside each cost, and a check
  with no cost keeps today's even share.
- [A heavy task under a tag counts at the tag's cost] → a key names a
  check only as the gate names it; the configuration page says to require
  a heavy task by name, or cost its tag for it.
- [Sampling misses short processes' last second and short spikes] →
  figures inform costs and decide nothing; the cost is set with headroom.
- [On a host that hides its processes' environments, as macOS does, no
  check under the moon runner is measured] → the run's figures are kept,
  each check gives the reason it has none, and a missing figure decides
  nothing; `sluice costs` on a host that shows environments measures
  them.
- [A mixed-version fleet: an older host's sign of life has no
  allocation] → the lead counts it full, so a run waits the pool's usual
  start, while the older host still claims it by its own room.
- [The board's "held back" reads counts of runs while the CLI reads
  cores] → the board's view of cores and memory is a later change; its
  counts stay true.
- [The held fix and the store change touch the same code] → named in
  Context; the second to land carries the other's fields.

## Migration Plan

Every field this change writes is new beside the old ones, and every
reader takes an absent field as before: an ask or a registry entry with
no cost is the even share, a beat with no allocation is no room, a
branch's records with no `pool_starts` make no run wait. A host with no
`[costs]` in its repositories' policies and no `[runs] memory` runs as
today, but for the waiting words. Rolling back to an older sluice reads
the records and beats as it did, ignoring the new fields. Each
repository then declares its heavy checks' costs from `sluice costs`.
