#!/bin/sh
# The cases of root:licenses' read of each dependency's license, which
# root:licenses-cases runs: each runs cargo-deny, by the tree's deny.toml,
# over a scratch workspace of its own, a crate `app` under MIT OR
# Apache-2.0 that takes a path crate `dep` under the license its case
# gives, as its case takes it, and reads its exit and its words
# (`a-tools-dependencies-leave-its-license-free`). It needs no network:
# the scratch workspace takes no crate from a registry. It prints each
# failure as one line, licenses-cases: <case>: <what>, exits non-zero
# where any case fails, and says every case holds otherwise. Flume's
# check-licenses-cases.sh is the pattern this one copies, with a case for
# deny.toml's exception, which allows MPL-2.0 for a crate it names alone.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
scratch=$(mktemp -d "${SLUICE_TMP:-${TMPDIR:-/tmp}}/sluice-licenses.XXXXXX")
trap 'rm -rf "$scratch"' EXIT
cases=0
failed=0

# A scratch workspace whose crate `app` takes `dep`, whose manifest's
# license line is `$1` (none where it is empty), by the lines `$2` of
# app's manifest; cargo-deny's exit and its words over it.
try() {
  cases=$((cases + 1))
  dir=$scratch/$cases
  mkdir -p "$dir/app/src" "$dir/dep/src"
  for file in rust-toolchain.toml .prototools; do
    [ ! -f "$here/$file" ] || cp "$here/$file" "$dir/$file"
  done
  printf '[workspace]\nmembers = ["app"]\nresolver = "2"\n' >"$dir/Cargo.toml"
  printf '[package]\nname = "app"\nversion = "0.1.0"\nedition = "2021"\nlicense = "MIT OR Apache-2.0"\n\n%s\n' "$2" >"$dir/app/Cargo.toml"
  : >"$dir/app/src/lib.rs"
  printf '[package]\nname = "dep"\nversion = "0.1.0"\nedition = "2021"\n%s\n' "$1" >"$dir/dep/Cargo.toml"
  : >"$dir/dep/src/lib.rs"
  status=0
  out=$(cargo deny --offline --color never --workspace \
    --manifest-path "$dir/Cargo.toml" --config "$here/deny.toml" \
    check licenses 2>&1 </dev/null) || status=$?
}

# A failure of the case `$1`, saying `$2`, where the test after them fails.
expect() {
  named=$1
  what=$2
  shift 2
  if ! "$@"; then
    echo "licenses-cases: $named: $what"
    printf '%s\n' "$out" | sed 's/^/  /'
    failed=1
  fi
}

# `$1` holds `$2`.
says() {
  case $1 in *"$2"*) ;; *) return 1 ;; esac
}

taken='[dependencies]
dep = { path = "../dep" }'

try 'license = "MIT"' "$taken"
expect "a crate under MIT" "cargo-deny refused it" [ "$status" -eq 0 ]

try 'license = "MIT OR GPL-3.0-only"' "$taken"
expect "a crate under MIT OR GPL-3.0" "cargo-deny refused it" [ "$status" -eq 0 ]

try 'license = "GPL-3.0-only"' "$taken"
expect "a crate under GPL-3.0" "cargo-deny passed it" [ "$status" -ne 0 ]
expect "a crate under GPL-3.0" "cargo-deny named neither the crate nor its license" \
  says "$out" "dep v0.1.0"
expect "a crate under GPL-3.0" "cargo-deny did not name GPL-3.0-only" \
  says "$out" "GPL-3.0-only"

try '' "$taken"
expect "a crate with no license" "cargo-deny passed it" [ "$status" -ne 0 ]
expect "a crate with no license" "cargo-deny did not name the crate" \
  says "$out" "dep = 0.1.0"

try 'license = "MPL-2.0"' "$taken"
expect "a crate under MPL-2.0 that deny.toml does not name" "cargo-deny passed it" \
  [ "$status" -ne 0 ]
expect "a crate under MPL-2.0 that deny.toml does not name" \
  "cargo-deny named neither the crate nor MPL-2.0" says "$out" "dep v0.1.0"
expect "a crate under MPL-2.0 that deny.toml does not name" \
  "cargo-deny did not name MPL-2.0" says "$out" "MPL-2.0"

try 'license = "LGPL-2.1-only"' '[dependencies]
dep = { path = "../dep", optional = true }

[features]
extra = ["dep"]'
expect "a crate that only a feature takes" "cargo-deny passed it" [ "$status" -ne 0 ]
expect "a crate that only a feature takes" "cargo-deny did not name LGPL-2.1-only" \
  says "$out" "LGPL-2.1-only"

try 'license = "AGPL-3.0-only"' "[target.'cfg(target_os = \"none\")'.dependencies]
dep = { path = \"../dep\" }"
expect "a crate that only another platform takes" "cargo-deny passed it" [ "$status" -ne 0 ]
expect "a crate that only another platform takes" "cargo-deny did not name AGPL-3.0-only" \
  says "$out" "AGPL-3.0-only"

[ "$failed" -eq 0 ] || exit 1
echo "licenses-cases: every case holds ($cases cases)"
