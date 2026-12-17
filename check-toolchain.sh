#!/bin/sh
# Every Rust tool the gate runs is the build .prototools pins, on every
# host (`tools-at-their-pinned-versions`): rust-toolchain.toml names the
# same version, and rustc, cargo, clippy and rustfmt each report it; zig
# and cargo-zigbuild, which build the Linux archives, are the releases
# .prototools lists beside them. A tool found in another toolchain, a
# runner's rustup default say, fails here rather than holding the tree to
# another version's rules.
set -eu

fail() {
  echo "check-toolchain: $*" >&2
  exit 1
}

pin=$(sed -n 's/^rust *= *"\(.*\)"$/\1/p' .prototools)
[ -n "$pin" ] || fail ".prototools pins no rust"
channel=$(sed -n 's/^channel *= *"\(.*\)"$/\1/p' rust-toolchain.toml)
[ "$channel" = "$pin" ] || fail "rust-toolchain.toml names ${channel:-no channel}, .prototools pins $pin"

rustc=$(rustc -vV)
[ "$(printf '%s\n' "$rustc" | sed -n 's/^release: //p')" = "$pin" ] ||
  fail "rustc is not $pin: $(rustc --version)"
[ "$(cargo -vV | sed -n 's/^release: //p')" = "$pin" ] ||
  fail "cargo is not $pin: $(cargo --version)"

# clippy and rustfmt carry the commit of the rustc they ship with.
commit=$(printf '%s\n' "$rustc" | sed -n 's/^commit-hash: \(.\{9\}\).*/\1/p')
same() {
  case $2 in
  *"($commit"*) ;;
  *) fail "$1 is not $pin's: $2" ;;
  esac
}
same clippy "$(cargo clippy --version)"
same rustfmt "$(rustfmt --version)"
echo "rustc, cargo, clippy and rustfmt are $pin"

# The Linux archives are static, against musl (crates/sluice/dist.sh):
# rust-toolchain.toml lists both targets, so rustup installs them beside
# the toolchain on the host that builds an archive.
targets=$(sed -n 's/^targets *= *\[\(.*\)\]$/\1/p' rust-toolchain.toml)
for target in x86_64-unknown-linux-musl aarch64-unknown-linux-musl; do
  case $targets in
  *"\"$target\""*) ;;
  *) fail "rust-toolchain.toml lists no target $target, which a Linux archive is built for" ;;
  esac
done
echo "rust-toolchain.toml lists the Linux archives' musl targets"

# zig and cargo-zigbuild, which compile and link the Linux archives on a
# host and on a pool alike, are the releases .prototools lists
# (`the-linux-archives-build-with-zig-from-the-trees-pins@abbffdfad5ef`).
# The cargo-zigbuild asked is the one `cargo zigbuild` runs: cargo finds a
# subcommand in its home's bin before PATH, so a host's own there would
# stand in for the listed one.
listed() {
  sed -n "s/^$1 *= *\"\(.*\)\"\$/\1/p" .prototools
}
zig=$(listed zig)
[ -n "$zig" ] || fail ".prototools lists no zig"
said=$(zig version 2>&1) || fail "zig did not answer zig version: $said"
[ "$said" = "$zig" ] || fail "zig is $said, where .prototools lists $zig"
zigbuild=$(listed '"cargo:cargo-zigbuild"')
[ -n "$zigbuild" ] || fail ".prototools lists no cargo-zigbuild"
found=${CARGO_HOME:-$HOME/.cargo}/bin/cargo-zigbuild
[ -e "$found" ] || found=cargo-zigbuild
said=$("$found" --version 2>&1) || fail "$found did not answer --version: $said"
[ "$said" = "cargo-zigbuild $zigbuild" ] ||
  fail "cargo-zigbuild is ${said#cargo-zigbuild }, where .prototools lists $zigbuild: $found"
echo "zig is $zig and cargo-zigbuild is $zigbuild"

# cargo-nextest, which runs the crates' test tasks, is the version
# devenv.nix pins.
nextest=$(sed -n 's/^ *nextestVersion *= *"\(.*\)";$/\1/p' devenv.nix)
[ -n "$nextest" ] || fail "devenv.nix pins no cargo-nextest"
[ "$(cargo nextest --version | sed -n 's/^release: //p')" = "$nextest" ] ||
  fail "cargo-nextest is not $nextest: $(cargo nextest --version | head -n 1)"
echo "cargo-nextest is $nextest"

# cargo-deny, which root:licenses runs over the license of each crate that
# the workspace's build resolves, is the version devenv.nix pins.
deny=$(sed -n 's/^ *cargoDenyVersion *= *"\(.*\)";$/\1/p' devenv.nix)
[ -n "$deny" ] || fail "devenv.nix pins no cargo-deny"
[ "$(cargo deny --version)" = "cargo-deny $deny" ] ||
  fail "cargo-deny is not $deny: $(cargo deny --version)"
echo "cargo-deny is $deny"
