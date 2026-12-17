## MODIFIED Requirements

### Requirement: sluice is one component of timber's policy

`.config/timber.toml` SHALL declare one component, `sluice`, with the tag
prefix `v`. Its outputs SHALL be `sluice-x86_64-linux.tar.gz` and
`sluice-aarch64-linux.tar.gz` alone, each packed as `file` and made by
`cli:dist-<system>`: sluice publishes no macOS archive, since deneb, the
Mac that would build it, has no store to push its cache entry to. Its
paths SHALL be the inputs of those tasks. `root:release` SHALL fail
where an output's task is no task of `cli`, where a path that the tasks
read is not among the component's paths, or where the component names
another output.

#### Scenario: The tree as it lands

- **WHEN** `root:release` reads `.config/timber.toml` and the tasks of
  `cli`
- **THEN** it passes: each output's task is a task of `cli`, and each of
  its inputs is among the component's paths

#### Scenario: A task that moon lacks

- **WHEN** `[build.outputs."sluice-x86_64-linux.tar.gz"]` names
  `task = "cli:dist-x86-linux"`
- **THEN** `root:release` fails, naming the output and the task
  ("a task moon lacks" in `check-release-cases.sh`)

#### Scenario: An input outside the component

- **WHEN** a dist task reads `schema/**` and the component's paths leave
  it out
- **THEN** `root:release` fails, naming the task and `schema/**`

#### Scenario: A macOS archive among the outputs

- **WHEN** the component's outputs name `sluice-aarch64-darwin.tar.gz`
- **THEN** `root:release` fails, naming it as none of the release's
  archives

### Requirement: Main's gate requires the archives, built on the pool

`main` SHALL require `#check-static` on `macos-arm64`, and each
`cli:dist-<system>` of the release's archives on its own system:
`linux-x64` and `linux-arm64`. Only the pool SHALL have runners for
those, and deneb's signer SHALL claim `macos-arm64` alone, so no archive
is built on deneb. `main` SHALL require no dist task of `cli` whose
archive the release does not publish. A bolt's gate SHALL require none
of them
(`a-bolts-gate-runs-the-unit-and-seam-tiers-and-mains-gate-adds-the-binary-tier@fe209f764601`).

#### Scenario: The policy

- **WHEN** `root:release` reads `.config/sluice.toml`
- **THEN** `main` requires each output's task on a system that
  `[pools.forge]` has a runner for and that `[signers.sessions]` does not
  claim, and `bolt/*` requires none of them

#### Scenario: A dist task deneb could take

- **WHEN** `[signers.sessions]` claims every system
- **THEN** `root:release` fails, naming `sessions` and `linux-x64`

#### Scenario: A macOS archive in main's gate

- **WHEN** `main` requires `cli:dist-aarch64-darwin`
- **THEN** `root:release` fails, naming it as a task whose archive the
  release does not publish

### Requirement: The GitHub release follows beta

`.config/timber.toml` SHALL declare the installation `github` of
`sluice`. It SHALL follow `beta`, be applied by GitHub Actions, and
target `github_release`, with the credential `sluice-releases` and the
two Linux archives as its assets. So each version that `beta` takes, and
each `stable` version after it, has the archives that the pools download
on Linux.

#### Scenario: The installation

- **WHEN** `root:release` reads `.config/timber.toml`
- **THEN** `github` names `channel = "beta"`, `runs = { ci =
  "github-actions" }`, and `target.github_release` with each output as
  an asset
