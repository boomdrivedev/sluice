# Design

## Context

See proposal.md, Why. Today, on Linux, `devenv.nix` sets
`CC_<musl target>`, `AR_<musl target>` and
`CARGO_TARGET_<MUSL TARGET>_LINKER` to nixpkgs' musl compiler, for the
host's own architecture alone. `dist.sh` runs `cargo build --release
--locked -p sluice --target <target>`, and checks the revision line and,
on Linux, that neither binary asks for a program interpreter.

Three crates of the archive compile C code, by the `cc` crate: `ring`,
`aws-lc-sys` and `libsqlite3-sys`. LiveStore's crates turn on
rusqlite's `session` feature, which turns on libsqlite3-sys's
`buildtime_bindgen`, so bindgen runs at each build and needs libclang
(`sluices-package-takes-bindgens-libclang-from-nixpkgs-on-linux-alone@7edf9966c4ff`).

cargo-zigbuild 0.24.1 sets each target's `CC_`, `AR_` and linker to
wrappers of `zig cc` that it writes in its cache folder, and appends zig's
include options for the target to `BINDGEN_EXTRA_CLANG_ARGS_<target>`,
so bindgen reads zig's musl headers with whatever libclang it loads.
`CARGO_ZIGBUILD_CACHE_DIR` moves its cache, and `ZIG_GLOBAL_CACHE_DIR`
and `ZIG_LOCAL_CACHE_DIR` move zig's.

timber carried the same decision on its main on 2026-12-17. Its
`crates/timber/dist.sh` is a copy of sluice's, taken at 024439c75.

## Goals / Non-Goals

**Goals:**

- A Linux archive builds the same way on a host and on a pool set up by
  proto alone: `cargo zigbuild`, with the zig and the cargo-zigbuild
  that `.prototools` lists.
- A crate whose C code zig cannot compile is found on deneb, before the
  pool, without building an archive there.

**Non-Goals:**

- The pool's run under proto, and the Rust a pool's proto installs
  (proposal, Out of scope).
- The macOS archive, which builds with Apple's toolchain as today.
- The flake's package, which builds against the Nix store and takes
  nixpkgs' bindgenHook on Linux already.

## Decisions

### D1. zig 0.17.1 and cargo-zigbuild 0.24.1, timber's releases

`.prototools` lists `zig = "0.17.1"` and `"cargo:cargo-zigbuild" =
"0.24.1"`, the releases timber's `.prototools` lists. Its comment says
they compile and link the Linux archives on a host and on a pool alike,
and cites the decision. proto's own Zig plugin checks the release
against ziglang.org's index. proto's cargo backend installs
cargo-zigbuild with `cargo install` from crates.io. Both are built into
proto 0.63.1, so a pool's `proto install` takes them from a tree it has
not been told to trust.

The musl targets stay `rust-toolchain.toml`'s. proto's Rust plugin adds
no target, and rustup adds each target the file lists at the first
cargo in the tree. Its comment says so.

Paths not taken:

- Newer releases for sluice alone. The family's archives would link
  with two zigs, against the decision's one compiler.
- zig from nixpkgs in `devenv.nix`. A pool gets no Nix, so a host and
  a pool would take zig from two places.

### D2. `dist.sh` builds Linux with `cargo zigbuild`, and checks both releases first

For `x86_64-linux` and `aarch64-linux`, `dist.sh` runs `cargo zigbuild
--release --locked -p sluice --target <musl target>`. Before it, it
reads the two releases from `.prototools` and fails, naming both
releases and building nothing, unless `zig version` answers the zig
release and the cargo-zigbuild that `cargo zigbuild` would run answers
the cargo-zigbuild release. cargo runs a subcommand from
`${CARGO_HOME:-$HOME/.cargo}/bin` before `PATH`, so the script asks
that one where it exists, and the one on `PATH` otherwise.

The zig it asks is the listed zig's own file, which `zig env`, run in
the tree, names as `zig_exe`. `dist.sh` holds that file to the release
and gives it to cargo-zigbuild as `CARGO_ZIGBUILD_ZIG_PATH`, with
`CARGO_ZIGBUILD_PYTHON_PATH` naming no Python, since cargo-zigbuild
would take a Python `ziglang` package before any zig. On a pool, proto's
shim stands for zig on `PATH`, and the cc crate runs the compiler from a
folder outside the tree, where the shim finds no `.prototools` and
answers no release. timber met it on a machine set up as its pool on
2026-12-17, and its `dist.sh` does the same (D3).

The check is in `dist.sh` itself because a pool runs only the archive's
task. `root:toolchain` never runs there, so nothing else would hold the
pool's tools to the tree's releases (`tools-at-their-pinned-versions@274efe1244ff`).

For `aarch64-darwin`, `dist.sh` runs `cargo build`, as today, and asks
nothing of zig. The decision binds the Linux archives alone.

The refusal of another system, the revision line and the check that each
Linux binary asks for no program interpreter stay as they are. The
opening comment says how each archive builds and cites the decision.

Paths not taken:

- zig by the name `zig` on `PATH`, as cargo-zigbuild finds it by
  default. On a pool that is proto's shim, which answers no release
  outside the tree.
- zig for the macOS archive too. The decision binds the Linux archives
  alone, and the macOS archive links with the runner's own Apple
  toolchain, which no pool or host lacks.
- A linker in `.cargo/config.toml`. `zig cc` needs cargo-zigbuild's
  wrappers, which pass the target and drop arguments zig refuses.

### D3. One `dist.sh` across sluice and timber

timber's `dist.sh` is a copy of sluice's. This change makes sluice's
build as timber's does: the same command, and the same check of the two
releases in the same order. sluice's remains the source the copy names. Where timber's copy differs only in its
crate's name and systems, no reconciling is owed.

### D4. The shell gives no musl compiler, and gives bindgen nixpkgs' libclang on Linux

`devenv.nix` drops `muslTarget`, `muslUnderscored`, `muslCc` and the
module that set the three variables on Linux. Its comment on
`packages` says the shell gives zig and cargo-zigbuild through proto,
as it gives moon and Rust, and no C compiler for the archives.

On Linux, `packages` takes `pkgs.rustPlatform.bindgenHook`, which sets
`LIBCLANG_PATH` and `BINDGEN_EXTRA_CLANG_ARGS` from nixpkgs' clang, as
`flake.nix` does for the package on Linux. On macOS the shell takes
nothing for bindgen, which keeps finding Xcode's libclang, as today.

Paths not taken:

- The hook on each system, as timber's shell and flume's do. It would
  change deneb's every build of sluice. The package's decision keeps
  macOS as it is, and records that sluice and flume take bindgen's
  libclang two ways. This change leaves that difference where it is.
- No hook on Linux. bindgen in the shell would find the host's
  libclang, which the shell's loader cannot load (the package
  decision's last consequence).

### D5. On the pool, bindgen takes the runner's libclang

A pool set up by proto alone has no Nix, and proto lists no libclang,
so bindgen loads the libclang of the runner's image. This departs from
`tools-at-their-pinned-versions@274efe1244ff` for that one library,
because no tool the pool may install gives a libclang at a release the
tree names
(`nix-is-installed-on-a-github-hosted-runner-only-to-build-nix-packages@0d6f717edaec`).
Its reach is small: bindgen parses `sqlite3.h` with zig's musl headers,
which cargo-zigbuild passes, and the runner's libclang reaches the
binary only through the declarations it reads there.

### D6. Find what zig cannot compile on deneb, linking nothing

deneb builds no archive. Before `dist.sh` changes, the change compiles
the three crates that compile C code, for each musl target, with zig:

```sh
sluice exec bolt/sluice-builds-its-linux-archives-with-zig -- sh -c \
  'ZIG_GLOBAL_CACHE_DIR="$PWD/target/zig/global" ZIG_LOCAL_CACHE_DIR="$PWD/target/zig/local" CARGO_ZIGBUILD_CACHE_DIR="$PWD/target/zig/cargo-zigbuild" CARGO_TARGET_DIR="$PWD/target/zig/build" cargo zigbuild --locked -p ring -p aws-lc-sys -p libsqlite3-sys --target aarch64-unknown-linux-musl'
