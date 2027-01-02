# versioning Specification

## Purpose
What sluice's tree, its binary and its packages say of sluice's version:
the tree carries none, the binary names its revision and its build, a
running sluice reads its version from the package that installed it, and
timber's publish names and tags each version.

## Requirements

### Requirement: No file of the tree carries sluice's version

`Cargo.toml` SHALL give no version, in `[workspace.package]` or in any
crate's `[package]`. `plugins/sluice/.claude-plugin/plugin.json`,
`plugins/sluice-board/.claude-plugin/plugin.json` and each entry of
`.claude-plugin/marketplace.json` SHALL give no `version`.
`plugins/herdr/herdr-plugin.toml`, whose `version` herdr requires, SHALL
give `unversioned` (`no-file-of-a-tree-carries-a-version`).

#### Scenario: Cargo's own lock

- **WHEN** cargo builds the workspace, whose manifests give no version
- **THEN** `Cargo.lock` holds the `0.0.0` that cargo writes for each of
  sluice's crates, which names no version of sluice

### Requirement: Only timber names, tags and releases a version

No script or workflow of the tree SHALL itself write a version, commit
one, make a tag or make a GitHub release. timber's publish names each
version under `cliff.toml` and tags the commit that `main` landed.
`cliff.toml` SHALL name no file for git-cliff to write, so sluice takes
no release commit.

#### Scenario: A landing of main

- **WHEN** a change lands on `main`
- **THEN** timber's publish, in `.github/workflows/timber.yml`, names and
  tags the version, and no other line of a workflow makes a tag or a
  release

### Requirement: A breaking change bumps the minor version while the major is 0

`.config/timber.toml` SHALL hold `breaking_always_bump_major = false` in
its one `[version]` table, for sluice and its site, so that while a
component's major version is 0 a breaking change is published as its next
minor version
(`a-breaking-change-bumps-the-minor-version-while-the-major-is-0`).

#### Scenario: A breaking change at 0.x

- **WHEN** sluice's last version is `0.4.2`, and a landing of `main` holds
  a commit `feat(cli)!: …`
- **THEN** timber publishes `0.5.0`, and not `1.0.0`

### Requirement: sluice --version names its revision and its build

`sluice --version` SHALL print `sluice revision <revision>, built by
<compiler> for <target>` and no version. `<revision>` is the commit the
binary was built from, `<compiler>` the compiler's `rustc -V` line, and
`<target>` the target it was built for. Two builds of one revision by one
compiler for one target SHALL print one line, whatever package installs
them.

#### Scenario: The line

- **WHEN** `sluice --version` is parsed by the command line of a build
- **THEN** it prints `sluice revision `, the build's revision,
  `, built by `, its compiler's line, ` for ` and its target, and no
  release numbers of sluice's
  (`the_version_line_names_the_revision_and_the_build` in
  `crates/sluice/src/lib.rs`)

#### Scenario: A build in a checkout

- **WHEN** cargo builds sluice in a checkout at commit `C`, and then
  again after a commit `D` on its branch
- **THEN** the first binary names revision `C` and the second `D`

### Requirement: The flake's package names no version

Each system's `packages.<system>.default` SHALL take no version from the
tree and SHALL give no `version`. It SHALL hand its build the revision as
`SLUICE_REVISION`: the flake's own revision, or its dirty revision for a
tree with changes. It SHALL read no variable of the builder's environment
and hand its build no version.

#### Scenario: Each system's package

- **WHEN** the flake's outputs are evaluated
- **THEN** no system's `packages.<system>.default` gives a `version`
- **AND** each hands its build `SLUICE_REVISION`, the flake's revision,
  and no `SLUICE_VERSION`
  ("The package names no version" in `nix/tests/version.nix`)

### Requirement: withVersion writes the version beside the binaries

Each system's package SHALL give `withVersion`, which takes three release
numbers and gives the package `sluice` at that version. It SHALL hold
each file of the package, `bin/sluice` and `bin/wt-submit` as the same
bytes, and `bin/sluice.version` holding the version. It SHALL build
nothing of sluice's. A version that is not three release numbers SHALL
fail its evaluation, naming it.

#### Scenario: A version's tag

- **WHEN** `packages.<system>.default.withVersion "98.76.54"` is
  evaluated
- **THEN** its `version` is `98.76.54`, its build copies the package's
  files and writes `98.76.54` to `bin/sluice.version`, and it compiles
  nothing ("withVersion writes the version beside the binaries" in
  `nix/tests/version.nix`)

#### Scenario: Not a version

- **WHEN** `packages.<system>.default.withVersion "0.88"` is evaluated
- **THEN** the evaluation fails, naming `0.88`

### Requirement: A running sluice reads its version from its package

A running sluice SHALL take its version from `sluice.version` in the
folder of its executable, the path resolved through every link: one line
of three release numbers. Where no such file is there, or it holds
anything else, the sluice SHALL have no version. sluice SHALL take no
version from its environment, its arguments or the tree it was built
from.

#### Scenario: A package that names a version

- **WHEN** a copy of sluice runs from a folder whose `sluice.version`
  holds `9.8.7`, and its `sluice daemon` starts the host process
- **THEN** its `sluice overview --json` gives `host_process.version`
  `9.8.7`
  (`a_sluice_reads_its_version_beside_its_executable` in
  `crates/sluice/tests/end_to_end/resident.rs`)

#### Scenario: Run through a link

- **WHEN** a link in another folder points at that copy, and the command
  runs through the link
- **THEN** its version is `9.8.7`

#### Scenario: No version beside it

- **WHEN** sluice runs from a folder that holds no `sluice.version`, or
  one that holds `9.8`
- **THEN** it has no version, and `host_process.version` is null for a
  host process it started
