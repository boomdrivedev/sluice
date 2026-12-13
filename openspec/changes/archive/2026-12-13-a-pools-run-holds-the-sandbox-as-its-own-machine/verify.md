# Verify: a-pools-run-holds-the-sandbox-as-its-own-machine

Branch `change/a-pools-run-holds-the-sandbox-as-its-own-machine` at
`e8c4541`, cut from `bolt/sluice-runs-a-pools-sandbox-on-githubs-runners`
at `16ab7bbd1`. Verified 2026-12-13.

## The gate's checks

`sluice exec bolt/sluice-runs-a-pools-sandbox-on-githubs-runners`, run
once in the place with no command, exited 0: 5 tasks passed, their
results recorded under their keys for `e8c4541`.

| Task | Outcome |
|---|---|
| `root:fence` | passed |
| `nix:typecheck` | passed |
| `root:format` | passed |
| `root:lint` | passed |
| `cli:count` | passed, 29 tests |

## OpenSpec

- `openspec instructions apply --change a-pools-run-holds-the-sandbox-as-its-own-machine --json`:
  13 of 13 tasks complete, none remaining.
- `openspec validate a-pools-run-holds-the-sandbox-as-its-own-machine --strict`:
  the change is valid.

## The specs against the work

Delta spec `specs/actions-pool/spec.md`, five added requirements.

### A run on its own machine runs its checks under the open executor

Met. `sluice job run` takes `--own-machine` (`JobCommand::Run` in
`crates/sluice/src/lib.rs`). `job::bound_instance` gives the instance
`Machine::RunsOwn` for that command alone, and `main.rs` binds through
it. `Instance.machine` is `Machine::Shared` wherever host settings are
read. `choose` in `crates/sluice/src/profiles/checks.rs` reads `sandbox`
as `Kind::Open` on `Machine::RunsOwn`. `Tests::start`, `Tests::unmet`
and `release_request` pass the instance's machine, and `Bound::open_with`
carries it into the release closure.

- A sandboxed policy on the run's own machine:
  `a_run_on_its_own_machine_runs_under_the_open_executor` asserts no
  `sandbox-exec` in the run or its release, no `sandbox.sb`, and an
  executor recorded as `open`, not confined, under `open:1`.
- The release command on the run's own machine:
  `a_release_on_its_own_machine_runs_open`.
- A run job's machine that is not its own:
  `a_run_on_a_shared_machine_keeps_the_policys_executor`, which reads
  "not built" off macOS and the sandbox on macOS.
- A pool's results beside a sandboxed host's: the existing
  `a_fail_under_another_grant_is_never_weighed_against_a_pass` in
  `crates/sluice-conformance/tests/verdicts.rs` holds it. The pool
  records the open executor's grant, so no new case is needed.

### A run on its own machine refuses a limit the open executor cannot hold

Met. On `Machine::RunsOwn`, `choose` refuses a memory limit and
`network = "denied"` or `"localhost"`, each named and saying the machine
holds the sandbox, and still refuses `container`.
`a_run_on_its_own_machine_refuses_what_the_open_executor_cannot_hold`
covers both scenarios. A refusal at start reaches `no_report` in
`crates/sluice/src/job.rs`, which writes `why` and no report.

### A run job runs on its own machine only on GitHub's runners

Met. In both templates, `sluice.yml` and `sluice-pr.yml`, the run job's
`sluice job run` step ends `${OWN_MACHINE:+"$OWN_MACHINE"}`, with
`OWN_MACHINE` set from `runner.environment == 'github-hosted'`. No other
job and no CodeBuild buildspec names it.
`each_run_job_runs_on_its_own_machine_only_on_githubs_runners` covers it.

### A run job equips the toolchain its policy names

Met. The templates hold one marker line after
`cachix/install-nix-action`. `workflows::sluice` and
`workflows::sluice_pr` replace it with `nix profile add nixpkgs#devenv`
where the toolchain's command's file name is `devenv`, and with nothing
otherwise. `sluice init actions` renders from the working copy's policy,
and names a program other than devenv or nix as the runner's to hold.
`sluice forge check` renders from the policy at the branch's revision.

- A toolchain that runs devenv, no toolchain or nix's, another program,
  and a toolchain the workflows were not written for:
  `init_actions_equips_the_toolchain_the_policy_names` in
  `crates/sluice/tests/cli.rs`, with
  `a_run_job_installs_devenv_where_the_toolchain_runs_it` in
  `workflows.rs`.
- `sluice forge check` reads the toolchain at the branch's revision:
  `forge_check_reads_the_workflow_for_the_policys_toolchain` in
  `crates/sluice/src/profiles/mod.rs`.

### A run job keeps no cache

Met. Neither template's run job uses `actions/cache`, `cachix-action` or
a setup action's cache. `a_run_job_keeps_no_cache` covers both
templates, with and without the devenv step.

### Docs and Boom

- `site/src/content/docs/reference/commands.md` and
  `site/src/content/docs/guides/pools.md` say what tasks 2.6 and 3.6 ask.
- Task 1.1: `boom show a-pools-runner-holds-the-sandbox-as-the-runs-own-machine`
  lists `03356528fbc2` as proposed, amending the accepted
  `54ff29c383d8`, with this change as its provenance.

## Observations

- The code's comments cite the claim at its proposed version,
  `@03356528fbc2`. The spec and proposal cite the accepted
  `@54ff29c383d8`. The proposed version keeps the accepted one's
  statement and outcome, so nothing the work does departs from what is
  accepted. Once the new version is accepted the citations hold as
  written.

## Verdict

The checks pass and the work meets every requirement and scenario. The
change is archived.
