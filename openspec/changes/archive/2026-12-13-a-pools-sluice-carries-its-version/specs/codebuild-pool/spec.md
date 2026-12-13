## ADDED Requirements

### Requirement: Each build of a pool's stack writes the version it downloaded

Each build of the stack that `sluice init codebuild` writes that
downloads sluice SHALL write the version it downloaded to
`sluice.version` beside the binaries, once it has unpacked them. A run
build SHALL download the release again only where the `sluice.version`
beside the sluice that an earlier build left is missing or names another
version. It SHALL NOT read `sluice --version`, which names a revision.
(`a-tool-reads-its-version-from-the-package-that-installed-it@41afd6e985c5`)

#### Scenario: Each build writes the version

- **WHEN** `sluice init codebuild` writes the stack from a sluice of
  version `1.2.3`
- **THEN** each run project and the sign project write
  `$SLUICE_VERSION` to `$HOME/.local/bin/sluice.version` after they
  unpack the release
  (`each_build_writes_the_version_it_downloaded_beside_sluice` in
  `crates/sluice/src/profiles/codebuild/template.rs`)

#### Scenario: A run build downloads only for another version

- **WHEN** a run build starts on an instance where an earlier build left
  sluice in `$HOME/.local/bin`
- **THEN** it downloads the release only where `sluice.version` there is
  missing or is not `$SLUICE_VERSION`, and it runs no `sluice --version`
  (`each_build_writes_the_version_it_downloaded_beside_sluice` in
  `crates/sluice/src/profiles/codebuild/template.rs`)

## MODIFIED Requirements

### Requirement: sluice init codebuild and sluice pool check need a sluice with a version

The stack that `sluice init codebuild` writes SHALL download the release
of the version that the writing sluice's package names, and `sluice pool
check` SHALL read a buildspec against what that version writes. Run from
a sluice of no version, each, and `sluice init codebuild --stack`, SHALL
write and read nothing of the pool, exit non-zero, and say it needs a
sluice installed from a release, naming its revision.
(`a-tool-reads-its-version-from-the-package-that-installed-it@41afd6e985c5`)

#### Scenario: A sluice with a version

- **WHEN** `sluice init codebuild` runs from a sluice of version `9.8.7`
- **THEN** the stack's builds download `releases/download/v9.8.7/`, and
  its description names sluice 9.8.7
  (`init_codebuild_pins_the_version_its_package_names` in
  `crates/sluice/tests/cli.rs`)

#### Scenario: A sluice of no version

- **WHEN** `sluice init codebuild`, with `--stack` or without, or
  `sluice pool check` runs from a sluice of no version
- **THEN** it writes no stack and no policy, reads no pool and no key,
  exits non-zero, and says it needs a sluice installed from a release,
  naming its revision
  (`pool_setup_refuses_a_sluice_of_no_version` in
  `crates/sluice/tests/cli.rs`)
