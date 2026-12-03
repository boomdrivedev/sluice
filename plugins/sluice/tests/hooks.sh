#!/usr/bin/env bash
# The plugin's hooks on a scratch repository: the guard starts no program
# for a call that names no push, merge, ref update or pull request merge,
# and hands each other call whole to `sluice guard`, whose cases are
# sluice's own units (crates/sluice/src/guard.rs); the session note names
# the protected branches. git runs isolated from the user's config and
# credentials, and `sluice` is a stand-in, so nothing reaches a network or
# asks anyone anything.

set -u
here=$(cd "$(dirname "$0")" && pwd)
guard=$here/../scripts/guard.sh
note=$here/../scripts/session-context.sh

# Under sluice's sandbox only SLUICE_TMP is writable beside the checkout.
scratch=$(mktemp -d "${SLUICE_TMP:-${TMPDIR:-/tmp}}/sluice-plugin-hooks.XXXXXX")
trap 'rm -rf "$scratch"' EXIT
scratch=$(cd "$scratch" && pwd -P)

export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 GIT_TERMINAL_PROMPT=0
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@localhost
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@localhost
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_ASKPASS SSH_ASKPASS

repo=$scratch/repo
git init -q -b main "$repo"
mkdir -p "$repo/.config"
cat >"$repo/.config/sluice.toml" <<'EOF'
[tests]
runner = "command"
command = "true"

[branches."feature/*"]
parallel = 2

[branches.main] # the trunk
remote = "origin"

[branches.main.pull_requests]
reviews = 0
EOF
git -C "$repo" add -A
git -C "$repo" commit -qm policy
git -C "$repo" branch feature/y
git -C "$repo" worktree add -q -b unit/x "$scratch/unit-x" main

plain=$scratch/plain
git init -q -b main "$plain"
git -C "$plain" commit -q --allow-empty -m root

failures=0
wt=$scratch/unit-x

# The guard's only path: stand-ins for every program it could start, each
# noting its start, and a stand-in sluice that keeps its words and its
# input and answers as sluice host refusing.
stubs=$scratch/stubs
mkdir -p "$stubs"
for program in cat jq grep git gh sed awk sort paste head dirname; do
  printf '#!/bin/sh\necho %s >> "%s/started"\n' "$program" "$scratch" >"$stubs/$program"
  chmod +x "$stubs/$program"
done
cat >"$stubs/sluice" <<EOF
#!/bin/sh
echo "sluice \$*" >> "$scratch/started"
while IFS= read -r line || [ -n "\$line" ]; do printf '%s\\n' "\$line"; done > "$scratch/given"
echo '{"hookSpecificOutput":{"permissionDecision":"deny"}}'
EOF
chmod +x "$stubs/sluice"
nosluice=$scratch/nosluice
mkdir -p "$nosluice"

input_of() { # dir command
  jq -n --arg c "$2" --arg d "$1" '{tool_name: "Bash", tool_input: {command: $c}, cwd: $d}'
}

run_guard() { # path input
  rm -f "$scratch/started" "$scratch/given"
  printf '%s' "$2" | PATH=$1 /bin/bash "$guard"
}

starts_nothing() { # command
  local input out
  input=$(input_of "$wt" "$1")
  out=$(run_guard "$stubs" "$input")
  if [ -z "$out" ] && [ ! -e "$scratch/started" ]; then
    echo "ok    starts nothing: $1"
  else
    echo "FAIL  started $(tr '\n' ' ' <"$scratch/started" 2>/dev/null)for: $1 -> ${out:-nothing}"
    failures=$((failures + 1))
  fi
}

asks_sluice() { # command
  local input out
  input=$(input_of "$wt" "$1")
  out=$(run_guard "$stubs" "$input")
  if [ "$(cat "$scratch/started" 2>/dev/null)" = "sluice guard" ] &&
    [ "$(cat "$scratch/given" 2>/dev/null)" = "$input" ] &&
    [ "$out" = '{"hookSpecificOutput":{"permissionDecision":"deny"}}' ]; then
    echo "ok    asks sluice guard with the input whole: $1"
  else
    echo "FAIL  should ask sluice guard: $1 -> started: $(cat "$scratch/started" 2>/dev/null) out: ${out:-nothing}"
    failures=$((failures + 1))
  fi
}

starts_nothing 'sluice status --all'
starts_nothing 'sluice exec main -- cargo test'
starts_nothing 'git status'
starts_nothing 'git log --oneline -3'
starts_nothing 'ls -la'
starts_nothing 'gh pr view 5'

asks_sluice 'git push origin HEAD:main'
asks_sluice 'git -C ../repo merge unit/x'
asks_sluice 'git update-ref refs/heads/main HEAD'
asks_sluice 'gh pr merge 5 --merge'
asks_sluice 'git status &&
git push origin main'

# A call it would ask of sluice, with no sluice on the path: let through.
out=$(run_guard "$nosluice" "$(input_of "$wt" 'git push origin HEAD:main')")
if [ -z "$out" ] && [ ! -e "$scratch/started" ]; then
  echo "ok    no sluice, nothing said"
