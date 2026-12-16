# Verify: sluice-runs-in-a-workflow-by-its-own-action

The change is not archived. The gate fails at `root:fence`, and the
planner's line on the setup reaching the job's later steps is not in the
change. Both go back to the apply stage.

## Checks

`sluice exec bolt/sluice-runs-a-pool-by-its-own-action`, run once at
`6ee352c` against the bolt at `e375c58`, exited 1. Five tasks passed and
one failed.

| Task | Outcome |
|---|---|
| `root:format` | passed, 616 files, none changed |
| `root:lint` | passed |
| `nix:typecheck` | passed |
| `core:count` | passed |
| `cli:count` | passed, 31 tests run, 31 passed |
| `root:fence` | **failed** |

`root:fence` (part of `#check-static`, the gate):

```
error[git-remote-calls-yaml]: git's fetch, ls-remote, pull or remote update runs outside the files the fence lists
  ┌─ crates/sluice/tests/profiles/github/earlier-sluice.yml:173:14
173 │           run: |
    · │
180 │ │           fi
```

The fixture `crates/sluice/tests/profiles/github/earlier-sluice.yml`,
which this change adds as an earlier sluice's `sluice.yml`, runs `git
fetch --no-tags --depth=1 origin "$HEAD"` in its sign job.
`.config/ast-grep/rules/git-remote-calls.yml`'s `git-remote-calls-yaml`
rule does not list the fixture among its ignores. That rule still lists
`crates/sluice/src/profiles/github/workflows/sluice.yml`, whose template
no longer runs any fetch.

The run's sandbox also refused moon a name lookup and an outbound
connection. moon skipped its dependency install for no connection, and
no task failed for it.

## OpenSpec

- `openspec instructions apply --change sluice-runs-in-a-workflow-by-its-own-action --json`:
  23 of 23 tasks complete.
- `openspec validate sluice-runs-in-a-workflow-by-its-own-action --strict`:
  the change is valid.

## The specs against the work

Each requirement and scenario of the five delta specs was read against
the code on this branch.

- **actions-pool.** The templates `sluice.yml` and `sluice-pr.yml` hold
  one step of `boomdrivedev/sluice-action@v1` (with `id: sluice`, and
  `system` in `sluice-pr.yml`) then the two `# sluice:` lines, and a
  `sign` job of `needs: checks`, `if: ${{ !cancelled() }}`, the four
  permissions and one step of `boomdrivedev/sluice-action/sign@v1`. No
  line names Nix, `curl`, `sluice job`, `actions/checkout`,
  `actions/attest` or an environment. `Pool::setup` reads one name or a
  list, refuses an unknown name, a name given twice, another form and a
  setup on a CodeBuild pool, naming `proto, nix and devenv`. `sluice job
  setup` and the setup entered in place of `[tests] toolchain` by `sluice
  job run` are as the requirements state. `pool_of` appends
  `[signers.github]` and `[pools.github]`, with `setup = "proto"` where
  `.prototools` stands, and prints no environment or key. The three
  removed requirements' tests are gone.
- **repository-steps.** The room follows the action's one step and ends
  each `checks` job. A run job named `run` is carried as `checks` with
  its `packages: write`.
- **place-release.** The workflows name no step after the repository's
  own steps.
- **forge-identity.** `check.rs` reads no `sluice` environment.
  `forge_check_asks_for_no_environment` replaces the environment test.
- **plugin-setup.** The skill says a sluice of no version runs every
  command but `sluice init codebuild` and `sluice pool check`.

Each test that a scenario names exists, with two exceptions. The main
spec already had both wrong citations, and this change keeps them as
they were. In each case another test covers the behaviour:

- `forge_check_reads_the_pool_the_policy_names` in
  `crates/sluice/tests/profiles/forge.rs` (forge-identity, "A branch not
  yet made") is no test. `the_check_reads_the_pool_the_branchs_policy_names`
  in `crates/sluice/src/profiles/mod.rs` holds the scenario.
- `a_run_jobs_kept_proof_proves_its_keys_and_no_forged_one` is in
  `crates/sluice/src/profiles/moon.rs`, not
  `crates/sluice/tests/profiles/moon.rs`.

Task 1.1's claims stand as proposed in Boom:
`a-tool-reads-its-version-from-the-package-that-installed-it` at
`b7f8cd1f55a6`, and `a-tools-action-reads-the-policy-from-the-tool`.

## What the planner asks before the merge

The planner, for boomdrive-design, asks that this change say that
sluice's action puts the pool's setup on the job's `PATH` through
`GITHUB_PATH`: proto's shims and bin folders, so moon and each tool the
setup's pins name. The action adds them only after it has installed
them and checked each digest. So each later step of the job runs with
the machine's setup: the repository's own steps in `$SLUICE_CHECKOUT`,
and timber-action/push, which needs moon while it installs timber
0.18.0. The reason given: a pool names the setup of its machines
(`a-pool-names-the-setup-of-its-machines`), so the setup belongs to the
job's machine, not to the step alone. The planner asks for one line in
`design.md`'s setup decision, and one scenario: a later step of the job
runs `moon --version` and gets the release that the setup pins.

Neither is in the change. Decision 4 and decision 6 of `design.md`, and
the table "What the actions take from sluice", do not say where the
setup reaches after the action's step. No scenario holds a later step's
`moon --version`. The planner's note: `GITHUB_PATH` is found only in
`.github/workflows` and the earlier-sluice test profiles, not in the
action's code, so this may need building as well as words. The action's
code is in `boomdrivedev/sluice-action`, outside this change.

## Outcome

Not archived. For the apply stage:

1. Make `root:fence` pass. List
   `crates/sluice/tests/profiles/github/earlier-sluice.yml` in the
   `git-remote-calls-yaml` rule's ignores with what it fetches for, or
   change the fixture. Also look at whether the template's ignore still
   needs to stand, since the template no longer runs a fetch.
2. Add the planner's line to `design.md`'s setup decision, and the
   scenario that a later step of the job runs `moon --version` and gets
   the release that the setup pins.
