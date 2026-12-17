# Verify

The work on `change/sluice-reads-a-pools-run-job-by-the-name-its-template-writes`,
at `06a44990e`, against its base
`bolt/sluice-reads-the-run-job-its-template-names` at `cfd0e10`. It holds:
the gate's checks pass, every task is done, and the work meets each
requirement and scenario of the change's specs.

## The gate's checks

`sluice exec bolt/sluice-reads-the-run-job-its-template-names`, run once
from the place's root with no command, ran the checks that the head's
changes affect since `cfd0e10`. All 5 passed, and sluice recorded their
results under their keys for `06a4499`:

| Task | Outcome |
|---|---|
| `nix:typecheck` | passed |
| `root:format` | passed |
| `root:lint` | passed |
| `root:fence` | passed, 8 of 8 cases |
| `cli:count` | passed, 31 tests run |

`root:licenses` was not among them. The change adds no dependency:
`yaml-rust2` was already a dependency, and the change touches no
`Cargo.toml`, no `Cargo.lock` and no `deny.toml`.

## OpenSpec

- `openspec instructions apply --change sluice-reads-a-pools-run-job-by-the-name-its-template-writes --json`
  reads 4 of 4 tasks complete, state `all_done`.
- `openspec validate sluice-reads-a-pools-run-job-by-the-name-its-template-writes --strict`
  says that the change is valid.

## Tasks and the work

- **1.1.** `workflows.rs` gets both names from the template's text with
  `run_and_sign_jobs`. The run job is `job_of` at the `ROOM_OPEN` line.
  The sign job is `job_of` at the line `needs: <run job>`. `run_job()`
  and `sign_job()` read the names once, through a `OnceLock` over
  `SLUICE_TEMPLATE`. The test
  `the_run_and_sign_jobs_are_named_by_the_template` passes.
- **1.2.** `layout()` keys its `packages: write` line by `run_job()`, at
  `jobs.<run job>.permissions`, and names no job of its own. Its doc
  comment and the module's doc comment name the run job by its role. The
  test `init_actions_takes_the_run_jobs_packages_write_alone`, in
  `tests/cli.rs`, passes.
- **2.1.** `actions.rs` no longer has `RUN_JOB` or `SIGN_JOB`, and
  nothing under `crates/` names either one. `Actions::job` finds a run's
  jobs by `workflows::run_job()` and `workflows::sign_job()`, and its doc
  comment names them by role. `the_pools_calls` names its fake jobs by
  the same two calls. It passes.
- **2.2.** `a_run_of_the_workflow_init_actions_writes_reads_back` runs
  `crate::init::actions` in a scratch repository whose policy names
  `linux-x64`. It parses the `sluice.yml` that init writes with
  yaml-rust2 and names each job by its `name:`, or else by its key. It
  takes no name from `run_job()`. It reads `pool/forge/7` as
  `Job::Running { since: "2026-11-16T09:00:00Z" }` and `pool/forge/8` as
  `Job::Ended { recorded: true, why: None }`. It passes.

The four tests named by the tasks' checks were run directly as narrow
calls: the three lib tests in one `cargo test -p sluice --lib` call, and
the cli test in `cargo test -p sluice --test cli`. All four passed.

## Requirements and scenarios

`actions-pool`, *sluice reads a pool's run by the job names its workflow
writes*: met. The only names that sluice uses to read a run's jobs are the
two that `run_job()` and `sign_job()` read from the template.

- *A run of the workflow sluice init actions writes*: met by
  `a_run_of_the_workflow_init_actions_writes_reads_back`. The run reads
  running from its run job's start and, once every job has succeeded,
  ended and recorded.
- *A template that names its run job checks*: met by
  `the_run_and_sign_jobs_are_named_by_the_template`. It reads `checks`
  and `sign` from a copy of the template whose run job is named `checks`.

## Notes

- The literals `"run"` and `"sign"` that remain in `workflows.rs` are all
  in its test module. They are tests of the template's own text, and of
  the run job of `sluice-pr.yml`. The proposal puts `sluice-pr.yml` out
  of scope. No reader of a pool's run uses these literals.
- `layout()` also governs `workflows::read` and `workflows::carry` of
  `sluice-pr.yml`, and now keys that file's `packages: write` line by
  `sluice.yml`'s run job name. Both templates name their run job `run`,
  so nothing changes here. The bolt
  `bolt/sluice-runs-a-pool-by-its-own-action` already keys this line by
  `CHECKS`, and its merge with this change settles it there, as
  design.md's Risks say.
