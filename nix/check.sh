#!/bin/sh
# The nix project's type check and test: the nix devenv.nix
# pins evaluates nix/tests, offline and read-only, against a dummy store
# whose store directory is none of the host's. So it computes every path
# and writes none, reads the flake's inputs where the devenv shell fetched
# them (SLUICE_FLAKE_INPUTS) as plain files, and needs neither the network
# nor the nix daemon, which the gate's sandbox denies. It reads the trees
# of Cargo.lock's git sources where the shell fetched them too
# (SLUICE_GIT_TREES), whose hashes the type check holds to the git crates'
# (nix/tests/git-crates.nix). Its configuration,
# caches and state are a scratch folder's, never the host's or the home's.
# The test also runs the activation's cases, nix/tests/activate.sh, and the
# agent's, nix/tests/agent.sh, by sh in scratch folders: the agent's line
# on nix-darwin, with the package and with none, evaluated into scratch
# files, runs at once with its program in place, waits at a first switch
# until the switch puts it in place, and waits with no package until its
# PATH finds sluice. Each failure is one line, nix: <case>: <what>.
# agentplot/boomdrive's nix/check.sh at 3f428cf, for sluice's inputs and
# store.
set -eu

case ${1:-} in
typecheck | test) check=$1 ;;
*)
  echo "usage: sh nix/check.sh typecheck|test" >&2
  exit 2
  ;;
esac

if [ -z "${SLUICE_FLAKE_INPUTS:-}" ]; then
  echo "nix: $check: SLUICE_FLAKE_INPUTS is not set: the devenv shell sets it" >&2
  exit 1
fi
if [ -z "${SLUICE_GIT_TREES:-}" ]; then
  echo "nix: $check: SLUICE_GIT_TREES is not set: the devenv shell sets it" >&2
  exit 1
fi

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
mkdir "$scratch/conf"
unset NIX_CONFIG NIX_PATH
# A version and a revision in the evaluation's environment: the eval is
# --impure, so a flake that read the builder's environment would give
# these and fail "The package names no version" (nix/tests/version.nix;
# `a-build-names-its-revision-and-takes-nothing-from-outside-its-tree`).
SLUICE_VERSION=98.76.54
SLUICE_REVISION=from-the-environment
export SLUICE_VERSION SLUICE_REVISION
NIX_CONF_DIR="$scratch/conf"
NIX_USER_CONF_FILES="$scratch/conf/nix.conf"
XDG_CACHE_HOME="$scratch/cache"
XDG_CONFIG_HOME="$scratch/config"
XDG_DATA_HOME="$scratch/data"
XDG_STATE_HOME="$scratch/state"
export NIX_CONF_DIR NIX_USER_CONF_FILES XDG_CACHE_HOME XDG_CONFIG_HOME \
  XDG_DATA_HOME XDG_STATE_HOME

# The attribute `$1` of nix/tests, as text.
evaluate() {
  nix eval --raw --offline --read-only --impure \
    --store 'dummy://?store=/sluice-check/store' \
    --extra-experimental-features nix-command \
    --file nix/tests "$1"
}

failures=$(evaluate "$check")
if [ "$check" = test ]; then
  activation=$(sh nix/tests/activate.sh)
  evaluate agentLine >"$scratch/agent-line"
  evaluate agentLineWithNoPackage >"$scratch/agent-line-with-no-package"
  agent=$(sh nix/tests/agent.sh "$scratch/agent-line" "$scratch/agent-line-with-no-package")
  failures=$(printf '%s\n%s\n%s\n' "$failures" "$activation" "$agent" | sed '/^$/d')
fi

if [ -n "$failures" ]; then
  printf '%s\n' "$failures"
  exit 1
fi
echo "nix: $check: every case holds"
