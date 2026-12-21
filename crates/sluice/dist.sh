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
# binaries build with `cargo build` and Apple's toolchain and SDK, the ones
# xcode-select names, and ask nothing of zig. A macOS binary cannot be
# static: it links only the system's own libraries, under /usr/lib and
# /System, so it runs on any Mac of its processor, with no Nix and no
# library of a package manager
# (`every-family-tool-has-a-command-line-for-each-system-and-a-site`).
# timber's crates/timber/dist.sh is a copy of this script, and checks its
# archives the same way.
#
# It refuses a host of another system, naming both, and packs nothing; and
# fails unless the binary it built names its revision and, on Linux, both
# binaries ask for no program interpreter, or, on macOS, both link no
# library outside /usr/lib and /System.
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

# The macOS build, linked by Apple's toolchain against Apple's SDK, the
# ones xcode-select names. A devenv shell names Nix's in their place: its
# cc is Nix's clang wrapper, whose NIX_LDFLAGS put Nix's libiconv on the
# link line before the SDK's, and its SDKROOT and DEVELOPER_DIR name Nix's
# SDK, which holds no libiconv of its own. So the build runs with Apple's
# cc, c++ and ar, and none of the shell's SDK, deployment target or Nix
# link flags.
apple_build() {
  (
    unset SDKROOT DEVELOPER_DIR MACOSX_DEPLOYMENT_TARGET NIX_LDFLAGS
    CC=/usr/bin/cc
    CXX=/usr/bin/c++
    AR=/usr/bin/ar
    CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER=/usr/bin/cc
    export CC CXX AR CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER
    cargo build --release --locked -p sluice --target "$target"
  )
}

case $system in
*-linux)
  zig_tools
  cargo zigbuild --release --locked -p sluice --target "$target"
  ;;
*) apple_build ;;
esac
built=$CARGO_TARGET_DIR/$target/release

line=$("$built/sluice" --version)
case $line in
"sluice revision "*) ;;
*) fail "the sluice it built says $line, where it names its revision" ;;
esac
for binary in sluice wt-submit; do
  case $system in
  *-linux)
    if readelf -l "$built/$binary" | grep -q 'INTERP'; then
      fail "$binary for $system asks for a program interpreter, where a Linux archive's binary is static"
    fi
    ;;
  *-darwin)
    # Each library the binary loads, as otool names it on the lines after
    # the binary's own, each outside /usr/lib and /System refused.
    said=$(otool -L "$built/$binary") || fail "otool could not read $binary for $system: $said"
    outside=$(printf '%s\n' "$said" | sed -n '2,$s/^[[:space:]]*\([^[:space:]]*\) (.*$/\1/p' |
      grep -v -e '^/usr/lib/' -e '^/System/') || true
    [ -z "$outside" ] ||
      fail "$binary for $system links $(printf '%s\n' "$outside" | tr '\n' ' ')where a macOS archive's binary links only the system's libraries, under /usr/lib and /System"
    ;;
  esac
done

mkdir -p crates/sluice/dist
tar -czf "crates/sluice/dist/sluice-$system.tar.gz" -C "$built" sluice wt-submit
echo "dist: crates/sluice/dist/sluice-$system.tar.gz holds sluice and wt-submit: $line"