else
  echo "FAIL  with no sluice: ${out:-nothing}"
  failures=$((failures + 1))
fi

# The session note, on paths of its own: stand-ins for git and the text
# tools, which note their start; the real jq, noting its start; and a
# stand-in sluice that answers `protect --list --json` as sluice host does,
# by the folder it runs in, or as an older sluice refusing `--list`.
notes=$scratch/notes
for kind in current older none; do
  mkdir -p "$notes/$kind"
  for program in cat grep git gh sed awk sort paste head dirname; do
    printf '#!/bin/sh\necho %s >> "%s/started"\n' "$program" "$scratch" >"$notes/$kind/$program"
    chmod +x "$notes/$kind/$program"
  done
  printf '#!/bin/sh\necho jq >> "%s/started"\nexec "%s" "$@"\n' "$scratch" "$(command -v jq)" >"$notes/$kind/jq"
  chmod +x "$notes/$kind/jq"
done
cat >"$notes/current/sluice" <<EOF
#!/bin/sh
echo "sluice \$*" >> "$scratch/started"
case \$PWD in
"$plain"*) echo '{"protected":[],"pull_requests":[]}' ;;
*) echo '{"protected":["feature/*","main"],"pull_requests":["main"]}' ;;
esac
EOF
cat >"$notes/older/sluice" <<EOF
#!/bin/sh
echo "sluice \$*" >> "$scratch/started"
echo "error: unexpected argument '--list' found" >&2
exit 64
EOF
chmod +x "$notes/current/sluice" "$notes/older/sluice"

run_note() { # kind dir
  rm -f "$scratch/started"
  jq -n --arg d "$2" '{cwd: $d}' | PATH=$notes/$1 /bin/bash "$note"
}

out=$(run_note current "$wt")
# shellcheck disable=SC2016 # backticks are the text
if printf '%s' "$out" | jq -er '.hookSpecificOutput.additionalContext' 2>/dev/null | grep -q '`feature/\*`, `main` only move through it.*Before anything else, run `sluice inbox` once in your worktree.*Act on each, then run `sluice confirm <key>` for it; an outcome you have not confirmed is handed over again by your next `sluice inbox`.*`sluice submit main --no-wait --json`.*start `sluice wait <id> --timeout 9m --json` as a background command.*again the same way for as long as it exits 5.*Under worktrunk, submit and wait in one command instead: start `wt submit main --timeout 9m --json` as a background command, again the same way for as long as it exits 5. It submits once.*removes your worktree once it lands.*never remove a landed worktree by hand.*Wait in the foreground only where your harness runs nothing in the background.*An agent this session starts to work in a worktree submits its own work through sluice from there, told so in the prompt it is given; never ask the user to run `sluice submit`'; then
  echo "ok    the session note names the protected branches, has sluice inbox run first and each outcome confirmed once acted on, has a submission watched from the background, under worktrunk submitted and waited on with wt submit, which removes the landed worktree, and says who submits an agent's work"
else
  echo "FAIL  session note: ${out:-nothing}"
  failures=$((failures + 1))
fi
started=$(tr '\n' ' ' <"$scratch/started")
if [ "$started" = "jq sluice protect --list --json jq " ]; then
  echo "ok    the session note starts jq, sluice protect --list --json once, and jq"
else
  echo "FAIL  the session note started: $started"
  failures=$((failures + 1))
fi
out=$(run_note current "$plain")
if [ -z "$out" ]; then
  echo "ok    no note where nothing is protected"
else
  echo "FAIL  a note in a repository with no policy: $out"
  failures=$((failures + 1))
fi
mkdir -p "$scratch/nowhere/below"
out=$(run_note current "$scratch/nowhere/below")
if [ -z "$out" ] && [ "$(cat "$scratch/started")" = jq ]; then
  echo "ok    no note, and no sluice asked, outside a worktree"
else
  echo "FAIL  outside a worktree: ${out:-nothing}; started $(tr '\n' ' ' <"$scratch/started")"
  failures=$((failures + 1))
fi
out=$(run_note older "$wt")
if printf '%s' "$out" | jq -er '.hookSpecificOutput.additionalContext' 2>/dev/null | grep -q 'older than this plugin.*setting-up-sluice skill upgrades it'; then
  echo "ok    an older sluice is said to need an upgrade"
else
  echo "FAIL  an older sluice's note: ${out:-nothing}"
  failures=$((failures + 1))
fi
out=$(run_note none "$wt")
if printf '%s' "$out" | jq -er '.hookSpecificOutput.additionalContext' 2>/dev/null | grep -q 'sluice itself is not installed on this host: the setting-up-sluice skill installs it'; then
  echo "ok    a missing sluice is said to need installing"
else
  echo "FAIL  a missing sluice's note: ${out:-nothing}"
  failures=$((failures + 1))
fi

if [ "$failures" -gt 0 ]; then
  echo "$failures failed"
  exit 1
fi
echo "0 failed"
