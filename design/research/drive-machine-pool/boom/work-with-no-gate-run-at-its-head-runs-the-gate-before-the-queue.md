Sources:

- sluice's records on deneb, 2026-11-16 19:40Z to 2026-11-23 19:40Z, read
  for the narrative `the-merge-queues-flow`.

## Before and Now

- Before: an agent is told to run the branch's gate in its worktree
  before it hands its work to the queue, and nothing checks that it
  did. The queue finds the failure, blames the work and sends it back.
- Now: where no gate run is recorded at the worktree's head, handing
  the work to the queue first checks that it merges cleanly onto the
  branch and runs, in the worktree, the gate's checks that may run on
  the branch's hosts, under the host's bound. A failure there stays
  with the worktree and never enters the queue.

## Context and problem statement

In the week, the queue blamed 22 submissions for a check that failed on
the work itself. 19 of them had no gate run recorded at the head they
submitted. Of all 389 landings, 43 had one. The 20 loops from such a
blame to the landing of the same work took 83.9 hours, median 56
minutes each. 8 conflicts with the branch itself, also findable before
the queue, took 49.2 hours more.

An agent learns of a blame fast: the outcome reaches it in 0.9 minutes
at the median and 11 at the 95th percentile. The loop is the agent's
fixing and the work's second trip through the queue. From a confirmed
blame to the next submission: median 14 minutes, 95th percentile 30
hours.

## Considered options

1. Handing work to the queue runs the merge check and the gate first,
   where no gate run is recorded at the head (recommended).
2. As now, and a branch's status shows each entry that has no gate run
   at its head.
3. As now.

## Decision outcome

1. **Run first, where none is recorded.** The work enters the queue
   once it passes where it was made. A passed key replays in the queue
   under the same grant, so the queue's own run is mostly replays.
   - Not taken: show it (option 2). It tells, and the loops stay.
   - Not taken: as now (option 3). 19 of 22 failures came from it.
2. **Only the checks that may run on hosts.** A worktree is on a host.
   A check that the policy's `[runs_on]` keeps to pools stays out of the
   worktree's run, and runs on the combination in its pool
   (`a-policy-lists-where-a-check-may-run`). The host's cores never go
   to a check that the policy keeps off the hosts.
   - Not taken: run every gate check in the worktree. A release build
     that the policy keeps to a pool would then take the host's cores.

## Consequences

- Good: the 20 rework loops' queue part, the failed gate runs and the
  second trip, goes away, and conflicts with the branch are found
  before the queue.
- Bad: work with no run at its head waits a gate's time, median 3.2
  minutes of checks and 15.3 at the 95th percentile, before it is
  queued. Where the queue does not replay the worktree's passes, that
  time is spent twice.
- Open: whether the queue replays a worktree's passes for every check;
  if not, this costs more than it saves for the 96% of submissions
  that pass.
