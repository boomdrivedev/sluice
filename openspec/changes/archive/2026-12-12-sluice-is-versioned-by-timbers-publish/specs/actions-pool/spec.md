## ADDED Requirements

### Requirement: sluice init actions needs a sluice with a version

The workflows that `sluice init actions` writes SHALL download the
release of the version that the writing sluice's package names, `v<x.y.z>`.
Run from a sluice of no version, `sluice init actions` SHALL write
nothing, exit non-zero, and say that it needs a sluice installed from a
release, naming its own revision.
(`a-tool-reads-its-version-from-the-package-that-installed-it@41afd6e985c5`)

#### Scenario: A sluice with a version

- **WHEN** `sluice init actions` runs from a sluice of version `9.8.7`
- **THEN** both workflows download `releases/download/v9.8.7/` and say
  they were written by sluice 9.8.7
  (`init_actions_pins_the_version_its_package_names` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: A sluice of no version

- **WHEN** `sluice init actions` runs from a sluice of no version
- **THEN** it writes no workflow and no policy line, exits non-zero, and
  says it needs a sluice installed from a release, naming its revision
  (`init_actions_refuses_a_sluice_of_no_version` in
  `crates/sluice/tests/cli.rs`)
