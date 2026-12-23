## ADDED Requirements

### Requirement: Each install in a pool's workflows writes the version it downloaded

Each step of the workflows that `sluice init actions` writes that
installs sluice SHALL write the version it downloaded to
`sluice.version` beside the binaries, once it has unpacked them, so that
the pool's sluice reads the version that its workflow pins. A release's
archive holds no version, and the install that takes it records it.
(`a-tool-reads-its-version-from-the-package-that-installed-it@41afd6e985c5`)

#### Scenario: Each install writes the version

- **WHEN** `sluice init actions` writes the workflows from a sluice of
  version `1.2.3`
- **THEN** each step that installs sluice, three in `sluice.yml` and one
  in `sluice-pr.yml`, writes `$SLUICE_VERSION`, `1.2.3`, to
  `sluice.version` in the folder that it unpacked the release into,
  after it unpacks it
  (`each_install_writes_the_version_it_downloaded_beside_sluice` in
  `crates/sluice/src/profiles/github/workflows.rs`)
