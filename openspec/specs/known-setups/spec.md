# known-setups Specification

## Purpose
The setups sluice knows, held by one crate that builds alone so another
tool takes it whole: each setup's release and the digest of each of its
archives, how a chain of setups is installed and entered, and the
version of a setup that a tree names.

## Requirements

### Requirement: The setup crate holds a release of each setup for each system

sluice's setup crate SHALL hold each setup sluice knows, `proto`, `nix`
and `devenv`: its name, the version of its release, and for Linux on
x86_64, Linux on arm64 and macOS on arm64 that release's archive and its
SHA-256 in 64 lowercase hexadecimal digits, with the command that enters
the setup where one does
(`a-pool-names-the-setup-of-its-machines@0f8ba9b0548e`, point 7).

#### Scenario: proto

- **WHEN** the crate is read for `proto`
- **THEN** it holds proto 0.64.2, its archives
  `proto_cli-x86_64-unknown-linux-gnu.tar.xz`,
  `proto_cli-aarch64-unknown-linux-gnu.tar.xz` and
  `proto_cli-aarch64-apple-darwin.tar.xz` of
  `https://github.com/moonrepo/proto/releases/download/v0.64.2/` with the
  SHA-256 `2148571ecd36f85fb76a671515dccd73d187cc628c487d987b27f645d964c8a2`,
  `9259e0b72944ab1780fcbe9149dc806865e85b857e83332d7e8442e0f5409aa1` and
  `5bbcae319320c61aecf4a3a2f448b30e86b239ba4bca256677262048846e1fab`, and
  no command enters it
  (`each_setup_holds_a_release_for_each_system` in
  `crates/sluice-setup/src/lib.rs`)

#### Scenario: nix

- **WHEN** the crate is read for `nix`
- **THEN** it holds Nix 2.36.0, its archives
  `nix-2.36.0-x86_64-linux.tar.xz`, `nix-2.36.0-aarch64-linux.tar.xz` and
  `nix-2.36.0-aarch64-darwin.tar.xz` of
  `https://releases.nixos.org/nix/nix-2.36.0/` with the SHA-256
  `c4d1aed088f62aa729823cffa3269e880de6ce6102fecb8909f2821eedb2f2eb`,
  `ee696971de946d311699f6dd639cccc8c6734aec9a061b8e205de0ce6515e5ae` and
  `0e1cadd91de1580f1c5c34d9004b65c6465f0eba055a33c203c305bf68c1e765`, and
  no command enters it
  (`each_setup_holds_a_release_for_each_system` in
  `crates/sluice-setup/src/lib.rs`)

#### Scenario: devenv

- **WHEN** the crate is read for `devenv`
- **THEN** it holds devenv 2.4.0, nixpkgs's build at revision
  `1e69be93f90631933f1b6cb823bc985c152d2575`, its archive for each
  system the store path that `https://cache.nixos.org` serves,
  `/nix/store/hjx1wsj7r5zgmzsj3fw9r5g4qafxhj45-devenv-2.4.0`,
  `/nix/store/ipsch3mipk0f177354gsnw59lrn40fhp-devenv-2.4.0` and
  `/nix/store/gh411anz5b210m9az4f1n1pkb98mli35-devenv-2.4.0`, with the
  SHA-256 of each path's NAR,
  `963bea01138724aad2fc8a44fd2ba53eac63fed439059d483b530dc5d70025d1`,
  `f89db292b6cd324d723197d012a31e159ee8677175d3de9a7c3e924fb299e0eb` and
  `0a5d9fdba4a4008da2428f083ab1351dbc9ba7799db4d16724b5b44d4636aa25`,
  and `devenv print-dev-env` enters it
  (`each_setup_holds_a_release_for_each_system` in
  `crates/sluice-setup/src/lib.rs`)

### Requirement: proto's release installs a Rust with rustc and cargo

The proto release that the setup crate holds SHALL be one whose Rust
plugin installs rustc and cargo where a tree's `rust-toolchain.toml`
lists only components, proto 0.64.2 or later, so a pool's machine that
proto alone sets up builds with cargo.

#### Scenario: The crate's proto

- **WHEN** the crate's release of `proto` is read
- **THEN** its version is 0.64.2 or later
  (`protos_release_installs_rust_with_rustc_and_cargo` in
  `crates/sluice-setup/src/lib.rs`)

### Requirement: The setup crate builds with no other sluice crate

The setup crate SHALL depend on no other crate of sluice's workspace, so
another tool takes it whole at a named revision of sluice and keeps no
list of setups of its own
(`a-rule-two-tools-apply-has-one-owner@9141538ac2c2`).

#### Scenario: The crate's dependencies

- **WHEN** the setup crate's manifest is read
- **THEN** none of its dependencies, development dependencies among
  them, is a crate of sluice's workspace
  (`the_setup_crate_takes_no_other_sluice_crate` in
  `crates/sluice-setup/src/lib.rs`)

### Requirement: A chain installs each setup once

