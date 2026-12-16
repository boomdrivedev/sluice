# Verify: job-release-binds-the-runs-own-machine

Branch `fix/sluice-runs-a-pool-by-its-own-action--job-release-binds-the-runs-own-machine`
at `b51c1eb`, cut from `bolt/sluice-runs-a-pool-by-its-own-action` at
`21fcf76`. Verified 2026-12-16.

## The gate's checks

`sluice exec bolt/sluice-runs-a-pool-by-its-own-action`, run once in the
place with no command, exited 0: 5 tasks passed, their results recorded
under their keys for `b51c1eb`. The bolt stood at `4a6b1b7` by then, and
this branch merges with it with no conflict.

| Task | Outcome |
|---|---|
| `root:fence` | passed |
| `nix:typecheck` | passed |
| `root:format` | passed |
| `root:lint` | passed |
| `cli:count` | passed, 31 tests |

Each test the delta spec names, run through
`sluice exec bolt/sluice-runs-a-pool-by-its-own-action -- cargo test ...`,
passed: eight in `sluice`'s library and
`a_fail_under_another_grant_is_never_weighed_against_a_pass` in
`sluice-conformance`. The 14 `job_` tests of `crates/sluice/tests/cli.rs`
passed, `job_release_releases_the_kept_checkout` and
`job_release_with_nothing_kept_releases_nothing` among them.
`vale` on the two site pages reported no warning.

## OpenSpec

- `openspec validate job-release-binds-the-runs-own-machine --strict`:
  the change is valid.
- Every task in `tasks.md` is done.
- In a scratch copy of `openspec`,
  `openspec archive job-release-binds-the-runs-own-machine --yes` then
  `openspec validate actions-pool --type spec --strict` pass.

## The specs against the work

Delta spec `specs/actions-pool/spec.md`: two modified requirements and
one added.

### A run on its own machine runs its checks under the open executor

Met. `JobMachine` in `crates/sluice/src/lib.rs` is flattened into
`JobCommand::Run` and `JobCommand::Release`, and `job::bound_instance`
gives the instance `Machine::RunsOwn` wherever `JobCommand::own_machine`
is true. The release closure `Bound::open_with` builds passes the
instance's machine to `release_request`, as before.

- A sandboxed policy on the run's own machine:
  `a_run_on_its_own_machine_runs_under_the_open_executor`, unchanged.
- The release command on the run's own machine:
  `a_job_release_on_its_own_machine_binds_its_instance_so` asserts that
  `job release --own-machine` binds the instance
  `job run --own-machine` binds, and that the release command built from
  it holds no `sandbox-exec` and writes no `sandbox.sb`;
  `a_release_on_its_own_machine_runs_open`, unchanged.
- A run job's machine that is not its own:
  `a_run_on_a_shared_machine_keeps_the_policys_executor`, unchanged.
- A release on a machine that is not its own: the same
  `a_job_release_on_its_own_machine_binds_its_instance_so` asserts that
  `job release` with no flag binds the host's instance, and on macOS
  builds its release command in `sandbox-exec`.
- A pool's results beside a sandboxed host's:
  `a_fail_under_another_grant_is_never_weighed_against_a_pass`,
  unchanged.

### sluice's action runs on the run's own machine only on GitHub's runners

Met in this repository. No workflow `sluice init actions` writes names
the machine (`each_job_is_one_step_of_sluices_action`). The action's
passing `--own-machine` to `sluice job run` and `sluice job release` is
the action's own, in `boomdrivedev/sluice-action`.

### Only the commands that run a check or a release take --own-machine

Met. `JobCommand::own_machine` names every command, and gives `false`
for `setup`, `sign` and `record`, which do not flatten `JobMachine`.
`only_run_and_release_take_the_runs_own_machine` asserts that each of
the three refuses `--own-machine` as an unknown argument and, without
it, binds the host's instance.
