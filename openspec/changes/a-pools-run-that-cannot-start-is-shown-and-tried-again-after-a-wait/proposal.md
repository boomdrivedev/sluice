# Proposal

## Why

On 2026-12-23 one submission started 64 jobs on a pool in 27 minutes.
Each ended with "could not start: proto install: could not be run", and
nobody heard of it. sluice kept no fault, and it sent each run again at
the next round.

The invariant
`a-run-whose-gate-never-started-blames-no-one@37faf01a03a0` has sluice
keep such a fault with its step and words, show it in `sluice status`,
log it and warn the operator. Only a host's own failed start does so
today.

## What Changes

- A pool's run that could not start is kept as the branch's fault, under
  the pool's name and the run's system, with the step and its words. It
  is shown in `sluice status`, in the branch's log and in the warning to
  the operator, as a host's is. It blames no submission and counts
  toward no runs in a row, as now.
- A pool's fault stands until a run of that pool on that system starts.
- The run job hands over the step that failed beside its words.
- The pool or host that could not start a run waits before it tries that
  branch again on that system: one minute, twice as long after each
  further failure in a row, thirty minutes at most. A change of the first
  combination in the queue ends the wait. A run for another system goes
  on, and another host or pool may take the run that waits.
- `sluice wait` and `sluice status <n>` name the fault and the next try
  for each submission that waits for it. The wait goes on waiting.
- A setup that the pool's machine could not install is a run that could
  not start, with the step `setup`, by what the run job hands over.

Out of scope:

- `boomdrivedev/sluice-action` writes the hand-over of a failed install
  and of a failed `sluice job setup`. Its code is in its own repository.
  The change `the-action-hands-over-why-a-setup-failed` there writes the
  two files that this change's `actions-pool` spec defines. The two may
  land in either order. Until the action has it, a failed install leaves no why
  and reads as a lapsed claim, as now.
- Which revision the pool's setup is read from. That is the change
  `a-pools-run-installs-what-the-tree-under-test-names`.
- Which runs need a job at all. That is the change
  `a-pools-job-starts-only-for-a-check-that-the-change-alters`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `run-outcome`: a pool's failed starts are the queue's fault as a
  host's are, and a host or pool waits before it tries the branch again.
- `actions-pool`: a run job hands over the step its start failed at, and
  a setup that could not be installed is a run that could not start.
- `run-claims`: the lead passes over a pool, and a host's room, while
  that pool or host waits to try the branch again.
- `submission-wait`: a wait names the fault and the next try.

## Impact

- `crates/sluice-core`: `start_failures.rs`, `records.rs`, `step.rs`,
  `step/asked_checks.rs`, `ops.rs`, `overview.rs`.
- `crates/sluice`: `job.rs`, `lib.rs`, `words.rs`, `progress.rs`.
- `branch.json`: each entry of `start_failures` gains fields that an
  older sluice passes over. The `start-failed` and `started-again` lines
  gain `system`.
- `sluice status`, `sluice status <n>` and `sluice wait`, in words and
  under `--json`.
- The site's `reference/state.md`, `reference/commands.md` and
  `guides/pools.md`, and the `using-sluice` skill.
