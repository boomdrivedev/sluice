#!/bin/sh
# The archive of sluice for <system>, the binary tier that main's gate runs
# for each landing on sluice's pool
# (`a-bolts-gate-runs-the-unit-and-seam-tiers-and-mains-gate-adds-the-binary-tier`):
# `sluice` and `wt-submit`, built by cargo for the system's target, --release
# --locked, in the target folder the task names, and packed into
# crates/sluice/dist/sluice-<system>.tar.gz, the task's one output, which
# timber's publish takes from the cache entry the pool pushed. The Linux
# binaries are static, against musl (rust-toolchain.toml lists the targets,
# and devenv.nix gives their C compiler). It refuses a host of another
# system, naming both, and packs nothing; and fails unless the binary it
# built names its revision, and on Linux unless both binaries are static.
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
cargo build --release --locked -p sluice --target "$target"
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
