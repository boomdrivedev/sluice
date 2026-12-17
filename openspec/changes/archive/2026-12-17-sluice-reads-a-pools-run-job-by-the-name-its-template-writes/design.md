# Design

## Context

`Actions::job` (`crates/sluice/src/profiles/github/actions.rs`) lists the
jobs of a pool's workflow run and finds two of them by name: `RUN_JOB`,
`"run"`, whose `started_at` makes the run `running`, and `SIGN_JOB`,
`"sign"`, whose success makes a completed run recorded. `layout()` in
`crates/sluice/src/profiles/github/workflows.rs` names the run job a
third time, `"run"`, as the key of its `packages: write` line. The
template `workflows/sluice.yml` names the jobs that `sluice init actions`
writes. treefmt formats it with yamlfmt and lints it with actionlint
(`treefmt.nix`), so the template stays a workflow that GitHub reads as
it stands.

GitHub lists a run's job by the job's `name:`, else by its key. The
template's jobs carry no `name:`.

The template names its run job `run` on this change's base,
`bolt/sluice-reads-the-run-job-its-template-names`, and `checks` on
`bolt/sluice-runs-a-pool-by-its-own-action` (proposal.md, Why). There,
`workflows.rs` names it `CHECKS` for `layout()`, and `actions.rs` still
reads `"run"`.

## Goals / Non-Goals

**Goals:**

- The template is the one place that names the run job and the sign
  job. The reader and `layout()` take each name from it
  (`a-rule-two-tools-apply-has-one-owner@9141538ac2c2`, applied inside
  one tool: the module that writes the workflow owns its names).
- A test that would fail had the names been held apart: it writes the
  workflow with `sluice init actions` and reads a run of it back.

**Non-Goals:**

- Reading a repository's own `.github/workflows/sluice.yml` to learn its
  job names.
- Any change to `sluice-pr.yml`, `sign-head`, or what the template
  writes.

## Decisions

### 1. The names are read from the template, once

`workflows.rs` reads the two names from `sluice.yml`'s template with the
line helpers it already has, and keeps them for the process's life:

- the run job is `job_of` at the template's `ROOM_OPEN` line, since the
  run job is the job that leaves room for the repository's own steps
  after the checks (`a-launched-run-runs-in-one-job-and-is-signed-in-another`);
- the sign job is `job_of` at the line that reads `needs: <run job>`.

A function of a template's text gives both, so a test can read a
template that names its run job `checks`. `workflows::run_job()` and
`workflows::sign_job()` give the names of the template that sluice
carries. A test proves that the template holds both, so a template
without them fails before any release.

Alternatives:

- A Rust constant written into the template where it renders, such as a
  `{{run_job}}:` key. yamlfmt and actionlint read the template as YAML
  and refuse that key, and the template would no longer read as the
  workflow it writes.
- A constant beside the template's own literal, held equal by a test.
  That is two definitions with a test between them, where the proposal
  asks for one, and the action bolt's `CHECKS` shows how a third copy
  appears.
- The repository's own workflow file read at the signer's ref. That adds
  a forge call to each read, and follows a file that the repository may
  edit. See Non-Goals.

### 2. The reader and `layout()` call the owner

`actions.rs` loses `RUN_JOB` and `SIGN_JOB` and finds a run's jobs by
`workflows::run_job()` and `workflows::sign_job()`. `layout()`'s own line
keys `packages: write` by `run_job()`, at `jobs.<run job>.permissions`.
`job_of` is unchanged. The doc comments of `Actions::job` and of
`layout()` name the run job and the sign job by their role.

### 3. A run is read back from the workflow that init actions writes

The new unit test in `actions.rs`,
`a_run_of_the_workflow_init_actions_writes_reads_back`, runs
`crate::init::actions` in a scratch repository whose policy names
`linux-x64`. It reads the `sluice.yml` that it wrote with yaml-rust2, and
names each job as GitHub does, by its `name:` or else its key. It
answers the fake GitHub's jobs of two runs from those names: in a run
that is in progress, each job that needs none started and each job that
needs another queued; in a completed run, every job succeeded. `Actions::job`
reads the first `running` from the run job's start, and the second
ended and recorded. The test reads the workflow as GitHub would, and
takes no name from `run_job()`. So a renamed job, an added `name:`, or a
room moved into another job fails it.

`the_pools_calls` names its fake jobs by `run_job()` and `sign_job()`, so
it holds under any name that the template gives.

## Risks / Trade-offs

- [A repository's workflow, written by another release of sluice, names
  its run job otherwise] → sluice reads that run queued until it ends.
  The commit that takes a release writes the workflow again with
  `sluice init actions --force` (proposal.md, Out of scope).
- [The bolt `bolt/sluice-runs-a-pool-by-its-own-action` meets this change
  in `workflows.rs`] → where the two meet, `layout()` takes `run_job()`
  and the bolt's `CHECKS` goes. The bolt's `job_of`, which reads an
  earlier `run` job as `checks` to carry its steps, stays. Under that
  bolt's template, `run_job()` reads `checks` with no further edit.
- [A template with no room, or no job that needs the run job] → the
  test of decision 1 fails, and so does the read-back test.

## Migration Plan

Nothing is stored under either name, so nothing migrates. The change
lands on its bolt and reaches `main` before the commit that takes
sluice's next release. A revert restores the two constants.