For a chain of setups, sluice SHALL install each setup in order,
together with each setup its install needs that no earlier one gives,
and SHALL enter, never install, a setup that an earlier one gives.
`devenv` needs `nix`, and gives `nix` and `proto`, the proto of its
shell (`a-pool-names-the-setup-of-its-machines@0f8ba9b0548e`, point 2).

#### Scenario: devenv, then proto

- **WHEN** the chain is `["devenv", "proto"]`
- **THEN** `devenv` installs Nix 2.36.0 and then devenv 2.4.0, and
  `proto` is given by `devenv` and installs nothing
  (`a_chain_installs_each_setup_once` in
  `crates/sluice-setup/src/lib.rs`)

#### Scenario: nix, then devenv

- **WHEN** the chain is `["nix", "devenv"]`
- **THEN** `nix` installs Nix 2.36.0, and `devenv` installs devenv 2.4.0
  alone (`a_chain_installs_each_setup_once` in
  `crates/sluice-setup/src/lib.rs`)

#### Scenario: devenv, then nix

- **WHEN** the chain is `["devenv", "nix"]`
- **THEN** `devenv` installs Nix 2.36.0 and devenv 2.4.0, and `nix` is
  given by `devenv` (`a_chain_installs_each_setup_once` in
  `crates/sluice-setup/src/lib.rs`)

#### Scenario: proto alone

- **WHEN** the chain is `["proto"]`
- **THEN** `proto` installs proto 0.64.2
  (`a_chain_installs_each_setup_once` in
  `crates/sluice-setup/src/lib.rs`)

### Requirement: A setup is installed at the version its tree names only where the crate holds it

Where a tree names the version of a setup that a chain installs,
`proto = "…"` in `.prototools` for `proto`, sluice SHALL install that
version only where the setup crate holds its release, and SHALL refuse
any other version, naming the setup, the version, the file and the
version the crate holds. A tree that names none SHALL get the crate's
release. A setup that an earlier one gives SHALL read no version.

#### Scenario: The version the crate holds

- **WHEN** the chain is `["proto"]` and the tree's `.prototools` holds
  `proto = "0.64.2"`
- **THEN** `proto` installs proto 0.64.2
  (`the_trees_version_is_installed_only_where_the_crate_holds_it` in
  `crates/sluice-setup/src/lib.rs`)

#### Scenario: A version the crate does not hold

- **WHEN** the chain is `["proto"]` and the tree's `.prototools` holds
  `proto = "0.63.1"`, or `proto = "^0.64"`
- **THEN** the chain is refused, naming `proto`, that version,
  `.prototools` and 0.64.2
  (`the_trees_version_is_installed_only_where_the_crate_holds_it` in
  `crates/sluice-setup/src/lib.rs`)

#### Scenario: A tree that names no version

- **WHEN** the chain is `["proto"]` and the tree holds no `.prototools`,
  or one with no `proto` key
- **THEN** `proto` installs proto 0.64.2
  (`the_trees_version_is_installed_only_where_the_crate_holds_it` in
  `crates/sluice-setup/src/lib.rs`)

#### Scenario: A version of a setup that another gives

- **WHEN** the chain is `["devenv", "proto"]` and the tree's
  `.prototools` holds `proto = "0.63.1"`
- **THEN** the chain is not refused, and `proto` is given by `devenv`
  (`the_trees_version_is_installed_only_where_the_crate_holds_it` in
  `crates/sluice-setup/src/lib.rs`)

### Requirement: A chain is entered by one command, each setup inside the ones before it

sluice SHALL enter a chain of setups by one command that runs the
command entering each setup of the chain that has one, in the chain's
order, each with what the commands before it printed in effect, and
prints what each printed, in that order. A chain with one such command
SHALL be entered by that command, and one with none by no command. The
one command of several SHALL run in the bash that sources a run's
toolchain, by its path, named on the run's PATH only then (`equip`).

#### Scenario: devenv, then proto

- **WHEN** the chain is `["devenv", "proto"]` or `["proto", "devenv"]`
- **THEN** it is entered by `devenv print-dev-env`
  (`a_chain_is_entered_in_order_each_inside_the_ones_before` in
  `crates/sluice-setup/src/lib.rs`)

#### Scenario: No setup that enters by a command

- **WHEN** the chain is `["nix", "proto"]`
- **THEN** it is entered by no command
  (`a_chain_is_entered_in_order_each_inside_the_ones_before` in
  `crates/sluice-setup/src/lib.rs`)

#### Scenario: Two commands

- **WHEN** a chain's first command prints `export A=1`, and its second
  prints `export B=` followed by the value of `A` twice
- **THEN** the one command prints `export A=1` and then `export B=11`
  (`a_chain_is_entered_in_order_each_inside_the_ones_before` in
  `crates/sluice-setup/src/lib.rs`)

#### Scenario: Two commands run in the bash named

- **WHEN** a chain has two commands that enter it, and the bash named for
  the run is `/named/bin/bash`
- **THEN** the one command is `/named/bin/bash -c` and its script, and a
  run's PATH with no such bash refuses the one command in the words that
  name each `bash` there; a chain of one command or none names no bash
  (`a_chain_is_entered_in_order_each_inside_the_ones_before` in
  `crates/sluice-setup/src/lib.rs`)
