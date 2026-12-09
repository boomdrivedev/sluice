## MODIFIED Requirements

### Requirement: The flake is a project of its own

The flake's `nix/` SHALL be a moon project, `nix`, listed in
`.moon/workspace.yml` with the language `nix`. Its check-fast tasks SHALL
be `nix:lint`, statix over `flake.nix` and `nix/`; `nix:typecheck`,
every system's package, each module in a system of its platform and each
git crate's hash; and `nix:test`, the cases under `nix/tests` and the
activation's. `nix:build`, in no tier, SHALL build the host's package.
Its format SHALL be `root:format`'s (rule core.21; record 0098).

#### Scenario: Listing the flake's project

- **WHEN** `moon query projects` runs in the repository
- **THEN** it lists `nix` with the language `nix`, and
  `moon query tasks` lists `nix:lint`, `nix:typecheck` and `nix:test`,
  each tagged `check-fast`, and `nix:build` with no tag

### Requirement: The flake's checks need no store and no network

`nix:typecheck` and `nix:test` SHALL evaluate offline and read-only
against a store that is none of the host's, reading the flake's inputs
and the git crates' trees where the devenv shell fetched them, by the
nix `devenv.nix` pins, as `nix:lint` runs the statix it pins. Each
failure SHALL be one line naming its case, and every case SHALL run
(rules core.21, core.24).

#### Scenario: A failing case

- **WHEN** a case under `nix/tests` fails and `moon run nix:test` runs
- **THEN** the task fails with one line, `nix: <case>: <what>`, for each
  failure, and every other case still runs

#### Scenario: No store and no network

- **WHEN** `sluice exec <base> -- moon run nix:test` runs under the
  gate's sandbox, which allows only localhost
- **THEN** `nix eval` reads the flake's inputs and the git crates' trees
  from the paths the devenv shell names, writes nothing to any store,
  and the task passes

## ADDED Requirements

### Requirement: Each git crate's hash is its tree's

The flake SHALL fetch each git package of `Cargo.lock` by the hash
`nix/git-crates.nix` holds beside the revision it was taken at.
`nix:typecheck` SHALL fail, naming the package, where one has no entry,
an entry names none, an entry's revision is not `Cargo.lock`'s, or its
hash is not that of the package's tree at that revision, as the devenv
shell fetched it.

#### Scenario: weir moved without its hash

- **WHEN** `Cargo.lock` names weir at a revision, and the weir entries
  of `nix/git-crates.nix` name another
- **THEN** the case fails with a line for each weir crate naming both
  revisions, and no line for another crate ("weir moved without its
  hash" in `nix/tests/package.nix`)

#### Scenario: A hash that is not its tree's

- **WHEN** the weir entries name `Cargo.lock`'s revision and hold the
  hash of weir's tree at fb6e9003, as the flake did from v0.117.0
- **THEN** the case fails with a line for each weir crate naming the
  hash it holds, and no line for another crate ("A hash that is not its
  tree's" in `nix/tests/package.nix`)

#### Scenario: A tree the shell did not fetch

- **WHEN** the devenv shell names no tree for weir's source
- **THEN** the case fails with a line for each weir crate naming the
  source ("A tree the shell did not fetch" in `nix/tests/package.nix`)

#### Scenario: The hashes held

- **WHEN** each entry names `Cargo.lock`'s revision and holds its tree's
  hash
- **THEN** `nix:typecheck` passes, and `moon run nix:build` builds the
  host's package
