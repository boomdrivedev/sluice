#!/bin/sh
# What the workflow holds of sluice's releases, read from
# .github/workflows/ci.yml's text: `conventional` checks the commits since
# the newest v* tag by version, never `git describe`'s; and no line of the
# workflow names SLUICE_VERSION or --impure, so no build is given its
# version. actionlint, under root:format, reads the workflow's keys,
# expressions and shell. Each failure is one line, release: <job>: <what>.
set -u
root=$(cd "$(dirname "$0")" && pwd)
cd "$root" || exit 1
workflow=.github/workflows/ci.yml
status=0

fail() {
  echo "release: $1: $2" >&2
  status=1
}

# The job $1's lines, from `  <job>:` to the next job at that indent, each
# shell line continued by `\` joined to the next, its leading space and a
# step's `- run: ` taken off.
job() {
  awk -v job="  $1:" '
    $0 == job { on = 1; next }
    on && /^  [a-z][a-z-]*:$/ { exit }
    on {
      line = $0
      sub(/^[ \t]+/, "", line)
      sub(/^- run: /, "", line)
      if (held != "") line = held " " line
      if (line ~ /\\$/) {
        sub(/[ \t]*\\$/, "", line)
        held = line
        next
      }
      held = ""
      print line
    }
  ' "$workflow"
}

# The number of the first of the lines $1 that is $2 exactly, or holds
# the fixed text $2 where $3 is `in`; empty where none is.
at() {
  if [ "${3:-}" = in ]; then
    printf '%s\n' "$1" | grep -nF -- "$2" | head -n 1 | cut -d : -f 1
  else
    printf '%s\n' "$1" | grep -nxF -- "$2" | head -n 1 | cut -d : -f 1
  fi
}

conventional=$(job conventional)
[ -n "$conventional" ] || fail conventional "the workflow has no such job"

# conventional: reckoned from the newest tag by version.
[ -n "$(at "$conventional" "git tag --list 'v*' --sort=-v:refname" in)" ] ||
  fail conventional "does not start at the first of git tag --list 'v*' --sort=-v:refname"
if printf '%s\n' "$conventional" | grep -qF 'git describe'; then
  fail conventional "runs git describe: the newest tag is off main's history"
fi

# The whole workflow: no build given its version.
grep -nF 'SLUICE_VERSION' "$workflow" | while IFS= read -r line; do
  echo "release: workflow: names SLUICE_VERSION, at line ${line%%:*}" >&2
done
grep -nF -- '--impure' "$workflow" | while IFS= read -r line; do
  echo "release: workflow: names --impure, at line ${line%%:*}" >&2
done
if grep -qF -e 'SLUICE_VERSION' -e '--impure' "$workflow"; then
  status=1
fi

[ "$status" -ne 0 ] || echo "release: conventional reads from the newest tag, and no build is given its version"
exit $status
