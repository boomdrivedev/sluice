# Proposal

## Why

sluice reads a pool's run as running from the start of the job named
`"run"`, and recorded where the job named `"sign"` succeeded
(`RUN_JOB` and `SIGN_JOB` in `actions.rs`). The template of the
workflow that `sluice init actions` writes names its jobs again, so the
two agree only while nobody renames a job.

The run job is named `checks`
(`sluice-runs-in-a-workflow-by-its-own-action@80999ca83e0b`, point 4),
and `bolt/sluice-runs-a-pool-by-its-own-action` renames the template's
job but not the reader's. Under that template the leading host never
finds the run job, so a run reads queued until it ends and the pool
never gets its start. The commit that takes sluice's next release runs
`sluice init actions --force`, which would rename sluice's own run job
to `checks`, so this change lands first.

## What Changes

- The template of `sluice.yml` is the one definition of the run job's
  name and the sign job's name. The run job is the job that holds the
  room for the repository's own steps, and the sign job is the job that
  needs the run job.
- sluice's read of a pool's workflow run finds its run job and its sign
  job by the names the template gives them. sluice keeps no other
  literal of either name.
- The run job's `packages: write` line, which `sluice init actions`
  carries, is found under the same name.
- A test writes the workflow with `sluice init actions`, answers a run
  of it with the jobs that GitHub would list for it, and reads the run
  back `running` from its run job's start and, once its jobs succeed,
  ended and recorded.

## Out of scope

- The name `checks` itself. The bolt
  `bolt/sluice-runs-a-pool-by-its-own-action` renames the template's run
  job, and this change renames no job. Where that bolt takes this change,
  its template's names are the ones sluice reads, and its `CHECKS`
  constant gives way to the name read from the template.
- A repository whose workflow a different release of sluice wrote. sluice
  reads a run by the names of its own template, and the commit that takes
  a release writes the workflow again with `sluice init actions --force`.
- sluice's own `.github/workflows/sluice.yml`. The commit that takes the
  next release writes it again.
- The pool's workflow for pull requests, `sluice-pr.yml`. sluice reads
  none of its jobs by name.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `actions-pool`: sluice reads a pool's run job and sign job by the
  names that its template of `sluice.yml` gives them.

## Impact

`crates/sluice/src/profiles/github/workflows.rs` (the run job's and the
sign job's names, read from the template, and `layout()`'s own line);
`crates/sluice/src/profiles/github/actions.rs` (`RUN_JOB` and `SIGN_JOB`
removed, the read of a run's jobs, and the test that reads back a run
of the workflow that `sluice init actions` writes). No dependency, no
user-facing output and no site page changes.
