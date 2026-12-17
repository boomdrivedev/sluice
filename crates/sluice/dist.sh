#!/bin/sh
# The archive of sluice for <system>, the binary tier that main's gate runs
# for each landing on sluice's pool
# (`a-bolts-gate-runs-the-unit-and-seam-tiers-and-mains-gate-adds-the-binary-tier`):
# `sluice` and `wt-submit`, built for the system's target, --release
# --locked, in the target folder the task names, and packed into
# crates/sluice/dist/sluice-<system>.tar.gz, the task's one output, which
# timber's publish takes from the cache entry the pool pushed.
#
# The Linux binaries are static, against musl, for the targets
# rust-toolchain.toml lists. `cargo zigbuild` builds them: zig compiles the
# C code of sluice's crates and links each binary, with the zig and
# cargo-zigbuild that .prototools lists, on a host and on a pool set up by
# proto alike (`the-linux-archives-build-with-zig-from-the-trees-pins`).
# Before it builds, it fails unless the zig and the cargo-zigbuild it would
# run are those releases (`tools-at-their-pinned-versions`), since a pool
# runs this task alone and no other check holds its tools there. The macOS
# binaries build with `cargo build` and Apple's toolchain, and ask nothing
# of zig. timber's crates/timber/dist.sh is a copy of this script, and
# builds and checks its archives the same way.
#
# It refuses a host of another system, naming both, and packs nothing; and
# fails unless the binary it built names its revision, and on Linux unless
# both binaries ask for no program interpreter.
#
# Usage: sh crates/sluice/dist.sh aarch64-darwin|x86_64-linux|aarch64-linux
set -eu

fail() {
  echo "dist: $*" >&2
  exit 1
}

system=${1:-}
case $system in
aarch64-darwin) target=aarch64-apple-darwin ;;
x86_64-linux) target=x86_64-unknown-linux-musl ;;
aarch64-linux) target=aarch64-unknown-linux-musl ;;
*)
  echo "usage: sh crates/sluice/dist.sh aarch64-darwin|x86_64-linux|aarch64-linux" >&2
  exit 2
  ;;
esac

# The host's system, as the archives name systems.
case "$(uname -s) $(uname -m)" in
"Darwin arm64") host=aarch64-darwin ;;
"Linux x86_64") host=x86_64-linux ;;
"Linux aarch64" | "Linux arm64") host=aarch64-linux ;;
*) host="$(uname -s) $(uname -m)" ;;
esac
[ "$host" = "$system" ] ||
  fail "the archive for $system is built on $system alone, and this host is $host; it packed nothing"

: "${CARGO_TARGET_DIR:?the task names its target folder}"

# The release .prototools lists for the tool named `$1`, as the file
# writes its name.
listed() {
  sed -n "s/^$1 *= *\"\(.*\)\"\$/\1/p" .prototools
}

# The zig and the cargo-zigbuild of a Linux archive, held to the releases
# .prototools lists. cargo-zigbuild runs zig by its own path. Where proto's
# shim stands for zig on PATH, as on a pool, the cc crate runs the compiler
# from a folder outside the tree, where the shim finds no .prototools to
# read the release from: `zig env`, run here, names the listed zig's own
# file, which cargo-zigbuild is given. It is given no Python, since it
# would take a Python ziglang package before any zig. The cargo-zigbuild
# asked is the one `cargo zigbuild` runs: cargo finds a subcommand in its
# home's bin before PATH, where a host's own may stand in for the listed
# one.
zig_tools() {
  zig_listed=$(listed zig)
  zigbuild_listed=$(listed '"cargo:cargo-zigbuild"')
  [ -n "$zig_listed" ] || fail ".prototools lists no zig; it packed nothing"
  [ -n "$zigbuild_listed" ] || fail ".prototools lists no cargo-zigbuild; it packed nothing"

  said=$(zig env 2>&1) || fail "zig did not answer zig env: $said"
  zig=$(printf '%s\n' "$said" | sed -n 's/^ *\.zig_exe = "\(.*\)",$/\1/p')
  [ -x "$zig" ] || fail "zig env names no zig_exe: $said"
  said=$("$zig" version 2>&1) || fail "$zig did not answer zig version: $said"
  [ "$said" = "$zig_listed" ] ||
    fail "zig is $said, where .prototools lists $zig_listed: $zig; it packed nothing"
  CARGO_ZIGBUILD_ZIG_PATH=$zig
  CARGO_ZIGBUILD_PYTHON_PATH=/dev/null/no-python
  export CARGO_ZIGBUILD_ZIG_PATH CARGO_ZIGBUILD_PYTHON_PATH

  zigbuild=${CARGO_HOME:-$HOME/.cargo}/bin/cargo-zigbuild
  [ -e "$zigbuild" ] || zigbuild=cargo-zigbuild
  said=$("$zigbuild" --version 2>&1) || fail "$zigbuild did not answer --version: $said"
  [ "$said" = "cargo-zigbuild $zigbuild_listed" ] ||
    fail "cargo-zigbuild is ${said#cargo-zigbuild }, where .prototools lists $zigbuild_listed: $zigbuild; it packed nothing"
}

case $system in
*-linux)
  zig_tools
  cargo zigbuild --release --locked -p sluice --target "$target"
  ;;
*) cargo build --release --locked -p sluice --target "$target" ;;
esac
built=$CARGO_TARGET_DIR/$target/release

line=$("$built/sluice" --version)
case $line in
"sluice revision "*) ;;
*) fail "the sluice it built says $line, where it names its revision" ;;
esac
case $system in
*-linux)
  for binary in sluice wt-submit; do
    if readelf -l "$built/$binary" | grep -q 'INTERP'; then
      fail "$binary for $system is linked dynamically, where a Linux archive's binaries are static"
    fi
  done
  ;;
esac

mkdir -p crates/sluice/dist
tar -czf "crates/sluice/dist/sluice-$system.tar.gz" -C "$built" sluice wt-submit
echo "dist: crates/sluice/dist/sluice-$system.tar.gz holds sluice and wt-submit: $line"
