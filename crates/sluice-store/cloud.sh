#!/bin/sh
# The proof of sluice's store against the cloud, run locally (the change
# sluices-store-syncs-a-landing-live, design decision 8; spec "A landing
# reaches the cloud"). It serves the cloud's Worker in its local stage from
# the checkout of the cloud that SLUICE_STORE_CLOUD_TREE names, by the
# checkout's control-plane:preview task on a port free on this machine,
# runs the ignored test of tests/cloud.rs against it with the Worker's
# origin in SLUICE_STORE_ORIGIN, and on exit, whether the test passed or
# not, ends the preview by the stop script the preview wrote and removes
# its scratch folder.
#
#   SLUICE_STORE_CLOUD_TREE=<a checkout of the cloud's main> \
#     moon run store:cloud
#
# The checkout's own tools serve it: its moon, Node, pnpm and Alchemy, which
# its devenv shell gives, as its control-plane:preview task takes them.
# store:cloud runs this script.
set -eu

say() {
  echo "cloud: $*" >&2
}

if [ -z "${SLUICE_STORE_CLOUD_TREE:-}" ]; then
  say "SLUICE_STORE_CLOUD_TREE not set: the script takes a checkout of the cloud's main"
  exit 2
fi
tree=$(cd "$SLUICE_STORE_CLOUD_TREE" && pwd -P)
root=$(cd "$(dirname "$0")/../.." && pwd -P)

# A port free on this machine, which the preview serves on.
port=$(node -e '
const server = require("node:net").createServer();
server.listen(0, "127.0.0.1", () => {
  console.log(server.address().port);
  server.close();
});
')

scratch=$(mktemp -d)

# Runs the command `$1` in the checkout, as a sluice place runs a preview:
# its scratch folder, its port, and Alchemy's telemetry off. The task that
# runs this script sets moon's variables of sluice's workspace, which the
# checkout's own moon would read as its own.
in_tree() {
  (
    cd "$tree"
    for name in $(env | sed -n 's/^\(MOON_[A-Za-z0-9_]*\)=.*/\1/p'); do
      unset "$name"
    done
    SLUICE_TMP=$scratch SLUICE_PORT_CONTROL_PLANE=$port ALCHEMY_TELEMETRY_DISABLED=1 \
      sh -c "$1"
  )
}

stop() {
  if [ -f "$scratch/preview/stop" ]; then
    sh "$scratch/preview/stop" || true
  fi
  rm -rf "$scratch"
}
trap stop EXIT
trap 'exit 130' INT TERM

say "serving the cloud of $tree at http://localhost:$port"
in_tree 'devenv shell -- moon run control-plane:preview'

cd "$root"
SLUICE_STORE_ORIGIN=http://localhost:$port \
  cargo test -p sluice-store --test cloud -- --ignored
