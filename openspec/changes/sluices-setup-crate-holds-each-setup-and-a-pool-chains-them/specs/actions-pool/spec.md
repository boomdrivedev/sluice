## MODIFIED Requirements

### Requirement: sluice job setup names the setup a pool's job installs

`sluice job setup --branch <b>` SHALL answer the setups that the pool of
`--claim <c>`, or with no claim the branch's one pool on GitHub, names,
read with the tree from the branch's current revision: each in order,
with each release it installs, its version and archives with their
SHA-256, the command that enters it, or the earlier setup that gives it,
as `known-setups` resolves them. It SHALL write nothing, and SHALL exit
1 with why where the policy names no such pool on GitHub.

#### Scenario: A claimed run

- **WHEN** `main`'s policy names `[pools.github]` with `setup = ["nix",
  "proto"]`, its tree names no version of proto, and `sluice job setup
  --claim pool/github/4 --branch main --json` runs
- **THEN** it prints one JSON document naming the pool `github` and, in
  order, `nix`, installing Nix 2.36.0, and `proto`, installing proto
  0.64.2, each release with its archive and SHA-256 for Linux on x86_64,
  Linux on arm64 and macOS on arm64, neither given by another nor
  entered by a command, and exits 0; the records of `main` are as they
  were (`job_setup_names_the_pools_setup` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: One line for each setup

- **WHEN** the same pool's setup is asked with no `--json`
- **THEN** it prints `nix 2.36.0` and then `proto 0.64.2`, one to a line
  (`job_setup_names_the_pools_setup` in `crates/sluice/tests/cli.rs`)

#### Scenario: A setup that an earlier one gives

- **WHEN** `[pools.github]` names `setup = ["devenv", "proto"]`
- **THEN** `devenv` installs Nix 2.36.0 and devenv 2.4.0 and is entered
  by `devenv print-dev-env`, and `proto` is given by `devenv` and
  installs nothing; with no `--json` it prints `devenv 2.4.0, with nix
  2.36.0` and then `proto, given by devenv`
  (`job_setup_names_the_pools_setup` in `crates/sluice/tests/cli.rs`)

#### Scenario: A pull request's head

- **WHEN** `main`'s policy names one pool on GitHub, `[pools.github]`,
  with no setup, and `sluice job setup --branch main --json` runs
- **THEN** it prints `{"pool":"github","setup":[]}` and exits 0
  (`job_setup_names_the_pools_setup` in `crates/sluice/tests/cli.rs`)

#### Scenario: A claim of a pool the policy does not name

- **WHEN** `sluice job setup --claim pool/other/4 --branch main` runs
  and `main`'s policy names no pool `other` on GitHub
- **THEN** it prints nothing on its standard output, says that `main`'s
  policy names no pool `other` on GitHub, and exits 1
  (`job_setup_names_the_pools_setup` in `crates/sluice/tests/cli.rs`)

### Requirement: A pool's job on GitHub enters its setup in place of the toolchain

On a pool on GitHub, `sluice job run` SHALL equip the run's checkout
with the pool's setups in place of `[tests] toolchain`, each entered
inside the ones before it by the one command `known-setups` gives the
chain, `devenv print-dev-env` for `devenv`; the run keeps the job's
`PATH` and `PROTO_HOME`. A pool with no setup SHALL have no toolchain
step. A host's run, and a CodeBuild pool's, SHALL keep `[tests]
toolchain` (`a-pool-names-the-setup-of-its-machines@0f8ba9b0548e`).

#### Scenario: A pool that names proto

- **WHEN** `main`'s policy names `[tests] toolchain = ["devenv",
  "print-dev-env"]` and `[pools.github]` with `setup = "proto"`, and
  `sluice job run --claim pool/github/4 --branch main` starts the
  claimed run
- **THEN** the run is equipped with no toolchain step, and `devenv` is
  not run
  (`job_run_on_a_pool_on_github_enters_its_setup_in_place_of_the_toolchain`
  in `crates/sluice/tests/cli.rs`)

#### Scenario: A pool that names devenv

- **WHEN** `[pools.github]` names `setup = "devenv"` and `[tests]
  toolchain` names `["direnv", "export", "bash"]`
- **THEN** the run's toolchain step runs `devenv print-dev-env`, and
  not the policy's toolchain
  (`job_run_on_a_pool_on_github_enters_its_setup_in_place_of_the_toolchain`
  in `crates/sluice/tests/cli.rs`)

#### Scenario: A chain of devenv and proto

- **WHEN** `[pools.github]` names `setup = ["devenv", "proto"]`, or
  `setup = ["proto", "devenv"]`, and `[tests] toolchain` names
  `["direnv", "export", "bash"]`
- **THEN** the run's toolchain step runs `devenv print-dev-env` alone
  (`job_run_on_a_pool_on_github_enters_its_setup_in_place_of_the_toolchain`
  in `crates/sluice/tests/cli.rs`)

#### Scenario: A host's run

- **WHEN** `main`'s policy names `[tests] toolchain = ["devenv",
  "print-dev-env"]` and `[pools.github]` with `setup = "proto"`, and
  `sluice exec main` runs main's checks on a host
- **THEN** its run's toolchain step runs `devenv print-dev-env`, as
  `[tests] toolchain` names
  (`a_hosts_run_keeps_the_toolchain_where_its_pool_names_a_setup` in
  `crates/sluice/tests/exec.rs`)

## ADDED Requirements

### Requirement: sluice job setup refuses a version the setup crate does not hold

Where the branch's tree at its current revision names a version of a
setup that the pool installs, and sluice's setup crate does not hold
that version's release, `sluice job setup` SHALL print nothing on its
standard output, say which setup, version and file, and the version the
crate holds, and exit 1, so sluice's action installs nothing
(`a-pool-names-the-setup-of-its-machines@0f8ba9b0548e`, point 6).

#### Scenario: A proto the crate does not hold

- **WHEN** `main`'s policy names `[pools.github]` with `setup = "proto"`,
  `main`'s `.prototools` holds `proto = "0.63.1"`, and `sluice job
  setup --claim pool/github/4 --branch main --json` runs
- **THEN** it prints nothing on its standard output, says that
  `.prototools` names proto 0.63.1 and that sluice holds proto 0.64.2,
  and exits 1
  (`job_setup_refuses_a_version_the_setup_crate_does_not_hold` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: The same version given by an earlier setup

- **WHEN** the pool names `setup = ["devenv", "proto"]` and `main`'s
  `.prototools` holds `proto = "0.63.1"`
- **THEN** it answers with `proto` given by `devenv`, and exits 0
  (`job_setup_refuses_a_version_the_setup_crate_does_not_hold` in
  `crates/sluice/tests/cli.rs`)
