## MODIFIED Requirements

### Requirement: The binary is installed when missing, asking first

The setup skill SHALL check `sluice --version` first and, when sluice is
missing or older than 0.12, SHALL propose an install or upgrade fit for the
host and run it only on the user's word. A sluice from the user's own flake
or Home Manager SHALL be left for the user to update. sluice publishes no
macOS archive, so on a Mac with neither nix nor Rust the skill SHALL say
so and propose installing nix first.

#### Scenario: No sluice on a Mac without nix

- **WHEN** a user asks to set up sluice on an Apple-silicon Mac where
  `sluice`, `nix` and `cargo` are not found
- **THEN** the skill says that sluice publishes no macOS archive,
  proposes installing nix and then sluice with it, and asks before
  running either

### Requirement: The skill's release install writes the version it installs

The skill's install from a release's archive SHALL name the release's
tag, and SHALL write that tag's version, with no `v`, to `sluice.version`
beside `sluice` and `wt-submit`, so the sluice it installs has a version.
It SHALL say that a sluice built from source or installed from the flake
alone has no version, which `sluice init actions`, `sluice init
codebuild` and `sluice pool check` need.

#### Scenario: A Mac without nix

- **WHEN** a user asks to set up sluice on an Apple-silicon Mac where
  `sluice` and `nix` are not found
- **THEN** the skill shows no install from a release's archive, since
  sluice publishes no macOS archive

#### Scenario: A Linux host without nix

- **WHEN** a user asks to set up sluice on an x86-64 Linux host where
  `sluice` and `nix` are not found
- **THEN** the skill shows the install of `sluice-x86_64-linux.tar.gz`
  from the latest release's tag into `~/.local/bin`, with that tag's
  version written to `~/.local/bin/sluice.version`, and asks before
  running it
