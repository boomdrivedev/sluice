## ADDED Requirements

### Requirement: A command's hello gives its version, its revision and its build

A command SHALL say in its hello its version, empty where its package
names none, its revision and its build. `host/version` SHALL name the
host process's revision and build beside its version, pid and start. The
overview's `host_process` SHALL give `revision` and `build`, and
`version` null where the host process has no version.
(`a-tool-reads-its-version-from-the-package-that-installed-it@41afd6e985c5`)

#### Scenario: A sluice with a version

- **WHEN** a copy of sluice whose `sluice.version` holds `9.8.7` starts
  the host process with `sluice overview --json`
- **THEN** its hello says `9.8.7`, its revision and its build
- **AND** `host_process` gives `version` `9.8.7`, and the revision and
  build that `sluice --version` names
  (`the_hello_names_the_version_the_revision_and_the_build` in
  `crates/sluice/tests/end_to_end/resident.rs`)

#### Scenario: A sluice of no version

- **WHEN** a sluice whose folder holds no `sluice.version` starts the
  host process
- **THEN** its hello's version is empty, and `host_process.version` is
  null beside its revision and build

### Requirement: A sluice of no version counts older than every version

A sluice of no version SHALL count older than every version, and as old
as another of no version. It SHALL ask no host process to hand over or
to end. It SHALL use the host process that answers as it is. It SHALL
start a host process only where `host/newest` names no version. Where it
starts none, its words SHALL call it a sluice of no version and name its
revision.
(`a-tool-reads-its-version-from-the-package-that-installed-it@41afd6e985c5`)

#### Scenario: A versioned host process answers

- **WHEN** a host process of sluice 9.0.0 answers, and a command of a
  sluice of no version runs
- **THEN** the command asks for no hand-over, and uses the host process
  with its pid and its `since` as before
  (`a_sluice_of_no_version_uses_a_versioned_host_process_as_it_is` in
  `crates/sluice/tests/end_to_end/resident.rs`)

#### Scenario: A versioned host process has run, and none answers

- **WHEN** `host/newest` names sluice 9.0.0, no host process answers, and
  an `overview --json` of a sluice of no version runs
- **THEN** it starts no host process and exits 3, saying that a sluice of
  no version, at its revision, starts no host process where sluice 9.0.0
  has run, and which file to remove

#### Scenario: No versioned host process has run

- **WHEN** `host/newest` is absent, or names no version, and an
  `overview --json` of a sluice of no version runs
- **THEN** it starts the host process, and the overview gives its pid

#### Scenario: An ask to hand over or to end

- **WHEN** a connection of a sluice of no version asks a host process of
  sluice 9.0.0 to hand over, or a `sluice daemon` of no version asks it
  to end
- **THEN** the host process answers with an error that names sluice 9.0.0
  and a sluice of no version, and goes on as it was
