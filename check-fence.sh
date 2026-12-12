#!/bin/sh
# The fence of sluice's calls to a remote
# (`a-host-fetches-only-for-an-act-even-under-load@19964faff924`): only the
# files that .config/ast-grep/rules/git-remote-calls.yml lists run git's
# `fetch`, `ls-remote`, `pull` or `remote update`, and any other file that
# runs one fails the scan, naming the file and the line.
#
# Each rule is proven first by its cases (.config/ast-grep/tests/): each
# rule has its cases, and each case names a rule, since ast-grep passes a
# case that names no rule and a rule with none. Then ast-grep reads the
# tree as git holds it: hidden files among it, what .gitignore names left
# out, and the rules' own cases, which hold calls on purpose, left out.
set -u
root=$(cd "$(dirname "$0")" && pwd)
cd "$root" || exit 1
config=.config/sgconfig.yml

out=$(ast-grep test --config "$config" --skip-snapshot-tests --color never 2>&1)
tested=$?
printf '%s\n' "$out"
[ "$tested" -eq 0 ] || exit 1
rules=$(sed -n 's/^id: //p' .config/ast-grep/rules/*.yml | sort)
proven=$(printf '%s\n' "$out" | sed -n 's/^PASS \([^ ]*\) .*/\1/p' | sort)
if [ "$rules" != "$proven" ] || printf '%s\n' "$out" | grep -q '^Configuration not found'; then
  echo "fence: each rule has its cases and each case names a rule; the rules, then the rules with cases that pass:" >&2
  printf '%s\n--\n%s\n' "$rules" "$proven" >&2
  exit 1
fi

exec ast-grep scan --config "$config" --no-ignore hidden --globs '!.config/ast-grep/**' --color never
