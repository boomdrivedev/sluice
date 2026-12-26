#!/bin/sh
# The proof of sluice's store against the cloud, run locally: a landing
# reaches the cloud and a second host. It serves the cloud's local stage
# from a checkout of the cloud by the command that SLUICE_STORE_SERVE holds,
# runs the ignored test of tests/store/cloud.rs against it, and on exit,
# whether the test passed or not, ends the server by the command that
# SLUICE_STORE_STOP holds and removes its scratch folder.
#
#   SLUICE_STORE_CLOUD_TREE=<checkout> \
#     SLUICE_STORE_SERVE=<command> SLUICE_STORE_STOP=<command> \
#     moon run store:cloud
#
# Each command runs in the checkout, with SLUICE_STORE_PORT, a port free on
# this machine that the stage serves on, and SLUICE_STORE_SCRATCH, a folder
# the command may write in. The serve command returns once the stage
# answers, and the stage it serves keeps nothing of an earlier run. weir's
# packages/make-drives, of the revision that Cargo.lock pins, then makes the
# test's drive on it, by the checkout's own signer. The test gets the
# cloud's origin in SLUICE_STORE_ORIGIN and the drive in SLUICE_STORE_DRIVE.
#
# It runs by hand and not in `sluice exec`: the tools that serve a stage
# write outside of what a run of sluice's may write.
set -eu

say() {
  echo "cloud: $*" >&2
}

missing=
[ -n "${SLUICE_STORE_CLOUD_TREE:-}" ] || missing="$missing SLUICE_STORE_CLOUD_TREE"
[ -n "${SLUICE_STORE_SERVE:-}" ] || missing="$missing SLUICE_STORE_SERVE"
[ -n "${SLUICE_STORE_STOP:-}" ] || missing="$missing SLUICE_STORE_STOP"
if [ -n "$missing" ]; then
  say "${missing# } not set: the script takes a checkout of the cloud, and the commands that serve and stop the cloud's local stage"
  exit 2
fi
tree=$(cd "$SLUICE_STORE_CLOUD_TREE" && pwd -P)
root=$(cd "$(dirname "$0")/../.." && pwd -P)

# weir's checkout, as cargo holds it at the pinned revision.
resident=$(cd "$root" && cargo metadata --locked --format-version 1 | node -e '
const { packages } = JSON.parse(require("node:fs").readFileSync(0, "utf8"));
console.log(packages.find((found) => found.name === "weir-resident").manifest_path);
')
make_drives=$(dirname "$resident")/../../packages/make-drives/src/main.ts

# A port free on this machine, which the stage holds strictly.
port=$(node -e '
const server = require("node:net").createServer();
server.listen(0, "127.0.0.1", () => {
  console.log(server.address().port);
  server.close();
});
')

scratch=$(mktemp -d)
SLUICE_STORE_PORT=$port
SLUICE_STORE_SCRATCH=$scratch
export SLUICE_STORE_PORT SLUICE_STORE_SCRATCH

# Runs the command `$1` in the checkout. The task that runs this script sets
# moon's variables of sluice's workspace, which the checkout's own moon would
# read as its own.
in_tree() {
  (
    cd "$tree"
    for name in $(env | sed -n 's/^\(MOON_[A-Za-z0-9_]*\)=.*/\1/p'); do
      unset "$name"
    done
    sh -c "$1"
  )
}

stop() {
  in_tree "$SLUICE_STORE_STOP" || true
  rm -rf "$scratch"
}
trap stop EXIT
trap 'exit 130' INT TERM

origin=http://localhost:$port
say "serving the cloud of $tree at $origin"
in_tree "$SLUICE_STORE_SERVE"

drive=$(node "$make_drives" "$tree" "$origin" 1)

cd "$root"
SLUICE_STORE_ORIGIN=$origin SLUICE_STORE_DRIVE=$drive \
  cargo test -p sluice-store --test store cloud:: -- --ignored
