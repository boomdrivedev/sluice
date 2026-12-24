# Verify: a-pools-run-installs-what-the-tree-under-test-names

Branch `change/a-pools-run-installs-what-the-tree-under-test-names` at
`322d551b6`, cut from `bolt/sluice-starts-only-pool-runs-that-can-help`,
which stood at `bae6d9631`. Verified 2026-12-24.

**Outcome: the checks pass and every requirement is met.**

## The gate's checks

`sluice exec bolt/sluice-starts-only-pool-runs-that-can-help`, run once in
the place with no command, exited 0: 38 tasks passed, 37 of them replayed
from results already kept under their keys.

Among them are `root:format`, `root:lint`, `root:licenses`,
`root:commits`, `root:specs`, `root:changes`, `core:test` (361 tests),
`cli:test` (1758 tests), `conformance:test` (560 tests), `setup:test`,
`seams:test`, `store:test`, `forge:test`, `forge-fake:test`, `fakes:test`,
`cli:count`, `core:count` and `cli:aws`.

The run left out `cli:dist-x86_64-linux`, `cli:dist-aarch64-linux` and
`site:archive`, which run only in the forge.

## OpenSpec

With the repository's pinned OpenSpec, 1.14.3:

- `openspec validate <change> --strict`: the change is valid.
- `openspec instructions apply --change <change> --json`: 16 of 16 tasks
  done, state `all_done`.
- In a scratch copy of `openspec`, `openspec archive <change> --yes`, then
  `openspec validate actions-pool --type spec --strict`, pass: 3
  requirements added, 3 modified.

## The specs against the work

Delta spec `specs/actions-pool/spec.md`. Each test named here passed in
the gate's run. The tests are in `crates/sluice/tests/cli.rs`, unless said.

### sluice job setup names the setup a pool's job installs

Met.

- A claimed run, one line for each setup, a setup that an earlier one
  gives, a claim that holds no run, and a claim of a pool the policy does
  not name: `job_setup_names_the_pools_setup`.
- A pull request's head, and neither a claim nor a head:
  `job_setup_of_a_head_reads_the_heads_tree`, which also holds that
  `--head` and `--claim` exclude each other.

### A pool's job on GitHub enters its setup in place of the toolchain

Met.

- proto, devenv, and a chain of both in either order:
  `job_run_on_a_pool_on_github_enters_its_setup_in_place_of_the_toolchain`,
  which also holds that a CodeBuild pool's run keeps `[tests] toolchain`.
- A host's run:
  `a_hosts_run_keeps_the_toolchain_where_its_pool_names_a_setup` in
  `crates/sluice/tests/exec.rs`.

### sluice job setup refuses a version the setup crate does not hold

Met. `job_setup_refuses_a_version_the_setup_crate_does_not_hold` holds both
scenarios, and that the branch's own `.prototools` decides nothing.

### A pool's setup is read from the tree under test

Met, by `Sluice::setup_at` and `policy::setup_in`, the one reading that the
host, `sluice job setup` and `sluice job run` share.

- An older branch takes in a main that names a setup:
  `an_older_branch_takes_in_a_setup_and_its_first_run_starts`.
- A submission that brings a new setup, and a pull request's head:
  `job_run_on_a_pool_on_github_enters_its_setup_in_place_of_the_toolchain`.
- A submission that changes its gate beside its setup:
  `a_tree_that_brings_a_setup_changes_no_part_of_its_gate`.
- Another part of the tree's policy cannot be read:
  `policy::tests::a_trees_setup_is_read_alone` in `crates/sluice-core`.
  `a_trees_setup_is_read_at_its_own_revision` there holds the revision.

### A tree whose setup cannot be read starts no job

Met, by `perform_dispatches` and `setup_unread` in
`crates/sluice-core/src/step.rs`.

- A setup that sluice does not list, a tree that does not name the pool,
  and another run in the same round:
  `a_tree_whose_setup_sluice_does_not_list_starts_no_job` in
  `crates/sluice-conformance/tests/could_not_start.rs`.
- What `sluice status main` says, and the operator's warning:
  `status_names_a_setup_that_sluice_does_not_list`.
- A CodeBuild pool: `a_codebuild_pools_job_reads_no_setup_of_the_tree` in
  `could_not_start.rs`.

### A pool's job says why its tree's setup cannot be read

Met. `a_pools_job_says_why_its_trees_setup_cannot_be_read` holds both
scenarios, each for a head and for a claim.

`sluice job run` hands over `why` with no `step`, since the branch's run
job hands over no step yet. Task 2.5 asks for the step only where it does.

## The docs

`reference/commands.md`, `reference/configuration.md` and
`guides/pools.md` were read against the spec, and agree with it. `vale`,
which tasks 2.7, 3.6 and 3.7 name, was not run again here. The task that
the proof fails on the code before 2.1 was not repeated either.
