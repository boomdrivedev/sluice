# Proposal

## Why

On Willdan's repositories, sluice 0.116.8 could not start the equip
step of a run. After three runs, it posted "sluice: failed on main, #29
is to blame ... 0 ran, 0 replayed" on cortex-kit #29 (open), cortex-kit
#31 (merged) and willdan-marketplace #24 (open). afterthought-ops'
signal `sluice-blames-a-submission-for-a-run-that-never-started`
(2026-12-05) records it.

A run whose tests could not start counted toward the runs in a row
whose tests could not run, so the third such run blamed the newest
submission
(`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@1c8429195124`,
whose body counts "a start that fails after sluice made its place"). No
check ran, and the submission could not have caused or fixed it.

## What Changes

- **A run whose tests could not start counts toward nothing.** The
  check seam's start failed: equipping the working copy, the runner's
  plan or the executor, or the host could not meet what the run needs.
  As a run whose checkout could not be made, it never began. It has no
  outcome, counts toward no runs in a row, blames nobody, tells no
  session and posts nothing on a pull request. Its follow-up is open to
  any host, so it is tried again at a later round.
- **It is the queue's own fault, named with its step.** The check seam
  names the step a start failed at, `equip`, `runner` or `executor`,
  with `StartFailed`. The words a start says are as before. The
  branch's state keeps, for each host, the step that failed last, its
  words, since when and over how many runs, as `start_failures`. It is
  logged `start-failed` as it begins or its step changes, and
  `started-again` when the host next starts a run of the branch.
  `sluice status <branch>` shows it, in text and JSON, and sluice warns
  the operator as it begins.
- The configuration, command and state references and the using-sluice
  skill's verdicts reference say so.

Claims: `a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`
(proposed), and
`a-candidate-with-no-outcome-in-runs-in-a-row-reads-not-passed@639a26718cf8`
(proposed, its body amended, caused by the first).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `run-outcome`: a run whose tests could not be started counts toward
  no runs in a row and blames nobody, and a host whose runs could not
  start is kept and shown as the queue's own fault.
- `host-requirements`: a pool's machine that cannot meet what a run
  needs counts toward no runs in a row.

## Out of scope

- **Taking back the three posts already made.** The brief leaves them.
- **A run that started.** A check that exits as `[tests] not_run`
  names, an executor that stops after the run started, a switch of the
  host's system and a pool's job whose claim lapsed each count toward
  the runs in a row as before.
- **Spacing the tries.** A run that cannot start is tried again at each
  round, as a run whose checkout cannot be made is.
- **A submission whose own work breaks equipping.** It waits with the
  others until it is withdrawn, as the claim's body says.

## Impact

- `crates/sluice-seams/src/lib.rs`: `StartFailed` and `start_failed`.
- `crates/sluice/src/profiles/checks.rs`: `Checks::start` names the step.
- `crates/sluice-core/src/records.rs`: `StartFailure`,
  `BranchDoc::start_failures`, the `start-failed` and `started-again`
  lines.
- `crates/sluice-core/src/start_failures.rs` (new): noted once per host
  and step, ended at the host's next start.
- `crates/sluice-core/src/step.rs`: `not_started` counts nothing and
  keeps the host's failure; `write_running` ends it.
- `crates/sluice-core/src/ops.rs`, `crates/sluice/src/lib.rs`,
  `crates/sluice/src/words.rs`: the status line and JSON.
- `crates/sluice-fakes/src/lib.rs`: a failing start names equip.
- Tests: `crates/sluice-conformance/tests/could_not_start.rs`,
  `crates/sluice-conformance/tests/engine.rs`,
  `crates/sluice/tests/requests.rs`.
- Docs: `site/src/content/docs/reference/{configuration,commands,state}.md`,
  `plugins/sluice/skills/using-sluice/references/verdicts.md`.
