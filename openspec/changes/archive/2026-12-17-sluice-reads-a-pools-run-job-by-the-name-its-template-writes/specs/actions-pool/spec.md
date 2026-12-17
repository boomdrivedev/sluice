## ADDED Requirements

### Requirement: sluice reads a pool's run by the job names its workflow writes

sluice SHALL find a pool's run job and sign job in GitHub's run of
`sluice.yml` by the names that `sluice.yml`, as `sluice init actions`
writes it, gives them, and by no other name. The run job is the job
that holds the room for the repository's own steps, and the sign job is
the job that needs it. So a run of the workflow that `sluice init
actions` writes reads `running` from its run job's start.

#### Scenario: A run of the workflow sluice init actions writes

- **WHEN** `sluice init actions` writes `sluice.yml`, and GitHub's run
  of it titled `sluice pool/forge/7` lists each of its jobs by the name
  the workflow gives it, the run job started at `2026-11-16T09:00:00Z`
  and the sign job queued
- **THEN** the pool reads `pool/forge/7`'s job running since
  `2026-11-16T09:00:00Z`, and, once every job of that run succeeded,
  ended and recorded
  (`a_run_of_the_workflow_init_actions_writes_reads_back` in
  `crates/sluice/src/profiles/github/actions.rs`)

#### Scenario: A template that names its run job checks

- **WHEN** the template of `sluice.yml` names the job that holds the
  room for the repository's own steps `checks`, and its job `sign`
  needs `checks`
- **THEN** sluice reads the run job as `checks` and the sign job as
  `sign`
  (`the_run_and_sign_jobs_are_named_by_the_template` in
  `crates/sluice/src/profiles/github/workflows.rs`)
