#!/usr/bin/env bash
# The plugin's hooks on a scratch repository: the guard lets through a
# call that names no push, merge, ref update or pull request merge, and
# hands each other call whole to `sluice guard`, whose cases are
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

# Its git reaches only the repositories in its folder (tests/git-fence.sh).
sh "$here/../../../tests/git-fence.sh" "$scratch" >"$scratch/gitconfig"
export GIT_CONFIG_GLOBAL="$scratch/gitconfig" GIT_CONFIG_NOSYSTEM=1 GIT_TERMINAL_PROMPT=0
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@localhost
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@localhost
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_ASKPASS SSH_ASKPASS GIT_ALLOW_PROTOCOL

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
git -C "$repo" worktree add -q -b change/x "$scratch/change-x" main
claimed=$scratch/change-x

plain=$scratch/plain
git init -q -b main "$plain"
git -C "$plain" commit -q --allow-empty -m root

failures=0
wt=$scratch/unit-x

# The guard's path: a stand-in sluice that keeps its words and its input
# and answers as sluice host refusing, so a call it lets through answers
# nothing.
stubs=$scratch/stubs
mkdir -p "$stubs"
cat >"$stubs/sluice" <<EOF
#!/bin/sh
echo "sluice \$*" >> "$scratch/asked"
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
  rm -f "$scratch/asked" "$scratch/given"
  printf '%s' "$2" | PATH=$1 /bin/bash "$guard"
}

lets_through() { # command
  local input out status
  input=$(input_of "$wt" "$1")
  out=$(run_guard "$stubs" "$input")
  status=$?
  if [ "$status" = 0 ] && [ -z "$out" ]; then
    echo "ok    lets through: $1"
  else
    echo "FAIL  should let through: $1 -> exit $status, ${out:-nothing}"
    failures=$((failures + 1))
  fi
}

asks_sluice() { # command
  local input out
  input=$(input_of "$wt" "$1")
  out=$(run_guard "$stubs" "$input")
  if [ "$(cat "$scratch/asked" 2>/dev/null)" = "sluice guard" ] &&
    [ "$(cat "$scratch/given" 2>/dev/null)" = "$input" ] &&
    [ "$out" = '{"hookSpecificOutput":{"permissionDecision":"deny"}}' ]; then
    echo "ok    asks sluice guard with the input whole: $1"
  else
    echo "FAIL  should ask sluice guard: $1 -> asked: $(cat "$scratch/asked" 2>/dev/null) out: ${out:-nothing}"
    failures=$((failures + 1))
  fi
}

lets_through 'sluice status --all'
lets_through 'sluice exec main -- cargo test'
lets_through 'git status'
lets_through 'git log --oneline -3'
lets_through 'ls -la'
lets_through 'gh pr view 5'

asks_sluice 'git push origin HEAD:main'
asks_sluice 'git -C ../repo merge unit/x'
asks_sluice 'git update-ref refs/heads/main HEAD'
asks_sluice 'gh pr merge 5 --merge'
asks_sluice 'git status &&
git push origin main'

# A call it would ask of sluice, with no sluice on the path: let through.
out=$(run_guard "$nosluice" "$(input_of "$wt" 'git push origin HEAD:main')")
if [ -z "$out" ]; then
  echo "ok    no sluice, nothing said"
else
  echo "FAIL  with no sluice: ${out:-nothing}"
  failures=$((failures + 1))
fi

# The session note, on paths of its own: the real jq, and a stand-in
# sluice that answers `protect --list --json` as sluice host does, by the
# folder it runs in, or as an older sluice refusing `--list`.
notes=$scratch/notes
for kind in current older none hostless; do
  mkdir -p "$notes/$kind"
  ln -s "$(command -v jq)" "$notes/$kind/jq"
done
cat >"$notes/current/sluice" <<EOF
#!/bin/sh
case \$PWD in
"$plain"*) echo '{"protected":[],"pull_requests":[]}' ;;
"$claimed"*) echo '{"protected":["feature/*","main"],"pull_requests":["main"],"submitter":{"branch":"change/x","socket":"/tmp/flume-501/host-0a1b2c3d4e.sock"}}' ;;
*) echo '{"protected":["feature/*","main"],"pull_requests":["main"]}' ;;
esac
EOF
cat >"$notes/older/sluice" <<EOF
#!/bin/sh
echo "error: unexpected argument '--list' found" >&2
exit 64
EOF
cat >"$notes/hostless/sluice" <<'EOF'
#!/bin/sh
echo '{"error":{"kind":"internal","message":"no sluice host runs, and a read starts none","next":["sluice daemon"]}}'
echo 'sluice: no sluice host runs, and a read starts none' >&2
exit 3
EOF
chmod +x "$notes/current/sluice" "$notes/older/sluice" "$notes/hostless/sluice"

