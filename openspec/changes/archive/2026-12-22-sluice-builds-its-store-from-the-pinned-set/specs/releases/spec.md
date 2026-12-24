# Spec Delta

## MODIFIED Requirements

### Requirement: sluice and its site are the components of timber's policy

`.config/timber.toml` SHALL declare two components: `sluice`, prefix `v`,
whose outputs are `sluice-x86_64-linux.tar.gz` and
`sluice-aarch64-linux.tar.gz`, each made by `cli:dist-<system>`; and
`site`, prefix `site-v`, whose output is `sluice-site.tar.gz`, made by
`site:archive`. Each output SHALL be packed as `file`, and each
component's paths SHALL be its tasks' inputs. `root:release` SHALL fail
naming each break of these.

#### Scenario: The tree as it lands

- **WHEN** `root:release` reads `.config/timber.toml` and the tasks of
  `cli` and `site`
- **THEN** it passes: each output's task is a task of its project, and
  each of its inputs is among its component's paths

#### Scenario: A task that moon lacks

- **WHEN** `[build.outputs."sluice-x86_64-linux.tar.gz"]` names
  `task = "cli:dist-x86-linux"`
- **THEN** `root:release` fails, naming the output and the task
  ("a task moon lacks" in `check-release-cases.sh`)

#### Scenario: An input outside the component

- **WHEN** a dist task reads `plugins/**` and the component's paths leave
  it out
- **THEN** `root:release` fails, naming the task and `plugins/**`

#### Scenario: An input outside the site

- **WHEN** `site:archive` reads `docs/diagrams/sluice.py` and the site's
  paths leave it out
- **THEN** `root:release` fails, naming the task, the diagram and the
  component `site`

#### Scenario: A macOS archive among the outputs

- **WHEN** the component's outputs name `sluice-aarch64-darwin.tar.gz`
- **THEN** `root:release` fails, naming it as none of the release's
  archives
