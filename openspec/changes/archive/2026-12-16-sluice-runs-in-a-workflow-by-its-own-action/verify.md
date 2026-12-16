# Verify: sluice-runs-in-a-workflow-by-its-own-action

The checks pass, OpenSpec reads every task done and the change valid,
and the work meets each requirement and scenario of its five delta
specs. The change is archived.

## Checks

`sluice exec bolt/sluice-runs-a-pool-by-its-own-action`, run once at
`7c8069a` against the bolt at `e375c58`, exited 0: `passed: 6 tasks (4
replayed)`, and sluice recorded 2 results under their keys for
`7c8069a`.

| Task | Outcome |
|---|---|
| `root:format` | passed, 616 files, none changed |
| `root:lint` | passed |
| `nix:typecheck` | passed |
| `core:count` | passed, 12 tests run, 12 passed |
| `cli:count` | passed, 31 tests run, 31 passed |
| `root:fence` | passed, 8 rules, 0 failed |

sluice replayed `root:fence` from moon's cache with no result it had
recorded, and ran it again itself, as it does for such a replay. moon
skipped its dependency install for no internet connection, and no task
failed for it.

## OpenSpec

- `openspec instructions apply --change sluice-runs-in-a-workflow-by-its-own-action --json`:
  `all_done`, 25 of 25 tasks complete.
- `openspec validate sluice-runs-in-a-workflow-by-its-own-action --strict`:
  `Change 'sluice-runs-in-a-workflow-by-its-own-action' is valid`.

## The specs against the work

Each requirement and scenario of the five delta specs was read against
the code on this branch.

- **actions-pool.** The templates
  `crates/sluice/src/profiles/github/workflows/sluice.yml` and
  `sluice-pr.yml` hold one step of `boomdrivedev/sluice-action@v1`, with
  `id: sluice`, and `system` in `sluice-pr.yml`, then the two `# sluice:`
  lines as each `checks` job's last lines. The `checks` job of
  `sluice.yml` runs on a dispatch alone on the runner it names, with
  `contents: read` alone. The `sign` job needs `checks`, runs `if: ${{
  !cancelled() }}`, holds the four permissions and the one step
  `boomdrivedev/sluice-action/sign@v1`, and names no environment and no
  secret. No line names Nix, `curl`, `sluice job`, `actions/checkout`,
  `actions/attest` or an environment. `Pool::setup` in
  `crates/sluice-core/src/policy.rs` reads one name or a list of
  `proto`, `nix` and `devenv`, and refuses an unknown name, a name given
  twice, another form and a setup on a CodeBuild pool, naming the setups
  it knows; `devenv` alone has an entering command, `devenv
  print-dev-env`. `sluice job setup` and the setup entered in place of
  `[tests] toolchain` by `sluice job run` are as the requirements state.
  `sluice init actions` appends `[signers.github]` and `[pools.github]`,
  with `setup = "proto"` where `.prototools` stands, and prints no
  environment or key. The three removed requirements' tests are gone.
- **actions-pool, "A pool's setup reaches each later step of its job".**
  `design.md`'s decision 4 says the setup is the job machine's: sluice's
  action adds the setup's folders to the job's `PATH` through
  `GITHUB_PATH` once it has installed the setup and checked each digest,
  so the repository's own steps and an action such as
  `timber-action/push` run with it. The proposal names this among the
  action's code. In this repository the scenario holds where its
  citation says it does: the repository's own steps follow sluice's
  action in each `checks` job
  (`each_run_job_leaves_room_for_the_repositorys_own_steps`). The
  `GITHUB_PATH` write is the action's, built and tested in
  `boomdrivedev/sluice-action`, outside this change, as the proposal
  states.
- **repository-steps.** The room follows the action's one step and ends
  each `checks` job. A run job named `run` is carried as `checks` with
  its `packages: write`.
- **place-release.** The workflows name no step after the repository's
  own steps; the action's post step frees the checkout.
- **forge-identity.** `check.rs` reads no `sluice` environment.
  `forge_check_asks_for_no_environment` replaces the environment test.
- **plugin-setup.** The skill says a sluice of no version runs every
  command but `sluice init codebuild` and `sluice pool check`.

`root:fence`'s YAML rule lists the fixture
`crates/sluice/tests/profiles/github/earlier-sluice.yml`, an earlier
sluice's `sluice.yml` whose sign job fetched the head it signed, and no
longer lists the template `workflows/sluice.yml`, which runs no fetch.

Each test that a scenario names exists, with two exceptions that the
main specs already carry and this change keeps as they were. In each
case another test covers the behaviour:

- `forge_check_reads_the_pool_the_policy_names` in
  `crates/sluice/tests/profiles/forge.rs` (forge-identity, "A branch not
  yet made") is no test.
  `the_check_reads_the_pool_the_branchs_policy_names` in
  `crates/sluice/src/profiles/mod.rs` holds the scenario.
- `a_run_jobs_kept_proof_proves_its_keys_and_no_forged_one` is in
  `crates/sluice/src/profiles/moon.rs`, not
  `crates/sluice/tests/profiles/moon.rs`.

The claims the change relies on stand in Boom:
`a-pool-names-the-setup-of-its-machines@51b44af9a58d`, accepted. Task
1.1's two claims stand as proposed, as its check asks:
`a-tool-reads-its-version-from-the-package-that-installed-it` at
`b7f8cd1f55a6`, amending `af2f5b6917d1`, and
`a-tools-action-reads-the-policy-from-the-tool`, whose newest version,
`1da7d3aee6e7`, boomdrive-design redrew after an adversarial review.

## Outcome

Archived with `openspec archive sluice-runs-in-a-workflow-by-its-own-action --yes`.
