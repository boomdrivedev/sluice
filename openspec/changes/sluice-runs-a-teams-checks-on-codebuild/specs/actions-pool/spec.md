# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: A pool on GitHub alone names the setup of its machines`
- TO: `### Requirement: A pool that starts jobs names the setup of its machines`

## MODIFIED Requirements

### Requirement: A pool that starts jobs names the setup of its machines

`[pools.<name>] setup` SHALL name the setup of the machines of a pool that
starts jobs, on GitHub or on CodeBuild: one name, or a list of names in the
order of their install, each once, of the setups sluice knows, `proto`,
`nix` and `devenv`.
sluice SHALL refuse the policy where a pool's `setup` names another,
names one twice or is of another form, or where a pool of hosts names a
setup, naming the setups it knows
(`a-pool-names-the-setup-of-its-machines@6f5c735edc51`).

#### Scenario: One setup

- **WHEN** `[pools.github]` names `setup = "proto"`
- **THEN** the policy reads, the pool's setup `proto`
  (`a_pool_on_github_names_its_setup` in
  `crates/sluice-core/src/policy.rs`)

#### Scenario: A pool that names no setup

- **WHEN** `[pools.github]` names no `setup`
- **THEN** the policy reads, the pool naming no setup
  (`a_pool_on_github_names_its_setup` in
  `crates/sluice-core/src/policy.rs`)

#### Scenario: A setup sluice does not know

- **WHEN** `[pools.github]` names `setup = ["proto", "bun"]`
- **THEN** the policy is refused, naming `[pools.github] setup`, `bun`,
  and `proto`, `nix` and `devenv`
  (`a_setup_sluice_does_not_know_is_refused` in
  `crates/sluice-core/src/policy.rs`)

#### Scenario: A pool on CodeBuild

- **WHEN** `[pools.aws]`, a `codebuild` pool, names `setup = "proto"`
- **THEN** the policy reads, the pool's setup `proto`

#### Scenario: A pool of hosts

- **WHEN** `[pools.studio]`, a pool of hosts, names `setup = "proto"`
- **THEN** the policy is refused, naming `[pools.studio]` and `setup`
