# Tasks

Work in this change's place on its branch, cut from
`bolt/sluice-runs-a-pool-by-its-own-action`. Run suites through sluice
(`sluice exec bolt/sluice-runs-a-pool-by-its-own-action -- cargo test ...`);
a quick `cargo clippy` or one unit test may run directly. Commit by
pathspec, Conventional Commits, scoped to the part of the tree, citing
claims by name and version.

## 1. sluice job release takes --own-machine

- [x] 1.1 `JobMachine` in `crates/sluice/src/lib.rs`, a `clap::Args` struct holding `own_machine` and its help, is flattened into `JobCommand::Run` and `JobCommand::Release`; `JobCommand::own_machine` reads it, naming every command, and `setup`, `sign` and `record` take none (design.md, decisions 1 and 2). Check: `cargo clippy -p sluice --all-targets -- -D warnings` is clean.
- [x] 1.2 `bound_instance` in `crates/sluice/src/job.rs` binds the run's own machine wherever `JobCommand::own_machine` is true, with no arm of its own for either command (design.md, decision 1). Check: `cargo test -p sluice --lib -- job::tests` passes, with `a_job_run_on_its_own_machine_binds_its_instance_so` unchanged.
- [x] 1.3 `a_job_release_on_its_own_machine_binds_its_instance_so` in `crates/sluice/src/job.rs`: `sluice job release --own-machine` binds the instance `sluice job run --own-machine` bound, and the release command built from it runs with no sandbox; with no flag it binds the instance as the host's settings read it, and on macOS its release command runs in `sandbox-exec`. `only_run_and_release_take_the_runs_own_machine` beside it: `setup`, `sign` and `record` refuse `--own-machine` and bind the host's instance. Check: `cargo test -p sluice --lib -- job::tests` passes.

## 2. Say it to the operator

- [x] 2.1 `site/src/content/docs/reference/commands.md` names `--own-machine` on `sluice job release`, says sluice's action passes it to `sluice job run` and `sluice job release`, and says `setup`, `sign` and `record` take none; `site/src/content/docs/guides/pools.md` says the action passes it to both. Check: `sluice exec bolt/sluice-runs-a-pool-by-its-own-action -- vale site/src/content/docs/reference/commands.md site/src/content/docs/guides/pools.md` reports no warning.

## 3. The gate

- [ ] 3.1 Run the bolt's gate on the committed work with `sluice exec bolt/sluice-runs-a-pool-by-its-own-action`. Check: every task passes, and `openspec validate job-release-binds-the-runs-own-machine --strict` passes.
