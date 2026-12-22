# Design

## Context

See proposal.md for why. The claims it rests on:
`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on@600c4f3747d4`
and
`a-flaky-key-reads-as-the-policy-says-whatever-came-first@7671dffad8d1`.

Where the code stands:

- `verdict::read` (`sluice-core/src/verdict.rs`) gathers, for each task of
  a run's report, the recorded ran results of its task and key that the
  gate counts, whatever commit they ran on. `why_unproven` walks the same
  results for a replay.
- It is called twice: at a run's end (`finish_run` in `step.rs`), and for
  a worktree's replays (`read_replays` in `session.rs`).
- `unsigned_checks` (`step.rs`) reads the results again before a landing.
  It takes results on the combination, but its `proven` looks for a pass of
  the key on any commit, for a replay and for a fail under `flaky =
  "pass"`. It has the branch's state and no report.
- A `ResultLine` already names the commit it ran on, in `combination`: the
  combination's, a worktree's head or a pull request's head.
- Nothing tells sluice which tasks are never cached.

## Goals / Non-Goals

**Goals:**

- One test of the commit, in each place that weighs results by key.
- The key, the result line and the signed statement stay as they are.

**Non-Goals:**

- No result is removed or hidden: a report, a log and timber read each one.
- sluice does not judge for itself whether a task reads more than its
  files. It takes the runner's word.

## Decisions

1. **The report says which tasks are never cached, as the neighbour plans
   it.** This is decision 8 of the change
   `sluice-records-the-signed-run-of-a-pull-requests-head`, taken whole:
   `Task` gains `cached`, false where `moon query tasks` gives
   `options.cache` as `false`; `Plan`, the run's `Meta` and `RunReport` gain
   `never_cached`, the targets and their dependencies that are not. It is
   left out of the JSON where empty and reads as empty where absent. The
   command runner names its one check, which it never replays
   (`the-command-runner-runs-one-command-and-never-replays@ef0f0297f709`).
   Both changes are built at once with the same names, shape and tests, so
   the one that merges second takes the first one's lines.
2. **`verdict::read` is given the run's commit.** It gains `revision:
   &Rev`, the combination's at a run's end and the worktree's head in
   `read_replays`. A ran result of a task in `report.never_cached` is
   gathered only where its `combination` is that commit. The filter stands
   where `recorded` is gathered, so the pass, the fail, the contradicting
   result, a missing check, a proven replay, its saved time and a failed
   dependency all follow from it.
   - Not taken: another key for such a task, made of the hash and the
     commit. timber joins a result to a build by the runner's key.
   - Not taken: a mark on each result line. The commit is there already,
     and the runner's word on the task as it runs now is the one to follow.
3. **An unproven replay has a why of its own.** `why_unproven` reads, after
   `no run of its key is recorded`: `its runner never caches it, and no run
   of it on this commit is recorded`. The whys after it read results on this
   commit alone. moon replays no such task, so this is met only where a
   runner breaks its word.
4. **A run's end keeps the names for the landing.** `Ended` gains
   `never_cached`, the tasks of the report's `tasks` that the report names
   so, left out of `branch.json` where empty and empty where absent. In
   `unsigned_checks`, `proven` takes for such a task a pass on `c.revision`
   alone, the names read from every end of the run and its follow-ups.
   - The run's end already reads such a task failed. The landing differs
     only where the results that count changed in between, as when the
     policy no longer trusts the signer of the pass. It is the last reading
     before the branch moves, so it keeps the rule itself.
   - Not taken: the report read again at the landing. The run's folder may
     be gone, or on another host.
5. **`reused` asks for one cached pass.** `finish_session_run` sets
   `reused` only where a passed task is not in `never_cached`. A run of
   this repository always holds `root:commits`, so asking that every pass
   be cached would say `reused` of no run here.
6. **The fakes have such a task.** `World::never_caches(task)` marks a
   task that the world defines, by a `never_cached` on `TaskDef`. A run
   neither keeps its pass in the fakes' cache nor answers it from there,
   and the report names it. A world of one command names its command so.
   `World::replays` still makes the runner answer it, which is the runner
   that breaks its word. The neighbour's tasks need a fake of the same
   kind; the change that merges second keeps the first one's.
   - The fakes name a commit by its tree, parents and message. So the same
     head submitted twice gives one commit, and a head that changes a file
     the task does not read gives another commit with the same key.

## Risks / Trade-offs

- [A run job in a pool leaves a task out of `never_cached`] → its results
  are weighed across commits, as today. A run job that lies here gains
  nothing over one that forges an outcome.
- [Two hosts keep one branch, one of them older than this change] → the
  older one weighs across commits until it is updated, and drops `ended`'s
  `never_cached` when it writes the state. The landing then reads as today.
- [The command runner's one check is named too] → its weighing does not
  change: its key is the commit already. Only `reused` does, which said
  that a submission reuses a pass that its combination always runs again.
- [A never cached check that is truly unstable passes on the next commit
  and is not named flaky] → the claim accepts it. A test report still
  names a test that failed and passed in one run.

## Migration Plan

Nothing is migrated. Each result already names its commit, so results
recorded before this change are weighed by the new rule at once. A run that
was started before the update has no `never_cached` in its request, and
reads as today.
