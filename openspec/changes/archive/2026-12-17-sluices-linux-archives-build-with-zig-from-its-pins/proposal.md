# Proposal

## Why

The person accepted
`the-linux-archives-build-with-zig-from-the-trees-pins@abbffdfad5ef`:
each family tool's Linux archives build with zig and cargo-zigbuild, at
the releases `.prototools` lists, so a host and a pool set up by proto
link them with the same compiler. sluice's do not yet.
`crates/sluice/dist.sh` builds with plain `cargo build`, and on Linux
cargo takes the musl C compiler and linker that `devenv.nix` sets. A
pool's machine is set up by proto alone, with no Nix and no devenv
(`a-pool-names-the-setup-of-its-machines@0f8ba9b0548e`,
`nix-is-installed-on-a-github-hosted-runner-only-to-build-nix-packages@0d6f717edaec`),
so it has no such compiler, and neither Linux archive can build there.
timber met this first: its pool runs of 2026-12-17 failed both Linux
archives 112 ms into its `dist.sh`, a copy of sluice's, and timber's
main now builds them with zig.

## What Changes

- `.prototools` lists zig 0.17.1 and cargo-zigbuild 0.24.1 beside moon
  and Rust, the releases timber's `.prototools` lists, so every family
  archive links with one zig. zig comes by proto's own Zig plugin and
  cargo-zigbuild by proto's cargo backend, both built into proto.
- `dist.sh` builds each Linux archive with `cargo zigbuild --release
  --locked -p sluice --target <musl target>`, on a host and on a pool
  alike. Before it builds, it fails unless the zig and the
  cargo-zigbuild it would run are the releases `.prototools` lists,
  naming both. It keeps its refusal of another system, its check of the
  revision line, and its check that each Linux binary is static. The
  macOS archive builds with `cargo build`, as it does today.
- `devenv.nix` gives no musl C compiler: the `CC_`, `AR_` and linker
  variables it sets on Linux go. Its shell gives zig and cargo-zigbuild
  through proto, as it gives moon and Rust.
- On a Linux host, the shell gives bindgen nixpkgs' libclang, as
  sluice's package does on Linux. On a pool set up by proto, bindgen
  takes the runner's libclang. macOS is unchanged.
- `check-toolchain.sh` (`root:toolchain`) holds zig and cargo-zigbuild
  to the releases `.prototools` lists, on each host that runs it.
- A test of `dist.sh` runs it with stand-ins for the tools it calls, so
  the gate holds which cargo command each archive runs and the refusal
  of another zig.

The proof is main's gate: each Linux archive builds on the pool's
`linux-x64` and `linux-arm64` runners, set up by proto, and passes
`dist.sh`'s static check. Where zig cannot compile a crate's C code,
this change stops short, naming the crate, the target and the error,
since the next way needs the person.

Out of scope, and what each waits on:

- **The pool set up by proto.** sluice's own pool still installs Nix in
  its workflow, and this tree's policy reads no `[pools.<name>] setup`.
  The pool's run under proto is `bolt/sluice-runs-a-pool-by-its-own-action`'s,
  with sluice's own pool workflow moved to sluice's action, as timber's
  was on 2026-12-17. The proof at main's gate waits on it.
- **The Rust that a pool's proto installs.** timber found on deneb that
  `proto install` in a fresh proto home, in a tree with this
  `rust-toolchain.toml`, left Rust 1.99.1 with no `rustc` or `cargo`.
  A pool's equipping is sluice's, so its fix is a unit of sluice's own.
  The proof at main's gate waits on it too.
- **The other tools' Linux archives** (boom, flume, headwater, millpond,
  rollway, weir): each takes the decision in a unit of its own.
- **A Linux archive built on deneb.** deneb builds no archive. This
  change compiles the C code of sluice's crates with zig on deneb, to
  find a crate zig cannot compile before the pool does, and links no
  Linux binary.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `releases`: each Linux archive builds with `cargo zigbuild`, and
  compiles and links with the zig and cargo-zigbuild that `.prototools`
  lists, on a host and on a pool alike; the devenv shell gives no musl C
  compiler, and gives bindgen its libclang on Linux.

## Impact

- `.prototools`; `rust-toolchain.toml` (its comment alone).
- `crates/sluice/dist.sh`, and a new test of it,
  `crates/sluice/tests/dist.rs`, which `cli:test` runs.
- `devenv.nix`.
- `check-toolchain.sh`, and the comment of `root:toolchain` in
  `moon.yml`.
- `openspec/specs/releases/spec.md`, through this change's delta.
- Each place's readiness and each pool machine installs zig and
  cargo-zigbuild once, through `proto install`; cargo-zigbuild is built
  from its crate.
- It proposes no claim. It carries
  `the-linux-archives-build-with-zig-from-the-trees-pins@abbffdfad5ef`,
  which is accepted, and its design (D5) says where, on a pool, it
  departs from `tools-at-their-pinned-versions@274efe1244ff`: bindgen
  loads the runner's libclang there.
