## MODIFIED Requirements

### Requirement: Each archive is built on its own system

`cli:dist-<system>` SHALL build `sluice` and `wt-submit`, `--release
--locked`, for its system's target, with `cargo build` on macOS and
with `cargo zigbuild` on Linux, and pack them into
`sluice-<system>.tar.gz` as its moon output. The Linux binaries SHALL be
static, built against musl. Each task SHALL refuse to run on another
system, naming both. Each SHALL fail unless the binary it packed prints
its revision line.

#### Scenario: Another system

- **WHEN** `moon run cli:dist-x86_64-linux` runs on an Apple-silicon Mac
- **THEN** it exits non-zero, naming `x86_64-linux` and the host's
  system, and packs nothing

#### Scenario: A Linux archive

- **WHEN** `cli:dist-x86_64-linux` runs on an `x86_64` Linux runner that
  proto alone set up from `.prototools`
- **THEN** `sluice-x86_64-linux.tar.gz` holds `sluice` and `wt-submit`,
  each linked statically, and `sluice --version` prints its revision
  line

#### Scenario: An arm64 Linux archive

- **WHEN** `cli:dist-aarch64-linux` runs on an arm64 Linux runner that
  proto alone set up from `.prototools`
- **THEN** `sluice-aarch64-linux.tar.gz` holds `sluice` and `wt-submit`,
  each linked statically, and `sluice --version` prints its revision
  line

#### Scenario: The cargo command of each system

- **WHEN** `dist.sh` runs for `aarch64-linux` on an arm64 Linux host, and
  for `aarch64-darwin` on an Apple-silicon Mac
- **THEN** the first runs `cargo zigbuild --release --locked -p sluice
  --target aarch64-unknown-linux-musl`, giving cargo-zigbuild the zig
  that `zig env` names, and the second runs `cargo build --release
  --locked -p sluice --target aarch64-apple-darwin`, which asks nothing
  of zig, and each packs `sluice` and `wt-submit`

## ADDED Requirements

### Requirement: The Linux archives link with the zig that .prototools lists

`cli:dist-x86_64-linux` and `cli:dist-aarch64-linux` SHALL compile the
C code of sluice's crates and link each binary with the zig and the
cargo-zigbuild releases that `.prototools` lists, on a host and on a
pool set up by proto alike. Each SHALL fail, naming both releases and
building nothing, where the zig or the cargo-zigbuild it would run is
another release
(`the-linux-archives-build-with-zig-from-the-trees-pins@abbffdfad5ef`).

#### Scenario: A zig other than the one listed

- **WHEN** `.prototools` lists `zig = "0.17.1"`, and the zig that
  `dist.sh` would run for `x86_64-linux` answers `0.16.0`
- **THEN** it exits non-zero, naming `0.17.1` and `0.16.0`, runs no
  cargo, and packs nothing

#### Scenario: A cargo-zigbuild in cargo's home other than the one listed

- **WHEN** `PATH` holds the cargo-zigbuild release that `.prototools`
  lists, and cargo's home holds another release, which `cargo zigbuild`
  would run first
- **THEN** `dist.sh` exits non-zero, naming both releases, runs no
  cargo, and packs nothing

#### Scenario: The tools of a host that runs the gate

- **WHEN** `moon run root:toolchain` runs in the devenv shell
- **THEN** it says zig and cargo-zigbuild are the releases
  `.prototools` lists, and fails naming the tool where either is
  another release

### Requirement: The devenv shell gives no musl C compiler

The devenv shell SHALL give no C compiler, archiver or linker for a musl
target, so a host links a Linux archive with zig as a pool does. On
Linux, the shell SHALL give bindgen nixpkgs' libclang, as sluice's
package does
(`sluices-package-takes-bindgens-libclang-from-nixpkgs-on-linux-alone@7edf9966c4ff`),
and on macOS nothing for bindgen. On a pool set up by proto alone,
bindgen SHALL take the runner's libclang.

#### Scenario: A Linux host's shell

- **WHEN** the devenv shell is entered on an `x86_64` Linux host
- **THEN** it sets no `CC_x86_64_unknown_linux_musl`,
  `AR_x86_64_unknown_linux_musl` or
  `CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER`, and `LIBCLANG_PATH`
  names a libclang in the Nix store

#### Scenario: An Apple-silicon Mac's shell

- **WHEN** the devenv shell is entered on an Apple-silicon Mac
- **THEN** it sets no musl compiler, archiver or linker variable and no
  `LIBCLANG_PATH`

#### Scenario: A pool's machine

- **WHEN** `cli:dist-aarch64-linux` runs on an `ubuntu-24.04-arm` runner
  that proto alone set up
- **THEN** bindgen loads the runner's libclang, and the archive builds
