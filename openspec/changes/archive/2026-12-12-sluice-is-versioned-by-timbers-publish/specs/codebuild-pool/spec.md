## ADDED Requirements

### Requirement: sluice init codebuild and sluice pool check need a sluice with a version

The stack that `sluice init codebuild` writes SHALL download the release
of the version that the writing sluice's package names, and `sluice pool
check` SHALL read a buildspec against what that version writes. Run from
a sluice of no version, each SHALL write and read nothing of the pool,
exit non-zero, and say that it needs a sluice installed from a release,
naming its own revision.
(`a-tool-reads-its-version-from-the-package-that-installed-it@41afd6e985c5`)

#### Scenario: A sluice with a version

- **WHEN** `sluice init codebuild` runs from a sluice of version `9.8.7`
- **THEN** the stack's builds download `releases/download/v9.8.7/`, and
  its description names sluice 9.8.7
  (`init_codebuild_pins_the_version_its_package_names` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: A sluice of no version

- **WHEN** `sluice init codebuild` or `sluice pool check` runs from a
  sluice of no version
- **THEN** it writes no stack and reads no pool, exits non-zero, and says
  it needs a sluice installed from a release, naming its revision
  (`pool_setup_refuses_a_sluice_of_no_version` in
  `crates/sluice/tests/cli.rs`)
