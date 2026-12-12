#!/bin/sh
# The global git configuration of a shell test whose folder is $1, on
# standard output: the fence of each test's git (git-fence.gitconfig,
# `a-host-fetches-only-for-an-act-even-under-load@19964faff924`), then the
# folder, as given and resolved, rewritten to itself, so the test's git
# reaches the repositories in it and no other remote. A test writes it into
# its folder and names it to git, with no list of protocols in git's
# environment to stand in for the fence's, as the Rust tests' kit does
# (crates/sluice/tests/support/isolation.rs):
#
#   sh "$top/tests/git-fence.sh" "$scratch" >"$scratch/gitconfig"
#   export GIT_CONFIG_GLOBAL="$scratch/gitconfig" GIT_CONFIG_NOSYSTEM=1
#   unset GIT_ALLOW_PROTOCOL
set -eu
folder=${1:?usage: git-fence.sh <folder>}
cat "$(dirname "$0")/git-fence.gitconfig"
for at in "$folder" "$(cd "$folder" && pwd -P)"; do
  printf '[url "%s/"]\n\tinsteadOf = %s/\n' "$at" "$at"
  printf '[url "file://%s/"]\n\tinsteadOf = file://%s/\n' "$at" "$at"
done
