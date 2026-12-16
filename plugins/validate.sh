#!/bin/sh
# `claude plugin validate --strict <dir>` by the pinned Claude Code
# (plugins/claude.sh), where the one warning taken is a plugin manifest
# that names no version: no file of the tree carries sluice's version
# (`no-file-of-a-tree-carries-a-version`), and Claude Code reads a
# plugin's version from its commit where its manifest names none. Any
# error, or any other warning, fails as --strict fails it. The plugins'
# `validate` tasks and the marketplace check run it.
#
# Usage: sh plugins/validate.sh <dir>
set -u
here=$(cd "$(dirname "$0")" && pwd)

status=0
out=$("$here/claude.sh" plugin validate --strict "$@" 2>&1) || status=$?
printf '%s\n' "$out"
[ "$status" -ne 0 ] || exit 0

if printf '%s\n' "$out" | grep -Eq 'Found [0-9]+ errors?'; then
  exit "$status"
fi
warnings=$(printf '%s\n' "$out" | sed -n 's/.*Found \([0-9][0-9]*\) warnings*:.*/\1/p' | head -n 1)
unversioned=$(printf '%s\n' "$out" | grep -c 'version: No version specified')
if [ -n "$warnings" ] && [ "$unversioned" -gt 0 ] && [ "$warnings" -eq "$unversioned" ]; then
  echo "validate: each warning is a manifest that names no version, as no file of the tree carries one"
  exit 0
fi
exit "$status"
