# Tasks

The base of this change is
`bolt/sluice-reads-the-run-job-its-template-names`: each `sluice exec`
below runs against it, from the place's root, as written.

## 1. The template names the jobs

- [x] 1.1 In `crates/sluice/src/profiles/github/workflows.rs`, a function of a template's text gives the name of its run job, `job_of` at its `ROOM_OPEN` line, and of its sign job, `job_of` at the line that reads `needs: <run job>`; `run_job()` and `sign_job()` give those of `sluice.yml`'s template, read once for the process's life (design.md, decision 1). The unit test `the_run_and_sign_jobs_are_named_by_the_template` reads `run` and `sign` from the template that sluice carries, and `checks` and `sign` from a copy of it whose run job is named `checks`, with its `needs:` changed to match. Check: `sluice exec bolt/sluice-reads-the-run-job-its-template-names -- cargo test -p sluice --lib the_run_and_sign_jobs_are_named_by_the_template` passes.
- [ ] 1.2 `layout()` in `workflows.rs` keys the run job's `packages: write` line by `run_job()`, at `jobs.<run job>.permissions`, and names no job itself; its doc comment and the module's name the run job by its role (design.md, decision 2). Check: `sluice exec bolt/sluice-reads-the-run-job-its-template-names -- cargo test -p sluice --test cli init_actions_takes_the_run_jobs_packages_write_alone` passes.

## 2. The reader calls the template's names

- [ ] 2.1 `crates/sluice/src/profiles/github/actions.rs` holds no `RUN_JOB` and no `SIGN_JOB`; `Actions::job` finds a run's jobs by `workflows::run_job()` and `workflows::sign_job()`, and its doc comment names them by role; `the_pools_calls` answers its fake jobs by those two names (design.md, decision 2). Check: `sluice exec bolt/sluice-reads-the-run-job-its-template-names -- cargo test -p sluice --lib the_pools_calls` passes.
- [ ] 2.2 The unit test `a_run_of_the_workflow_init_actions_writes_reads_back` in `actions.rs` runs `crate::init::actions` in a scratch repository whose policy names `linux-x64`, reads the `sluice.yml` it wrote with yaml-rust2, and names each job by its `name:` or else its key, taking no name from `run_job()`. A fake GitHub answers the jobs of `sluice pool/forge/7`, in progress, with each job that needs none started at `2026-11-16T09:00:00Z` and each that needs another queued, and those of `sluice pool/forge/8`, completed, with every job succeeded. `Actions::job` reads the first `Job::Running { since: "2026-11-16T09:00:00Z" }` and the second `Job::Ended { recorded: true, why: None }` (design.md, decision 3). Check: `sluice exec bolt/sluice-reads-the-run-job-its-template-names -- cargo test -p sluice --lib a_run_of_the_workflow_init_actions_writes_reads_back` passes.
