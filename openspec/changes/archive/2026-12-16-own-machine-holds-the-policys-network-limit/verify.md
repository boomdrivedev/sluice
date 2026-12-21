# Verify: own-machine-holds-the-policys-network-limit

Branch `fix/sluice-runs-a-pool-by-its-own-action--own-machine-holds-the-policys-network-limit`
at `1d7295c`, cut from `bolt/sluice-runs-a-pool-by-its-own-action` at
`a9d7da8`, which the bolt still stands at. Verified 2026-12-16.

## The gate's checks

`sluice exec bolt/sluice-runs-a-pool-by-its-own-action`, run once in the
place with no command, exited 0: 5 tasks passed, their results recorded
under their keys for `1d7295c`.

| Task | Outcome |
|---|---|
| `root:fence` | passed |
| `nix:typecheck` | passed |
| `root:format` | passed |
| `root:lint` | passed |
| `cli:count` | passed, 31 tests |

Each test the delta spec names passed: the six in `profiles::checks`
(`a_run_on_its_own_machine_refuses_a_memory_limit_and_holds_the_network`,
`a_run_on_its_own_machine_runs_under_the_open_executor`,
`a_release_on_its_own_machine_runs_open`,
`a_run_on_a_shared_machine_keeps_the_policys_executor`,
`the_open_executor_refuses_what_it_cannot_hold`,
`a_run_held_from_the_network_is_told_it_is_offline`), the three in
`job::tests`, and, through `sluice exec`,
`a_fail_under_another_grant_is_never_weighed_against_a_pass` in
`sluice-conformance`. `cargo clippy -p sluice --all-targets -- -D warnings`
is clean. `vale` on the three site pages reported no warning.

## OpenSpec

- `openspec validate own-machine-holds-the-policys-network-limit --strict`:
  the change is valid.
- Every task in `tasks.md` is done.
- `sh check-changes.sh` passes this change, and it archives cleanly
  with `actions-pool` valid under `--strict`. The script still fails for
  `a-places-scratch-fits-a-socket`, `sluice-host-makes-each-change` and
  `the-git-hook-asks-sluice-host`, which fail it on the bolt as cut.

## The specs against the work

Delta spec `specs/actions-pool/spec.md`: one requirement renamed, two
modified.

### A run on its own machine runs its checks under the open executor

Met. `choose` in `crates/sluice/src/profiles/checks.rs` refuses a
network held to `"denied"` or `"localhost"` only on `Machine::Shared`.
`offline` gives `PROTO_OFFLINE` only to the sandbox's run, so the open
run on its own machine gets none.

- A sandboxed policy on the run's own machine:
  `a_run_on_its_own_machine_runs_under_the_open_executor` starts a run
  under `sandbox` with `network = "localhost"` and asserts no
  `sandbox-exec`, no `sandbox.sb`, no `PROTO_OFFLINE`, and the executor
  `open`, not confined, network `None`, grant `open:1`.
- The release command on the run's own machine:
  `a_release_on_its_own_machine_runs_open`, under `network = "localhost"`,
  asserts no `sandbox-exec`, no `sandbox.sb` and no `PROTO_OFFLINE`;
  `a_job_release_on_its_own_machine_binds_its_instance_so`, unchanged.
- A run job's machine that is not its own, and a release on one:
  unchanged, passing.
- A pool's results beside a sandboxed host's: unchanged, passing.

### A run on its own machine refuses a memory limit the runner cannot hold

Met. On `Machine::RunsOwn`, `choose` refuses a memory limit under any
executor and the container executor, and nothing for the network.

- A memory limit, and the container executor; a network limit on the
  run's own machine:
  `a_run_on_its_own_machine_refuses_a_memory_limit_and_holds_the_network`
  checks a memory limit under `sandbox`, `open` and none, the container
  executor, and every network under every executor choosing the open
  executor. `a_run_on_its_own_machine_runs_under_the_open_executor`
  reads a memory limit as unmet through `unmet`.
- A network the open executor cannot hold:
  `the_open_executor_refuses_what_it_cannot_hold`, unchanged, refuses
  `"denied"` and `"localhost"` on `Machine::Shared`.

## Design decisions against the code

1. The machine holds the network for any executor: the network refusal
   is under `machine == Machine::Shared` alone.
2. The run is recorded with what its executor held: `Kind::Open`'s
   `Enforced` holds `network: None`.
3. The run is not told it is offline: `offline` unchanged.
4. The fetch stays keyed on the policy: `Equipping::new` unchanged,
   `held`'s comment says so.
