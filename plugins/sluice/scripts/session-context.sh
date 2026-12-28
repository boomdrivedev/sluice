#!/usr/bin/env bash
# SessionStart: in a repository whose policy protects branches, tell the
# session which, and how work lands on them; say so when sluice is missing
# or too old for this plugin. Silent everywhere else.
#
# bash 3.2. It starts `jq` to read its input, `sluice protect --list --json`
# once for the patterns, which sluice's host process reads, and `jq` to
# print the note; it finds the worktree and builds the note's list with the
# shell's own tests, loops and expansions.

set -u
command -v jq >/dev/null 2>&1 || exit 0

input=
IFS= read -r -d '' input || true
dir=$(printf '%s' "$input" | jq -r '.cwd // empty' 2>/dev/null)
[ -n "$dir" ] || dir=$PWD

# A worktree: a `.git` in the folder or a folder above it.
top=${dir%/}
until [ -e "${top:-/}/.git" ]; do
  case $top in
  */*) top=${top%/*} ;;
  *) exit 0 ;;
  esac
done

say() { # note
  jq -n --arg c "$1" '{hookSpecificOutput: {hookEventName: "SessionStart", additionalContext: $c}}'
  exit 0
}

if ! command -v sluice >/dev/null 2>&1; then
  [ -f "$top/.config/sluice.toml" ] || exit 0
  say "This repository lands work through sluice, a merge queue, but sluice itself is not installed on this host: the setting-up-sluice skill installs it, asking first."
fi

cd "$dir" 2>/dev/null || exit 0
doc=$(sluice protect --list --json 2>/dev/null)
code=$?
case $doc in
*'"protected":['*) ;;
*)
  # A sluice that refuses `--list` is older than this plugin.
  if [ "$code" -eq 64 ] || [ "$code" -eq 2 ]; then
    # shellcheck disable=SC2016 # backticks are the text
    say 'This repository may land work through sluice, a merge queue, but the installed sluice is older than this plugin, which needs `sluice protect --list`: the setting-up-sluice skill upgrades it.'
  fi
  # A read starts no sluice host (`a-read-of-sluice-changes-nothing`): with
  # none running, the patterns cannot be read, and the session is still told
  # how work lands.
  case $doc in
  *'no sluice host runs'*)
    if [ "$code" -eq 3 ] && [ -f "$top/.config/sluice.toml" ]; then
      # shellcheck disable=SC2016 # backticks are the text
      say 'This repository lands work through sluice, a merge queue, but no sluice host runs on this host to read which branches it protects. Never merge or push onto a branch that sluice lands on: commit your work and land it with `sluice submit <branch> --no-wait --json` from your worktree, which starts sluice host. The using-sluice skill has the details.'
    fi
    ;;
  esac
  exit 0
  ;;
esac

# The patterns, as the document lists them: `"feature/*","main"`.
rest=${doc#*\"protected\":[}
rest=${rest%%]*}
list=
first=
any=
while [ -n "$rest" ]; do
  item=${rest%%,*}
  if [ "$item" = "$rest" ]; then rest=; else rest=${rest#*,}; fi
  item=${item#\"}
  item=${item%\"}
  [ -n "$item" ] || continue
  list="${list:+$list, }\`$item\`"
  [ -n "$any" ] || any=$item
  # The example names a branch, not a pattern, where the policy has one.
  case $item in *[*?[]*) ;; *) [ -n "$first" ] || first=$item ;; esac
done
[ -n "$list" ] || exit 0
[ -n "$first" ] || first=$any

head="This repository lands work through sluice, a merge queue: $list only move through it. Never merge or push onto them. Before anything else, run \`sluice inbox\` once in your worktree: it hands over each outcome of your earlier submissions still owed to you, a landing, a failure or a conflict, each ending with the key it is confirmed by, and prints nothing when none is owed. Act on each, then run \`sluice confirm <key>\` for it; an outcome you have not confirmed is handed over again by your next \`sluice inbox\`."

# In a worktree a submitter claimed, the note names the submitter and the
# worktree's branch, and names no command that submits or waits: sluice
# takes a submission from here from that submitter alone
# (`a-worktree-names-its-one-submitter`).
case $doc in
*'"submitter":{'*)
  claim=${doc#*\"submitter\":\{}
  claim=${claim%%\}*}
  socket=${claim#*\"socket\":\"}
  socket=${socket%%\"*}
  branch=${claim#*\"branch\":\"}
  branch=${branch%%\"*}
  say "$head Only the submitter at \`$socket\` submits \`$branch\`, this worktree's branch: commit your work, and never submit it, by any command or script; sluice refuses a submission from here that does not come from that submitter. Test while you work with \`sluice exec $first -- <command>\` (your worktree's ports, nothing recorded). Before you end, run the quick checks of each project you changed, and of no other: its format, its lint and its type check, and the tests of what you changed, each as \`sluice exec $first -- <the repository's own command>\`. A formatter runs by itself. The merge queue runs every check that the merge requires, so never run \`sluice exec $first\` with no command after it, unless your task is to verify a change. The using-sluice skill has the details."
  ;;
esac

say "$head Commit your work and submit from your worktree without waiting: \`sluice submit $first --no-wait --json\` returns the submission's id at once. A verdict takes from a minute to most of an hour, and a submission that holds your session keeps every message and the user from you meanwhile, so watch it from your harness's background: start \`sluice wait <id> --timeout 9m --json\` as a background command (in Claude Code, the Bash tool's \`run_in_background\`), again the same way for as long as it exits 5, and read the record's \`state\`. Under worktrunk, submit and wait in one command instead: start \`wt submit $first --timeout 9m --json\` as a background command, again the same way for as long as it exits 5. It submits once, then follows that submission with \`sluice wait\`'s exits, and removes your worktree once it lands, which \`sluice wait\` never does; never remove a landed worktree by hand. Wait in the foreground only where your harness runs nothing in the background, and never search \`sluice status\`'s listing for the outcome. Test while you work with \`sluice exec $first -- <command>\` (your worktree's ports, nothing recorded). Before you end, run the quick checks of each project you changed, and of no other: its format, its lint and its type check, and the tests of what you changed, each as \`sluice exec $first -- <the repository's own command>\`. A formatter runs by itself. The merge queue runs every check that the merge requires, so never run \`sluice exec $first\` with no command after it, unless your task is to verify a change. An agent this session starts to work in a worktree submits its own work through sluice from there, told so in the prompt it is given; never ask the user to run \`sluice submit\`. The using-sluice skill has the details."
