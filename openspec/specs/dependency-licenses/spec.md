# dependency-licenses Specification

## Purpose
The gate's read of the license of each crate that sluice's build takes, so that no dependency binds sluice's own license, MIT OR Apache-2.0.

## Requirements

### Requirement: The gate fails a crate whose license would bind sluice's

`root:licenses` SHALL read, with the cargo-deny `devenv.nix` pins, the license of each crate that the build of the workspace's crates resolves, for every target and every feature, dev-dependencies among them. It SHALL fail naming each crate with no license, or with only licenses that `deny.toml` does not allow it. It SHALL be tagged `check-static`, so each branch's gate runs it.

#### Scenario: The tree as it is

- **WHEN** `root:licenses` runs over the tree
- **THEN** each crate has a license on the list, an OR of licenses with one on it, or a license `deny.toml` allows for that crate by name, and the task passes

#### Scenario: A crate whose license is off the list

- **WHEN** `root:licenses-cases` runs cargo-deny with the tree's `deny.toml` over a scratch workspace whose crate takes a crate under GPL-3.0
- **THEN** cargo-deny fails, naming the crate and GPL-3.0

#### Scenario: A crate with no license

- **WHEN** `root:licenses-cases` runs cargo-deny with the tree's `deny.toml` over a scratch workspace whose crate takes a crate that names no license
- **THEN** cargo-deny fails, naming the crate

#### Scenario: A crate that one side of an OR leaves free

- **WHEN** `root:licenses-cases` runs cargo-deny with the tree's `deny.toml` over a scratch workspace whose crate takes a crate under MIT OR GPL-3.0
- **THEN** cargo-deny passes

#### Scenario: A crate that only a feature or another platform takes

- **WHEN** `root:licenses-cases` runs cargo-deny with the tree's `deny.toml` over a scratch workspace whose crate takes a crate under LGPL-2.1 by a feature alone, and over one whose crate takes a crate under AGPL-3.0 for another platform alone
- **THEN** cargo-deny fails each, naming the license

### Requirement: deny.toml allows only licenses that leave sluice free

`deny.toml` SHALL list only permissive licenses, which leave sluice free to be MIT OR Apache-2.0. It SHALL allow MPL-2.0, a copyleft on its own files alone, only for each crate it names. It SHALL name each crate whose license it clarifies and the file it reads the license from.

#### Scenario: A crate under MPL-2.0 that deny.toml does not name

- **WHEN** `root:licenses-cases` runs cargo-deny with the tree's `deny.toml` over a scratch workspace whose crate takes a crate under MPL-2.0 that `deny.toml` does not name
- **THEN** cargo-deny fails, naming the crate and MPL-2.0
