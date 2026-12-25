# Spec Delta

## MODIFIED Requirements

### Requirement: sluice job setup names the setup a pool's job installs

`sluice job setup --branch <b>` SHALL answer the setups that the tree
under test names for the pool of `--claim <c>`, or with no claim for the
branch's one pool on GitHub: each in order, with each release it
installs, its version and archives with their SHA-256, the command that
enters it, or the earlier setup that gives it, as `known-setups` resolves
them. It SHALL write nothing, and SHALL exit 1 with why where the
branch's policy names no such pool on GitHub.

#### Scenario: A claimed run

- **WHEN** `pool/github/4` holds the run of a combination of `main`
  whose policy names `[pools.github]` with `setup = ["nix", "proto"]`,
  its tree names no version of proto, and `sluice job setup --claim
  pool/github/4 --branch main --json` runs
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
  with `setup = "proto"`, a pull request's head names that pool with no
  setup, and `sluice job setup --head <the head> --branch main --json`
  runs
- **THEN** it prints `{"pool":"github","setup":[]}` and exits 0
  (`job_setup_of_a_head_reads_the_heads_tree` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: Neither a claim nor a head

- **WHEN** `sluice job setup --branch main` runs in a clone whose `HEAD`
  is a pull request's head, as sluice's action makes it, and that head
  names `setup = "proto"` where `main` names none
- **THEN** it prints `proto 0.64.2`, the head's setup, and exits 0

#### Scenario: A claim that holds no run

- **WHEN** `main`'s policy names `[pools.github]`, no run of `main` is
  held under `pool/github/9`, and `sluice job setup --claim
  pool/github/9 --branch main` runs
- **THEN** it prints nothing on its standard output, says that no run of
  `main` is held under `pool/github/9`, and exits 1

#### Scenario: A claim of a pool the policy does not name

- **WHEN** `sluice job setup --claim pool/other/4 --branch main` runs
  and `main`'s policy names no pool `other` on GitHub
- **THEN** it prints nothing on its standard output, says that `main`'s
  policy names no pool `other` on GitHub, and exits 1
  (`job_setup_names_the_pools_setup` in `crates/sluice/tests/cli.rs`)

### Requirement: A pool's job on GitHub enters its setup in place of the toolchain

On a pool on GitHub, `sluice job run` SHALL equip the checkout with the
setups that the tree under test names, in place of `[tests] toolchain`,
by the one command `known-setups` gives the chain, `devenv print-dev-env`
for `devenv`; the run keeps the job's `PATH` and `PROTO_HOME`. With no
setup there SHALL be no toolchain step. A host's run, and a CodeBuild
pool's, SHALL keep `[tests] toolchain`
(`a-pool-names-the-setup-of-its-machines@6ba3a963658c`).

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

### Requirement: sluice job setup refuses a version the setup crate does not hold

Where the tree under test names a version of a
setup that the pool installs, and sluice's setup crate does not hold
that version's release, `sluice job setup` SHALL print nothing on its
standard output, say which setup, version and file, and the version the
crate holds, and exit 1, so sluice's action installs nothing
(`a-pool-names-the-setup-of-its-machines@6ba3a963658c`, point 6).

#### Scenario: A proto the crate does not hold

- **WHEN** `pool/github/4` holds the run of a combination whose policy
  names `[pools.github]` with `setup = "proto"` and whose `.prototools`
  holds `proto = "0.63.1"`, and `sluice job setup --claim pool/github/4
  --branch main --json` runs
- **THEN** it prints nothing on its standard output, says that
  `.prototools` names proto 0.63.1 and that sluice holds proto 0.64.2,
  and exits 1
  (`job_setup_refuses_a_version_the_setup_crate_does_not_hold` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: The same version given by an earlier setup

- **WHEN** that combination names `setup = ["devenv", "proto"]` for the
  pool, and its `.prototools` holds `proto = "0.63.1"`
- **THEN** it answers with `proto` given by `devenv`, and exits 0
  (`job_setup_refuses_a_version_the_setup_crate_does_not_hold` in
  `crates/sluice/tests/cli.rs`)

## ADDED Requirements

### Requirement: A pool's setup is read from the tree under test

sluice SHALL read a pool's `setup`, and the version of each setup, from
the tree under test: a claimed run's combination, or a pull request's
head. It SHALL read the pool's other keys, and the gate, from the
branch's current revision, so no submission changes the checks that
judge it (`a-pool-names-the-setup-of-its-machines@6ba3a963658c`,
`a-branchs-gate-is-read-from-its-current-revision@53ce3bf5686b`).

#### Scenario: An older branch takes in a main that names a setup

- **WHEN** `bolt/x`'s policy names `[pools.github]` with no setup and
  `[tests] toolchain = ["devenv", "print-dev-env"]`, `main`'s names
  `setup = "proto"` for that pool, and `bolt/x` takes `main` in
- **THEN** the first job of that combination is answered `proto` by
  `sluice job setup`, and its `sluice job run` starts the run with no
  toolchain step

#### Scenario: A submission that brings a new setup

- **WHEN** `main` names `setup = "proto"`, and #1's tree names `setup =
  "devenv"`
- **THEN** the job of `main + #1` is answered `devenv`, and the run's
  toolchain step runs `devenv print-dev-env`

#### Scenario: A submission that changes its gate beside its setup

- **WHEN** #1's tree names a new setup, and also another `require` for
  `main` and another runner for the pool
- **THEN** the job starts on the runner that `main` names, and the run
  is given the checks that `main` requires

#### Scenario: A pull request's head

- **WHEN** `main` names no setup for its pool, a pull request's head
  names `setup = "devenv"`, and `sluice job run --head <the head>
  --branch main` runs
- **THEN** the run's toolchain step runs `devenv print-dev-env`

#### Scenario: Another part of the tree's policy cannot be read

- **WHEN** the tree names `setup = "proto"` for the pool, and a key
  elsewhere in its policy that sluice does not know
- **THEN** the setup is read as `proto`

### Requirement: A tree whose setup cannot be read starts no job

Before it starts a job on a pool on GitHub, sluice SHALL read the setup
that the combination names. Where the tree names a setup that sluice does
not list, or names no such pool, it SHALL start no job. It SHALL keep the
fault under `pool/<pool>` with the step `setup` and why, blame no
submission, and go on with the round
(`a-run-whose-gate-never-started-blames-no-one@37faf01a03a0`).

#### Scenario: A setup that sluice does not list

- **WHEN** #1's tree names `setup = "bun"` for the pool `github`, and
  the host that leads `main` reaches its run
- **THEN** no job starts, `sluice status main` names `pool/github`, the
  step `setup`, `bun` and the setups that sluice knows, the operator is
  warned, #1 is not blamed, and the combination counts no runs in a row

#### Scenario: A tree that does not name the pool

- **WHEN** #1's tree renames `[pools.github]` to `[pools.actions]`
- **THEN** no job starts, and the fault says that the policy at the
  combination's revision names no pool `github`

#### Scenario: Another run in the same round

- **WHEN** #1's combination on `main` names `bun`, and a check asked for
  at `main`'s landed revision, which names `proto`, waits for its job in
  the same pool
- **THEN** the asked check's job starts

#### Scenario: A CodeBuild pool

- **WHEN** the branch's pool is on CodeBuild, and the combination's tree
  names no pool of that name
- **THEN** the job starts, since no setup is read for that pool

### Requirement: A pool's job says why its tree's setup cannot be read

Where the setup of the tree under test cannot be read, `sluice job setup`
SHALL print nothing on its standard output, say why and exit 1. `sluice
job run` SHALL start nothing and hand over why, "could not start: " and
the words, so the run is one that could not start.

#### Scenario: A pull request's head

- **WHEN** a pull request's head names `setup = "bun"`, and `sluice job
  setup --head <the head> --branch main` runs
- **THEN** it prints nothing on its standard output, names `bun` and the
  setups that sluice knows, and exits 1

#### Scenario: A run job

- **WHEN** `sluice job run` starts the run of a tree that names `bun`
- **THEN** no check runs, `why` begins "could not start: " and names
  `bun`, no report is kept, and it exits 3
