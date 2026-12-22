# Proposal

## Why

A task that its runner never caches reads more than its files, as
`root:commits` reads the git history. So one key can rightly fail at one
commit and pass at the next. sluice weighs both under the key, and a
submission whose messages were reworded as the check asked reads as flaky
and is blamed
(`a-never-cached-tasks-result-counts-for-the-revision-it-ran-on@600c4f3747d4`).

## What Changes

- A result of a task that its runner never caches counts for the commit
  that it ran on, and for no other. A cached task counts as it does today.
- A fail at one commit and a pass at another make neither unreliable. A
  pass and a fail at one commit still read as the branch's `flaky` says
  (`a-flaky-key-reads-as-the-policy-says-whatever-came-first@7671dffad8d1`).
- A pass is never taken for another commit, a pull request's head among
  them. The combination runs the task itself.
- A landing, which reads the results again, keeps to the same rule.
- A run's report names the tasks that its runner never caches: moon's with
  `cache: false`, and the one check of the command runner.
- `sluice exec` says that a run's passes are reused only where its runner
  caches at least one of the tests that passed.
- Each result keeps the runner's key as it is, since timber joins a result
  to a build by it.

## Out of scope

- Which checks a combination runs. The runner's own reading of what a
  change affects decides that, as today.
- What a pull request's head has signed and recorded. The change
  `sluice-records-the-signed-run-of-a-pull-requests-head` does it, and
  leaves these tasks out of the signature. Neither change waits on the
  other. Both add the same `never_cached` to the run's report.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `run-outcome`: a result of a test that is never cached counts for its
  commit alone.
- `run-signing`: a landing reads such a result in the same way, and a
  replay that only another commit's pass would prove says so.
- `failed-dependency`: the key of a task that failed a check is weighed on
  the run's commit where the task is never cached.
- `moon-runner`: the run's report names the tasks that are never cached.
- `worktree-last-result`: when a run's passes are said to be reused.

## Impact

- `crates/sluice-seams`: `RunReport` gains `never_cached`.
- `crates/sluice/src/profiles/{moon,checks}.rs` answer it.
- `crates/sluice-core/src/verdict.rs` weighs by it, and `step.rs`,
  `session.rs` and `records.rs` carry it.
- `crates/sluice-fakes`: a task that is never cached.
- `branch.json`: a run's `ended` gains `never_cached`, left out where
  empty. No result line, log event or signed form changes its shape.
- Site: `reference/configuration.md`, `reference/state.md` and
  `reference/commands.md`.
