# Tasks

Work in this change's place on its branch, cut from
`bolt/sluice-runs-a-pool-by-its-own-action`. Run suites through sluice
(`sluice exec bolt/sluice-runs-a-pool-by-its-own-action -- cargo test ...`);
a quick `cargo clippy` or one unit test may run directly. Commit by
pathspec, Conventional Commits, scoped to the part of the tree, citing
claims by name and version.

## 1. The machine holds the network limit

- [x] 1.1 `choose` in `crates/sluice/src/profiles/checks.rs` refuses a network held to `"denied"` or `"localhost"` only on `Machine::Shared`; on `Machine::RunsOwn` it refuses a memory limit and the container executor alone, whichever executor the policy names (design.md, decision 1). Its comment and `Machine`'s in `crates/sluice/src/instance.rs` cite `a-pools-runner-holds-the-sandbox-as-the-runs-own-machine@09f8c603e3f9`. Check: `cargo test -p sluice --lib -- profiles::checks::tests::the_open_executor_refuses_what_it_cannot_hold` passes, unchanged.
- [x] 1.2 `a_run_on_its_own_machine_refuses_what_the_open_executor_cannot_hold` becomes `a_run_on_its_own_machine_refuses_a_memory_limit_and_holds_the_network`: a memory limit under `sandbox`, `open` or none is refused naming the memory, the container executor is refused, and `network = "denied"` or `"localhost"` under `sandbox`, `open` or none chooses the open executor. Check: `cargo test -p sluice --lib -- profiles::checks::tests::a_run_on_its_own_machine_refuses_a_memory_limit_and_holds_the_network` passes.
- [x] 1.3 `a_run_on_its_own_machine_runs_under_the_open_executor` starts a run under `sandbox` with `network = "localhost"`: no `sandbox-exec`, no `sandbox.sb`, no `PROTO_OFFLINE` in its command's environment, and the report's executor `open`, not confined, with no network, under `open:1`; `unmet` reads that policy as met and a memory limit as unmet (design.md, decisions 2 and 3). Check: `sluice exec bolt/sluice-runs-a-pool-by-its-own-action -- cargo test -p sluice --lib -- profiles::checks::tests::a_run_on_its_own_machine_runs_under_the_open_executor` passes.
- [x] 1.4 `a_release_on_its_own_machine_runs_open` builds the release under `sandbox` with `network = "localhost"`: on the run's own machine no `sandbox-exec`, no `sandbox.sb` and no `PROTO_OFFLINE`; on a shared macOS machine, in the sandbox. Check: `cargo test -p sluice --lib -- profiles::checks::tests::a_release_on_its_own_machine_runs_open` passes.

## 2. Say it to the operator

- [x] 2.1 `site/src/content/docs/reference/commands.md` and `site/src/content/docs/guides/pools.md` say that on the run's own machine the machine holds the policy's network limit as it holds the sandbox, that the checks are not told they are offline, and that a memory limit is still refused; `site/src/content/docs/reference/configuration.md` says `PROTO_OFFLINE` goes to a sandboxed run, and that a pool's own machine holds `network` for the open executor. Check: `sluice exec bolt/sluice-runs-a-pool-by-its-own-action -- vale site/src/content/docs/reference/commands.md site/src/content/docs/guides/pools.md site/src/content/docs/reference/configuration.md` reports no warning.

## 3. The spec

- [x] 3.1 The delta spec's requirements, as the archive writes them, each hold 500 characters or less. Check: `moon run root:changes` passes.