run_note() { # kind dir
  jq -n --arg d "$2" '{cwd: $d}' | PATH=$notes/$1 /bin/bash "$note"
}

out=$(run_note current "$wt")
# shellcheck disable=SC2016 # backticks are the text
if printf '%s' "$out" | jq -er '.hookSpecificOutput.additionalContext' 2>/dev/null | grep -q '`feature/\*`, `main` only move through it.*Before anything else, run `sluice inbox` once in your worktree.*Act on each, then run `sluice confirm <key>` for it; an outcome you have not confirmed is handed over again by your next `sluice inbox`.*`sluice submit main --no-wait --json`.*start `sluice wait <id> --timeout 9m --json` as a background command.*again the same way for as long as it exits 5.*Under worktrunk, submit and wait in one command instead: start `wt submit main --timeout 9m --json` as a background command, again the same way for as long as it exits 5. It submits once.*removes your worktree once it lands.*never remove a landed worktree by hand.*Wait in the foreground only where your harness runs nothing in the background.*Before you end, run the quick checks of each project you changed, and of no other:.*each as `sluice exec main -- <the repository.s own command>`.*never run `sluice exec main` with no command after it, unless your task is to verify a change.*An agent this session starts to work in a worktree submits its own work through sluice from there, told so in the prompt it is given; never ask the user to run `sluice submit`'; then
  echo "ok    the session note names the protected branches, has sluice inbox run first and each outcome confirmed once acted on, has a submission watched from the background, under worktrunk submitted and waited on with wt submit, which removes the landed worktree, and says who submits an agent's work"
else
  echo "FAIL  session note: ${out:-nothing}"
  failures=$((failures + 1))
fi
out=$(run_note current "$claimed")
context=$(printf '%s' "$out" | jq -er '.hookSpecificOutput.additionalContext' 2>/dev/null)
# shellcheck disable=SC2016 # backticks are the text
if printf '%s' "$context" | grep -q '`feature/\*`, `main` only move through it.*Before anything else, run `sluice inbox` once in your worktree.*Only the submitter at `/tmp/flume-501/host-0a1b2c3d4e.sock` submits `change/x`, this worktree'"'"'s branch: commit your work, and never submit it, by any command or script.*`sluice exec main -- <command>`.*Before you end, run the quick checks of each project you changed, and of no other:.*each as `sluice exec main -- <the repository.s own command>`.*never run `sluice exec main` with no command after it, unless your task is to verify a change' &&
  ! printf '%s' "$context" | grep -q 'sluice submit\|wt submit\|sluice wait'; then
  echo "ok    in a claimed worktree the note names its submitter, keeps the protected branches, sluice inbox and sluice exec, and names no submit or wait"
else
  echo "FAIL  the note in a claimed worktree: ${out:-nothing}"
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
if [ -z "$out" ]; then
  echo "ok    no note outside a worktree"
else
  echo "FAIL  outside a worktree: ${out:-nothing}"
  failures=$((failures + 1))
fi
out=$(run_note older "$wt")
if printf '%s' "$out" | jq -er '.hookSpecificOutput.additionalContext' 2>/dev/null | grep -q 'older than this plugin.*setting-up-sluice skill upgrades it'; then
  echo "ok    an older sluice is said to need an upgrade"
else
  echo "FAIL  an older sluice's note: ${out:-nothing}"
  failures=$((failures + 1))
fi
out=$(run_note hostless "$wt")
# shellcheck disable=SC2016 # backticks are the text
if printf '%s' "$out" | jq -er '.hookSpecificOutput.additionalContext' 2>/dev/null | grep -q 'lands work through sluice, a merge queue, but no sluice host runs on this host to read which branches it protects. Never merge or push onto a branch that sluice lands on.*`sluice submit <branch> --no-wait --json`'; then
  echo "ok    with no sluice host, the note says so and has work land through sluice"
else
  echo "FAIL  the note with no sluice host: ${out:-nothing}"
  failures=$((failures + 1))
fi
out=$(run_note hostless "$plain")
if [ -z "$out" ]; then
  echo "ok    with no sluice host, no note where the repository has no policy"
else
  echo "FAIL  a no-host note in a repository with no policy: $out"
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
