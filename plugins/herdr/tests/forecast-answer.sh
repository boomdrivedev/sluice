#!/bin/sh
# A stand-in for the forecast `sluice host` sends on a subscription asked
# `forecast <branch> <worktree>`: the line the watch prints, with the
# worktree's head, and the conflict the test left in check.json, or none.
# The head is read with the git the suite started with, $FAKE_GIT, as
# `sluice host` reads it, never a `git` on PATH, which a test puts there
# to count what the plugin runs. $1 the branch, $2 the worktree.
head=$("${FAKE_GIT:-git}" -C "$2" rev-parse HEAD 2>/dev/null)
check=$(cat "$FAKE/check.json" 2>/dev/null || echo '{"conflict":null}')
jq -c -n --arg b "$1" --arg f "$2" --arg h "$head" --argjson c "$check" \
  '{branch: $b, folder: $f, forecast: ({head: $h} + $c)}'
