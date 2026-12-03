#!/bin/sh
# A stand-in for the line `sluice host` sends of a worktree a subscription
# follows, asked `worktree <folder>`: {"worktree": {...}} for the folder
# $1, read with the git the suite started with, $FAKE_GIT, never a `git`
# on PATH, which a test puts there to count what the plugin runs. `ahead`
# counts the head's commits not on each local branch, as the overview
# lists the test repositories' branches at their revisions.
g=${FAKE_GIT:-git}
f=$1
if c=$("$g" -C "$f" rev-parse --path-format=absolute --git-common-dir 2>/dev/null); then
  r=$(cd "$c" && pwd -P)
  t=$("$g" -C "$f" rev-parse --show-toplevel 2>/dev/null) && t=$(cd "$t" && pwd -P)
  b=$("$g" -C "$f" symbolic-ref -q --short HEAD 2>/dev/null)
  h=$("$g" -C "$f" rev-parse -q --verify HEAD 2>/dev/null)
  a=
  if [ -n "$h" ]; then
    a=$("$g" -C "$f" for-each-ref --format='%(refname:short) %(objectname)' refs/heads |
      while read -r n o; do printf '%s\t%s\n' "$n" "$("$g" -C "$f" rev-list --count "$o..HEAD")"; done)
  fi
  jq -n -c --arg f "$f" --arg r "$r" --arg t "$t" --arg b "$b" --arg h "$h" --arg a "$a" '
    def given: if . == "" then null else . end;
    {worktree: {folder: $f, repository: $r, top: ($t | given), branch: ($b | given), head: ($h | given),
      ahead: ([$a | splits("\n") | select(length > 0) | split("\t") | {(.[0]): (.[1] | tonumber)}] | add // {}),
      remotes: {}}}'
else
  jq -n -c --arg f "$f" '{worktree: {folder: $f, repository: null, top: null, branch: null, head: null, ahead: {}, remotes: {}}}'
fi
