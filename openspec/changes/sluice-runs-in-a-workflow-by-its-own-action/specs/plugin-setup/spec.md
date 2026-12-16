## MODIFIED Requirements

### Requirement: The skill's release install writes the version it installs

The skill's install from a release's archive SHALL name the release's
tag, and SHALL write that tag's version, with no `v`, to `sluice.version`
beside `sluice` and `wt-submit`, so the sluice it installs has a version.
It SHALL say that a sluice built from source or installed from the flake
alone has no version, which `sluice init codebuild` and `sluice pool
check` need.

#### Scenario: A Mac without nix

- **WHEN** a user asks to set up sluice on an Apple-silicon Mac where
  `sluice` and `nix` are not found
- **THEN** the skill shows the install of `sluice-aarch64-darwin.tar.gz`
  from the latest release's tag into `~/.local/bin`, with that tag's
  version written to `~/.local/bin/sluice.version`, and asks before
  running it