```

and again with `--target x86_64-unknown-linux-musl`. cargo builds a
dependency named by `-p` with the features the workspace's build gives
it, so `libsqlite3-sys` builds with `bundled`, `session` and
`buildtime_bindgen`, as in the archive. The run builds three libraries
and links no binary. The caches are under the place's `target/`, since
a sandboxed run writes only its place, its scratch and the host's
declared caches
(`a-sandboxed-run-writes-only-where-its-profile-allows@4735b5caf8bd`).

Where zig cannot compile a crate's C code, the change stops short with
`flume needs`, naming the crate, the target and the error. It patches no
crate and tries no other compiler: the next way needs the person.

Paths not taken:

- A whole cross build of `sluice` on deneb. It takes an archive's worth
  of deneb's processor, which the user keeps free of archives.
- Waiting for the pool. The pool builds the archives only at main's
  gate, after the bolt lands, too late for this change to stop short.

### D7. A test of `dist.sh` with stand-ins

`crates/sluice/tests/dist.rs` copies `dist.sh` into a scratch tree with
a `.prototools` of its own, and runs it with stand-ins first on `PATH`
for `uname`, `zig`, `cargo`, `cargo-zigbuild` and `readelf`, and with
`CARGO_HOME` and `CARGO_TARGET_DIR` in the scratch tree, through the
kit's children. The stand-in zig answers `zig env` with its own file and
`zig version` with its release. The stand-in cargo records its arguments
and the zig cargo-zigbuild is given, and writes the two binaries the
script packs; the stand-in sluice prints a revision line. The tests run
no git, and reach no network.

Each test is one of the spec's scenarios: the cargo command of each
system, a zig other than the one listed, and a cargo-zigbuild in cargo's
home other than the one listed.

### D8. The proof is main's gate, on the pool

Main's gate requires `cli:dist-x86_64-linux` on `linux-x64` and
`cli:dist-aarch64-linux` on `linux-arm64`, which only the pool's
`ubuntu-24.04` and `ubuntu-24.04-arm` runners take. The bolt lands on
main only when each passes there, the static check among them. No task
of this change runs on the pool. The proof waits on the pool's run under
proto and on the Rust a pool's proto installs (proposal, Out of scope).

## Risks / Trade-offs

- [zig cannot compile `aws-lc-sys`'s or `ring`'s assembly for a target]
  → D6 finds it on deneb, and the change stops short naming it.
- [deneb's cross compile differs from the pool's: bindgen loads Xcode's
  libclang there, and the build is not `--release`] → D6 is an early
  signal, and main's gate on the pool is the proof (D8).
- [an image of the pool's runners has no libclang that bindgen can
  load] → main's gate fails naming bindgen and the runner; a libclang
  for the pool needs a source the person chooses.
- [nixpkgs' bindgen options on a Linux host meet zig's musl options]
  → cargo-zigbuild appends zig's after the hook's, so zig's headers come
  first, and `sqlite3.h` includes `stdarg.h` alone. No Linux host checks
  it in this change.
- [proto counts zig among its unstable tools] → the release is fixed in
  `.prototools`, and `dist.sh` and `root:toolchain` each check it.
- [each pool machine builds cargo-zigbuild from its crate, about a
  minute] → accepted; each place's readiness on deneb builds it once,
  into the proto home every worktree shares.

## Migration Plan

Landing it is the migration. The next shell, or the next readiness of a
place, runs `proto install`, which installs zig and cargo-zigbuild. A
revert restores the musl compiler of `devenv.nix` and `cargo build`.
